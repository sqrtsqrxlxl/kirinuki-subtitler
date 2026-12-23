//! Grouping words into subtitle lines and translating them.
//!
//! The model is shown numbered words and answers with number ranges, so line
//! times always come from the speech model and can't be made up.

use crate::{job::{Job, CANCELLED}, llm::{Llm, LlmError, Skill}, log, model::{new_id, Line, Range, Word}};
use anyhow::{bail, Result};
use futures_util::{stream, StreamExt};
use serde::{de::DeserializeOwned, Deserialize};
use std::{collections::HashMap, sync::atomic::{AtomicUsize, Ordering}, time::Duration};

const CHUNK_WORDS: usize = 300;
const CONTEXT_WORDS: usize = 60;
const PARALLEL: usize = 4;
const ATTEMPTS: usize = 3;
/// A silence this long always ends a subtitle.
const LONG_PAUSE: f64 = 2.0;
const MAX_CHARS: usize = 30;

const SEGMENT_PROMPT: &str = "You subtitle Japanese videos in Simplified Chinese, for clips of live streams, games and talk shows.
You get a numbered list of transcribed Japanese words. Do two things:
1. Group consecutive words into subtitle lines. Each line is a complete sentence or a natural phrase. Break at sentence ends, clause boundaries and pauses, which are marked like (pause 0.8s). Never join words across a pause of 2 seconds or more. Prefer fewer, fuller lines over fragments, and merge a short interjection into its neighbour when that reads naturally. A line's Chinese text is at most 30 characters.
2. Translate each line into natural, colloquial Simplified Chinese, using the surrounding lines for context. Keep the speaker's tone. Natural phrasing matters more than word-for-word matching, but add nothing that was not said. The transcript comes from speech recognition: where a word is clearly misheard, translate what was meant. Keep names consistent.
Return only a JSON object of this shape:
{\"lines\": [{\"first_word\": 0, \"last_word\": 4, \"translation\": \"...\"}]}
Lines are in order and do not overlap. Together they cover every word to subtitle exactly once: the first line starts at the first number, each next line starts at the previous last_word + 1, and the last line ends at the last number.";

const LINES_PROMPT: &str = "You subtitle Japanese videos in Simplified Chinese, for clips of live streams, games and talk shows.
You get numbered Japanese subtitle lines in order. Translate the ones marked [translate] into natural, colloquial Simplified Chinese; the others are context. Keep the speaker's tone and add nothing that was not said. The text comes from speech recognition: where a word is clearly misheard, translate what was meant. A sentence may run over several lines. Keep each translation under 30 characters.
Return only a JSON object of this shape, with one entry for every marked line:
{\"lines\": [{\"n\": 0, \"translation\": \"...\"}]}";

/// What the user wrote about the video, to go before a question.
fn background(about: &str) -> String {
    if about.trim().is_empty() { String::new() } else { format!("ABOUT THE VIDEO (use these names, also where the transcript mishears them):\n{}\n\n", about.trim()) }
}

#[derive(Deserialize)]
struct Answer<T> {
    lines: Vec<T>,
}

#[derive(Deserialize, Debug, PartialEq)]
struct Group {
    first_word: usize,
    last_word: usize,
    translation: String,
}

#[derive(Deserialize)]
struct Numbered {
    n: usize,
    translation: String,
}

fn parse<T: DeserializeOwned>(text: &str) -> Result<Vec<T>, String> {
    // Tolerate a code fence or a sentence around the JSON.
    let (Some(a), Some(b)) = (text.find('{'), text.rfind('}')) else { return Err("there was no JSON object".into()) };
    serde_json::from_str::<Answer<T>>(text.get(a..=b).unwrap_or("")).map(|a| a.lines).map_err(|e| e.to_string())
}

fn check_groups(groups: &[Group], first: usize, last: usize) -> Result<(), String> {
    let mut expected = first;
    for g in groups {
        if g.first_word != expected {
            return Err(format!("a line starts at word {} but should start at {expected}", g.first_word));
        }
        if g.last_word < g.first_word || g.last_word > last {
            return Err(format!("a line covers words {} to {}, which is not possible", g.first_word, g.last_word));
        }
        if g.translation.trim().is_empty() {
            return Err(format!("the line starting at word {} has no translation", g.first_word));
        }
        expected = g.last_word + 1;
    }
    if expected != last + 1 {
        return Err(format!("the lines stop at word {} but must reach {last}", expected as i64 - 1));
    }
    Ok(())
}

/// Ask until the answer passes `check`, telling the model what was wrong each time.
async fn ask_checked<T>(job: &Job, llm: &Llm, system: &str, user: &str, check: impl Fn(&str) -> Result<T, String>) -> Result<T, LlmError> {
    let mut last = LlmError { message: String::new(), fatal: false };
    let mut note = String::new();
    for attempt in 0..ATTEMPTS {
        if attempt > 0 {
            tokio::time::sleep(Duration::from_secs(1 << attempt)).await;
        }
        let question = format!("{user}{note}");
        let answer = tokio::select! {
            _ = job.cancel.cancelled() => return Err(LlmError { message: CANCELLED.into(), fatal: true }),
            a = llm.ask(system, &question) => a,
        };
        match answer {
            Ok(text) => match check(&text) {
                Ok(good) => return Ok(good),
                Err(why) => {
                    log::write(format!("translation answer not usable: {why}"));
                    note = format!("\n\nYour previous answer could not be used: {why}. Return the corrected JSON only.");
                    last = LlmError { message: "The translation service kept giving unusable answers.".into(), fatal: false };
                }
            },
            Err(e) => {
                log::write(format!("translation request failed: {e}"));
                if e.fatal {
                    return Err(e);
                }
                last = e;
            }
        }
    }
    Err(last)
}

fn gap_after(words: &[Word], i: usize) -> f64 {
    words.get(i + 1).map_or(f64::INFINITY, |n| n.start - words[i].end)
}

/// Split into chunks of up to CHUNK_WORDS, each ending at the longest pause in its last third.
fn chunks(words: &[Word]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut first = 0;
    while first < words.len() {
        let limit = first + CHUNK_WORDS - 1;
        let last = if limit >= words.len() - 1 {
            words.len() - 1
        } else {
            (first + CHUNK_WORDS * 2 / 3..=limit).max_by(|&a, &b| gap_after(words, a).total_cmp(&gap_after(words, b))).unwrap()
        };
        out.push((first, last));
        first = last + 1;
    }
    out
}

fn segment_question(words: &[Word], first: usize, last: usize) -> String {
    let plain = |from: usize, to: usize| {
        let s: String = words[from..to].iter().map(|w| w.text.as_str()).collect();
        if s.trim().is_empty() { "(nothing)".to_string() } else { s }
    };
    let mut listed = String::new();
    for i in first..=last {
        listed += &format!("{i}: {}\n", words[i].text.trim());
        let gap = gap_after(words, i);
        if i < last && gap >= 0.4 {
            listed += &format!("(pause {gap:.1}s)\n");
        }
    }
    format!(
        "SAID JUST BEFORE (context only):\n{}\n\nWORDS TO SUBTITLE ({first} to {last}):\n{listed}\nSAID JUST AFTER (context only):\n{}",
        plain(first.saturating_sub(CONTEXT_WORDS), first),
        plain(last + 1, (last + 1 + CONTEXT_WORDS).min(words.len())),
    )
}

/// Plain grouping by pauses and punctuation, for when the words are not grouped by an answer.
fn group_by_rules(words: &[Word], first: usize, last: usize) -> Vec<Group> {
    const MOST: usize = 28;
    let len = |a: usize, b: usize| words[a..=b].iter().map(|w| w.text.trim().chars().count()).sum::<usize>();
    let ends = |i: usize, marks: &[char]| words[i].text.trim_end().ends_with(marks);
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut start = first;
    for end in first..=last {
        if end < last && gap_after(words, end) <= 0.6 && !ends(end, &['。', '！', '？', '!', '?']) {
            continue;
        }
        // A sentence too long for one line is cut into even parts, near a comma or particle if possible.
        while len(start, end) > MOST && start < end {
            let even = len(start, end) as f64 / len(start, end).div_ceil(MOST) as f64;
            let awkward = |k: usize| {
                let place = if ends(k, &['、', ',']) { 0.0 } else if ends(k, &['は', 'が', 'を', 'に', 'で', 'て', 'ど', 'ら', 'も']) { 4.0 } else { 9.0 };
                place + (len(start, k) as f64 - even).abs()
            };
            let cut = (start..end).min_by(|&a, &b| awkward(a).total_cmp(&awkward(b))).unwrap();
            spans.push((start, cut));
            start = cut + 1;
        }
        spans.push((start, end));
        start = end + 1;
    }
    // "はい。" on its own flashes by, so it joins what is said right after it.
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (a, b) in spans {
        match out.last_mut() {
            Some(prev) if len(prev.0, prev.1) <= 5 && gap_after(words, prev.1) < 0.3 && len(prev.0, b) <= MOST => prev.1 = b,
            _ => out.push((a, b)),
        }
    }
    out.into_iter().map(|(a, b)| Group { first_word: a, last_word: b, translation: String::new() }).collect()
}

/// The numbered lines, with the wording Hy-MT3 was trained on for background information.
fn plain_question(about: &str, lines: &[String]) -> String {
    let numbered: String = lines.iter().enumerate().map(|(i, l)| format!("[{}] {l}\n", i + 1)).collect();
    let (background, using) = if about.trim().is_empty() { (String::new(), "") } else { (format!("【背景信息】\n{}\n\n", about.trim()), "结合背景信息") };
    format!(
        "{background}请{using}将以下字幕翻译为简体中文。原文来自语音识别，可能有听错的字，请按本意翻译。\
每行开头的编号必须原样保留，每个编号单独翻译成一行，不得合并、拆分或遗漏。只输出译文。\n\n【待翻译文本】\n{numbered}"
    )
}

/// The translations of `count` numbered lines, or None unless each number is there once with some text.
fn numbered_answer(text: &str, count: usize) -> Option<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let split = line.strip_prefix(['[', '［', '【']).and_then(|l| l.split_once([']', '］', '】']));
        match split.and_then(|(n, rest)| Some((n.trim().parse::<usize>().ok()?, rest.trim()))) {
            Some((n, rest)) if n == out.len() + 1 && !rest.is_empty() => out.push(rest.to_string()),
            Some(_) => return None,
            // A sentence before the first line is chatter; later it belongs to the line above.
            None => if let Some(last) = out.last_mut() { *last = format!("{last} {line}") },
        }
    }
    (out.len() == count).then_some(out)
}

/// Translate with a model that takes no instructions: numbered lines in, numbered lines out.
/// Lines it could not do stay empty; the second value says why.
async fn translate_plain(job: &Job, llm: &Llm, about: &str, sources: &[&str]) -> Result<(Vec<String>, Option<String>)> {
    const TOGETHER: usize = 24; // more context makes better translations, but too much loses count
    let flat: Vec<String> = sources.iter().map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    let (mut out, mut problem) = (vec![String::new(); flat.len()], None);
    // Even groups, so the last one isn't a single line without context.
    let size = flat.len().div_ceil(flat.len().div_ceil(TOGETHER).max(1)).max(1);
    let mut todo: Vec<(usize, usize)> = (0..flat.len()).step_by(size).map(|a| (a, (a + size).min(flat.len()))).rev().collect();
    while let Some((a, b)) = todo.pop() {
        job.report(a as f64 / flat.len() as f64, "Translating");
        let question = plain_question(about, &flat[a..b]);
        let answer = tokio::select! {
            _ = job.cancel.cancelled() => bail!(CANCELLED),
            answer = llm.ask("", &question) => answer,
        };
        let why = match answer {
            Ok(text) => match numbered_answer(&text, b - a) {
                Some(good) => {
                    out[a..b].clone_from_slice(&good);
                    continue;
                }
                None => "The translation model gave an unusable answer.".to_string(),
            },
            Err(e) if e.fatal => return Err(e.into()),
            Err(e) => e.message,
        };
        log::write(format!("{} lines translated together failed: {why}", b - a));
        if b - a > 1 {
            // Smaller groups are easier, and still give each other context.
            let middle = a + (b - a) / 2;
            todo.extend([(middle, b), (a, middle)]);
        } else {
            problem = Some(why);
        }
    }
    job.report(1.0, "Translating");
    Ok((out, problem))
}

fn to_lines(words: &[Word], groups: &[Group]) -> Vec<Line> {
    let mut out = Vec::new();
    for g in groups {
        let text = |a: usize, b: usize| words[a..=b].iter().map(|w| w.text.as_str()).collect::<String>().trim().to_string();
        // A line must not hang on screen through a long silence, whatever the model said:
        // end it at the silence. The words after it stay in the text.
        let stop = (g.first_word..g.last_word).find(|&i| gap_after(words, i) >= LONG_PAUSE).unwrap_or(g.last_word);
        out.push(Line {
            id: new_id(),
            start: words[g.first_word].start,
            end: words[stop].end.max(words[g.first_word].start + 0.1),
            source: text(g.first_word, g.last_word),
            target: g.translation.trim().to_string(),
            speaker: None,
            pos: None,
        });
    }
    out
}

/// Join very short lines to the next one, then make timings comfortable to read.
fn polish(mut lines: Vec<Line>, ranges: &[Range]) -> Vec<Line> {
    lines.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out: Vec<Line> = Vec::new();
    for line in lines {
        if let Some(prev) = out.last_mut() {
            let short = prev.end - prev.start < 0.8 && line.start - prev.end < 0.2;
            let fits = prev.target.chars().count() + line.target.chars().count() < MAX_CHARS;
            if short && fits && !prev.target.is_empty() && !line.target.is_empty() {
                prev.target = format!("{} {}", prev.target, line.target);
                prev.source = format!("{}{}", prev.source, line.source);
                prev.end = line.end;
                continue;
            }
        }
        out.push(line);
    }
    for i in 0..out.len() {
        let next = out.get(i + 1).map_or(f64::INFINITY, |l| l.start);
        let line = &mut out[i];
        let limit = ranges.iter().find(|r| line.start < r.end).map_or(f64::INFINITY, |r| r.end).min(next);
        if line.end - line.start < 1.0 {
            line.end = line.start + 1.0;
        }
        // Close tiny gaps, which look like flicker.
        if next - line.end < 0.2 {
            line.end = next;
        }
        line.end = line.end.min(limit).max(line.start + 0.05);
    }
    out
}

pub struct Outcome {
    pub lines: Vec<Line>,
    /// Set when some lines came back without a translation.
    pub problem: Option<String>,
}

pub async fn make_lines(job: &Job, llm: &Llm, about: &str, words: &[Word], ranges: &[Range]) -> Result<Outcome> {
    if llm.skill() != Skill::Words {
        let mut lines = lines_without_translation(words, ranges);
        let all: Vec<usize> = (0..lines.len()).collect();
        let (texts, problem) = translate_marked(job, llm, about, &lines, &all).await?;
        for (i, text) in texts {
            lines[i].target = text;
        }
        return Ok(Outcome { lines, problem });
    }
    let parts = chunks(words);
    let (finished, total) = (AtomicUsize::new(0), parts.len());
    job.report(0.0, "Translating");
    let answers: Vec<_> = stream::iter(parts.iter().copied().map(|(first, last)| {
        let finished = &finished;
        async move {
            let question = background(about) + &segment_question(words, first, last);
            let answer = ask_checked(job, llm, SEGMENT_PROMPT, &question, |text| {
                let groups = parse::<Group>(text)?;
                check_groups(&groups, first, last)?;
                Ok(groups)
            })
            .await;
            let n = finished.fetch_add(1, Ordering::Relaxed) + 1;
            job.report(n as f64 / total as f64, "Translating");
            answer
        }
    }))
    .buffered(PARALLEL)
    .collect()
    .await;
    job.check()?;

    let (mut lines, mut problem) = (Vec::new(), None);
    for (&(first, last), answer) in parts.iter().zip(answers) {
        let groups = answer.unwrap_or_else(|e| {
            problem = Some(e.message);
            group_by_rules(words, first, last)
        });
        lines.extend(to_lines(words, &groups));
    }
    Ok(Outcome { lines: polish(lines, ranges), problem })
}

/// Translate the lines whose ids are in `wanted`, keeping their timing. Returns id → text.
pub async fn translate_lines(job: &Job, llm: &Llm, about: &str, lines: &[Line], wanted: &[String]) -> Result<HashMap<String, String>> {
    let mark: Vec<usize> = (0..lines.len()).filter(|&i| wanted.contains(&lines[i].id) && !lines[i].source.trim().is_empty()).collect();
    if mark.is_empty() {
        bail!("There is no original text to translate.");
    }
    match translate_marked(job, llm, about, lines, &mark).await? {
        (done, Some(why)) if done.is_empty() => bail!(why),
        (done, _) => Ok(done.into_iter().map(|(i, text)| (lines[i].id.clone(), text)).collect()),
    }
}

/// Translate the lines at the places in `mark`. Returns place → text, without the ones that
/// failed; the second value says why they did.
async fn translate_marked(job: &Job, llm: &Llm, about: &str, lines: &[Line], mark: &[usize]) -> Result<(HashMap<usize, String>, Option<String>)> {
    if llm.skill() == Skill::Numbers {
        // The lines around them go along for context.
        let near: Vec<usize> = (0..lines.len()).filter(|i| !lines[*i].source.trim().is_empty() && mark.iter().any(|m| m.abs_diff(*i) <= 3)).collect();
        let sources: Vec<&str> = near.iter().map(|&i| lines[i].source.as_str()).collect();
        let (texts, problem) = translate_plain(job, llm, about, &sources).await?;
        return Ok((near.into_iter().zip(texts).filter(|(i, t)| !t.is_empty() && mark.contains(i)).collect(), problem));
    }
    let (mut out, mut problem) = (HashMap::new(), None);
    let together = if llm.skill() == Skill::Lines { 24 } else { 40 };
    let groups: Vec<&[usize]> = mark.chunks(together).collect();
    for (g, group) in groups.iter().enumerate() {
        job.report(g as f64 / groups.len() as f64, "Translating");
        let (from, to) = (group[0].saturating_sub(5), (group[group.len() - 1] + 6).min(lines.len()));
        let mut listed = background(about);
        for (i, l) in lines.iter().enumerate().take(to).skip(from) {
            if group.contains(&i) {
                listed += &format!("{i} [translate]: {}\n", l.source);
            } else if i + 5 >= group[0] && group.iter().any(|&m| m.abs_diff(i) <= 5) {
                listed += &format!("{i}: {}{}\n", l.source, if l.target.is_empty() { String::new() } else { format!(" => {}", l.target) });
            }
        }
        let answer = ask_checked(job, llm, LINES_PROMPT, &listed, |text| {
            let got: HashMap<usize, String> = parse::<Numbered>(text)?.into_iter().map(|n| (n.n, n.translation)).collect();
            match group.iter().find(|i| got.get(i).is_none_or(|t| t.trim().is_empty())) {
                Some(i) => Err(format!("line {i} has no translation")),
                None => Ok(got),
            }
        })
        .await;
        match answer {
            Ok(answer) => out.extend(group.iter().map(|i| (*i, answer[i].trim().to_string()))),
            Err(e) if e.fatal => return Err(e.into()),
            Err(e) => problem = Some(e.message),
        }
    }
    job.report(1.0, "Translating");
    Ok((out, problem))
}

/// A transcript as untranslated lines.
pub fn lines_without_translation(words: &[Word], ranges: &[Range]) -> Vec<Line> {
    if words.is_empty() {
        return Vec::new();
    }
    polish(to_lines(words, &group_by_rules(words, 0, words.len() - 1)), ranges)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(start: f64, end: f64, text: &str) -> Word {
        Word { start, end, text: text.into() }
    }
    fn group(a: usize, b: usize, t: &str) -> Group {
        Group { first_word: a, last_word: b, translation: t.into() }
    }

    #[test]
    fn answers_must_cover_every_word_once() {
        assert!(check_groups(&[group(3, 4, "a"), group(5, 9, "b")], 3, 9).is_ok());
        for bad in [
            vec![group(3, 4, "a"), group(6, 9, "b")],
            vec![group(3, 5, "a"), group(5, 9, "b")],
            vec![group(3, 8, "a")],
            vec![group(3, 12, "a")],
            vec![group(3, 9, " ")],
            vec![],
        ] {
            assert!(check_groups(&bad, 3, 9).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn json_is_found_inside_chatter() {
        let got = parse::<Group>("Sure!\n```json\n{\"lines\":[{\"first_word\":0,\"last_word\":1,\"translation\":\"好\"}]}\n```").unwrap();
        assert_eq!(got, [group(0, 1, "好")]);
        assert!(parse::<Group>("no").is_err());
    }

    #[test]
    fn numbered_answers_must_be_complete() {
        let ask = plain_question("", &["はい".into(), "見て".into()]);
        assert!(ask.ends_with("[1] はい\n[2] 見て\n") && !ask.contains("背景"));
        assert!(plain_question(" 番組 ", &["はい".into()]).starts_with("【背景信息】\n番組\n\n请结合背景信息将"));
        assert_eq!(numbered_answer("译文：\n[1] 好\n\n【2】看\n这里", 2).unwrap(), ["好", "看 这里"]);
        for bad in ["[1] 好 看", "[1] 好\n[1] 看", "[2] 好\n[1] 看", "[1] 好\n[2]", "[1] 好\n[2] 看\n[3] 啊", "好\n看"] {
            assert_eq!(numbered_answer(bad, 2), None, "{bad}");
        }
    }

    #[test]
    fn chunks_end_at_pauses_and_cover_everything() {
        let mut words: Vec<Word> = (0..700).map(|i| word(i as f64, i as f64 + 0.9, "あ")).collect();
        words[250].end -= 0.5; // the longest pause near the end of the first chunk
        let c = chunks(&words);
        assert_eq!(c[0], (0, 250));
        assert_eq!(c.last().unwrap().1, 699);
        assert!(c.windows(2).all(|w| w[1].0 == w[0].1 + 1));
        assert!(chunks(&[]).is_empty());
    }

    #[test]
    fn rules_break_at_sentences_and_natural_places() {
        let said = |texts: &[&str]| -> Vec<String> {
            let words: Vec<Word> = texts.iter().enumerate().map(|(i, t)| word(i as f64 * 0.2, i as f64 * 0.2 + 0.2, t)).collect();
            let groups = group_by_rules(&words, 0, words.len() - 1);
            assert!(check_groups(&groups.iter().map(|g| group(g.first_word, g.last_word, "x")).collect::<Vec<_>>(), 0, words.len() - 1).is_ok());
            groups.iter().map(|g| texts[g.first_word..=g.last_word].concat()).collect()
        };
        assert_eq!(said(&["はい。", "見て", "ください。", "すごいですね。"]), ["はい。見てください。", "すごいですね。"]);
        assert_eq!(said(&["ああああああああああ", "いいいいいい、", "うううう", "ええええええええええ", "お。"]), ["ああああああああああいいいいいい、", "ううううええええええええええお。"]);
        assert_eq!(said(&["あ"; 60]).iter().map(|s| s.chars().count()).collect::<Vec<_>>(), [20, 20, 20]);
        assert_eq!(said(&["あ".repeat(40).as_str(), "い"]).len(), 2);
    }

    #[test]
    fn lines_do_not_hang_over_silence_or_overlap() {
        let words = [word(0.0, 0.3, "はい"), word(10.0, 10.5, "次"), word(10.6, 10.8, "は")];
        let l = to_lines(&words, &[group(0, 1, "好的 下一个"), group(2, 2, "是")]);
        assert_eq!((l[0].end, l[0].source.as_str()), (0.3, "はい次"));
        let l = polish(to_lines(&words, &group_by_rules(&words, 0, 2)), &[Range { start: 0.0, end: 10.7 }]);
        assert_eq!(l.len(), 2);
        assert_eq!((l[0].end, l[1].end), (1.0, 10.7));
    }
}
