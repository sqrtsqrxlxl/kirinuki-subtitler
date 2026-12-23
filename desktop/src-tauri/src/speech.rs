//! Turning sound into timed words.
//!
//! The speech model is one constant below; everything else in the app only sees
//! `Vec<Word>`. The work is done by the CrispASR program as a separate process, so
//! a crash in it (or in a graphics driver) can't take the app down.

use crate::{ffmpeg::{command, tool}, job::{Job, CANCELLED}, log, model::{Range, Word}, peaks, store::{read_json, write_json}};
use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, io::{Read, Seek, SeekFrom, Write}, path::Path, time::Duration};
use tokio::io::AsyncReadExt;

pub struct Model {
    /// Part of the cache key: change it whenever the output could change.
    pub id: &'static str,
    backend: &'static str,
    file: &'static str,
    url: &'static str,
    sha256: &'static str,
}

pub const MODEL: Model = Model {
    id: "haas-ja-v1.5-q8",
    backend: "haas",
    file: "haas-ja-v1.5-q8_0.gguf",
    url: "https://huggingface.co/cstr/Haas-ja-v1.5-GGUF/resolve/main/haas-ja-v1.5-q8_0.gguf",
    sha256: "f28ef2fb29850a0b9994e7dbfecf180b45a44227f48b065db04d9a5669bb1c55",
};

/// Longest stretch handed to the speech program at once. Keeps progress moving and memory flat on
/// long streams, and means a cancelled job keeps what it already finished.
const PIECE_SECONDS: f64 = 120.0;

pub fn model_ready(root: &Path) -> bool {
    root.join("models").join(MODEL.file).is_file()
}

/// Download the speech model if it isn't here yet. Picks up where it left off.
async fn ensure_model(job: &Job, root: &Path) -> Result<()> {
    if model_ready(root) {
        return Ok(());
    }
    let dir = root.join("models");
    fs::create_dir_all(&dir)?;
    let part = dir.join(format!("{}.part", MODEL.file));
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .build()?;
    const WHY: &str = "The speech model could not be downloaded. Check your internet connection and try again; it will continue where it stopped.";
    job.report(0.0, "Downloading the speech model (first time only)");
    let have = fs::metadata(&part).map_or(0, |m| m.len());
    let mut request = client.get(MODEL.url);
    if have > 0 {
        request = request.header("Range", format!("bytes={have}-"));
    }
    let response = request.send().await.context(WHY)?;
    if response.status() == 416 {
        fs::remove_file(&part)?; // longer than the real file: start over next time
        bail!(WHY);
    }
    let response = response.error_for_status().context(WHY)?;
    let resumed = response.status() == 206;
    let mut done = if resumed { have } else { 0 };
    let total = done + response.content_length().unwrap_or(0);
    let mut file = fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part)?;
    let mut body = response.bytes_stream();
    loop {
        let chunk = tokio::select! {
            _ = job.cancel.cancelled() => bail!(CANCELLED),
            c = body.next() => c,
        };
        let Some(chunk) = chunk else { break };
        let chunk = chunk.context(WHY)?;
        file.write_all(&chunk).context("The speech model could not be saved. Is the disk full?")?;
        done += chunk.len() as u64;
        if total > 0 {
            let mb = |b: u64| b / 1_000_000;
            job.report(done as f64 / total as f64, &format!("Downloading the speech model (first time only), {} of {} MB", mb(done), mb(total)));
        }
    }
    file.sync_all()?;
    drop(file);
    if done < total {
        bail!(WHY);
    }
    let check = part.clone();
    let good = tokio::task::spawn_blocking(move || verify(&check)).await??;
    if !good {
        fs::remove_file(&part)?;
        bail!("The downloaded speech model was damaged. Please try again.");
    }
    fs::rename(&part, dir.join(MODEL.file))?;
    Ok(())
}

fn verify(path: &Path) -> Result<bool> {
    let mut f = fs::File::open(path)?;
    let mut hash = Sha256::new();
    std::io::copy(&mut f, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()) == MODEL.sha256)
}

/// Cut a range into pieces of at most `max` seconds, at the quietest moment near each cut.
fn pieces(range: Range, max: f64, loudness: &[u8]) -> Vec<Range> {
    let mut out = Vec::new();
    let mut start = range.start;
    while range.end - start > max {
        let index = |t: f64| ((t * peaks::PER_SECOND as f64) as usize).min(loudness.len());
        let (from, to) = (index(start + max * 0.9), index(start + max));
        let window = peaks::PER_SECOND / 5; // 0.2 s
        let quietest = loudness[from..to]
            .windows(window)
            .enumerate()
            .min_by_key(|(_, w)| w.iter().map(|&v| v as u32).sum::<u32>())
            .map(|(i, _)| (from + i + window / 2) as f64 / peaks::PER_SECOND as f64);
        let cut = quietest.unwrap_or(start + max);
        out.push(Range { start, end: cut });
        start = cut;
    }
    out.push(Range { start, end: range.end });
    out
}

/// Copy part of our own 16 kHz mono WAV into a new one.
fn slice_wav(from: &Path, to: &Path, range: Range) -> Result<()> {
    let mut src = fs::File::open(from).context("The sound of this video is missing. Close the project and open it again.")?;
    peaks::skip_to_samples(&mut src)?;
    let byte = |t: f64| (t * 16_000.0) as u64 * 2;
    src.seek(SeekFrom::Current(byte(range.start) as i64))?;
    let mut data = Vec::new();
    src.take(byte(range.end) - byte(range.start)).read_to_end(&mut data)?;
    let mut out = Vec::with_capacity(data.len() + 44);
    out.extend(b"RIFF");
    out.extend((36 + data.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    for (v, n) in [(16u32, 4), (1, 2), (1, 2), (16_000, 4), (32_000, 4), (2, 2), (16, 2)] {
        out.extend(&v.to_le_bytes()[..n]);
    }
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    fs::write(to, out)?;
    Ok(())
}

fn parse_words(json: &Value, offset: f64) -> Vec<Word> {
    let empty = Vec::new();
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let mut out: Vec<Word> = Vec::new();
    let mut add = |item: &Value| {
        let text = item["text"].as_str().unwrap_or("");
        let ms = |k: &str| item["offsets"][k].as_f64().map(|v| v / 1000.0 + offset);
        if let (false, Some(start), Some(end)) = (text.trim().is_empty(), ms("from"), ms("to")) {
            out.push(Word { start, end: end.max(start + 0.02), text: text.into() });
        }
    };
    for segment in json["transcription"].as_array().unwrap_or(&empty) {
        let words = list(&segment["words"]);
        if words.is_empty() {
            add(segment);
        }
        words.iter().for_each(&mut add);
    }
    out
}

/// Run the speech program on one WAV file. Paths are relative to `root`, because
/// the program may not cope with a Windows user name that isn't plain English.
async fn run_engine(job: &Job, root: &Path, wav: &str, out: &str, cpu_only: bool) -> Result<()> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().div_ceil(2).clamp(2, 12));
    let model = format!("models/{}", MODEL.file);
    // The installer carries a second copy that needs no graphics driver at all.
    let plain = tool("cpu/crispasr");
    let mut cmd = command(if cpu_only && plain.is_file() { plain } else { tool("crispasr") });
    cmd.current_dir(root)
        .args(["--backend", MODEL.backend, "-m", &model, "-l", "ja", "-f", wav, "-of", out, "-ojf", "-pp"])
        .args(["-t", &threads.to_string()])
        .stdout(std::process::Stdio::null());
    if cpu_only {
        cmd.arg("--no-gpu");
    }
    let mut child = cmd.spawn().context("The speech program could not be started. It should be installed with the app.")?;
    let mut stderr = child.stderr.take().unwrap();
    let mut text = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = tokio::select! {
            _ = job.cancel.cancelled() => {
                let _ = child.kill().await;
                bail!(CANCELLED);
            }
            n = stderr.read(&mut buf) => n?,
        };
        if n == 0 {
            break;
        }
        text.extend(&buf[..n]);
        let recent = String::from_utf8_lossy(&text[text.len().saturating_sub(200)..]).into_owned();
        let percent = recent.rsplit("progress =").next().filter(|_| recent.contains("progress ="));
        if let Some(p) = percent.and_then(|r| r.split('%').next()?.trim().parse::<f64>().ok()) {
            job.report(p / 100.0, "Listening to the speech");
        }
    }
    let status = child.wait().await?;
    let text = String::from_utf8_lossy(&text);
    log::write(format!("speech program finished ({status}):\n{}", text.trim()));
    if !status.success() {
        bail!("The speech program stopped with an error ({status}). Details are in the log.");
    }
    Ok(())
}

/// Transcribe `ranges` of a project's audio. Finished pieces are kept on disk, so
/// asking again for the same part costs nothing.
pub async fn transcribe(job: &Job, root: &Path, project: &str, ranges: &[Range]) -> Result<Vec<Word>> {
    let downloading = !model_ready(root);
    ensure_model(&job.part(0.0, 0.5), root).await?;
    let job = job.part(if downloading { 0.5 } else { 0.0 }, 1.0);

    let dir = root.join("projects").join(project);
    let cache = dir.join("transcripts");
    fs::create_dir_all(&cache)?;
    let loudness = fs::read(dir.join("peaks.bin")).unwrap_or_default();
    let todo: Vec<Range> = ranges.iter().flat_map(|r| pieces(*r, PIECE_SECONDS, &loudness)).collect();
    let total: f64 = todo.iter().map(|r| r.end - r.start).sum();
    let (mut before, mut words) = (0.0, Vec::new());
    let mut cpu_only = false;
    for r in todo {
        let part = job.part(before / total, (before + r.end - r.start) / total);
        before += r.end - r.start;
        let ms = |t: f64| (t * 1000.0).round() as u64;
        let saved = cache.join(format!("{}_{}-{}.json", MODEL.id, ms(r.start), ms(r.end)));
        if let Ok(done) = read_json::<Vec<Word>>(&saved) {
            words.extend(done);
            continue;
        }
        part.report(0.0, "Listening to the speech");
        slice_wav(&dir.join("audio.wav"), &dir.join("piece.wav"), r)?;
        let wav = format!("projects/{project}/piece.wav");
        let out = format!("projects/{project}/piece");
        let _ = fs::remove_file(dir.join("piece.json"));
        let mut result = run_engine(&part, root, &wav, &out, cpu_only).await;
        if result.is_err() && !cpu_only && !part.cancel.is_cancelled() {
            log::write("trying speech again without the graphics card");
            cpu_only = true;
            result = run_engine(&part, root, &wav, &out, true).await;
        }
        result?;
        let json: Value = read_json(&dir.join("piece.json")).context("The speech program gave no result")?;
        let found = parse_words(&json, r.start);
        write_json(&saved, &found)?;
        words.extend(found);
        let _ = fs::remove_file(dir.join("piece.wav"));
        let _ = fs::remove_file(dir.join("piece.json"));
    }
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn long_ranges_are_cut_where_it_is_quiet() {
        let mut loud = vec![100u8; 200 * 100];
        loud[200 * 28 + 100..200 * 29].fill(0); // silence at 28.5-29 s
        let got = pieces(Range { start: 0.0, end: 40.0 }, 30.0, &loud);
        assert_eq!(got.len(), 2);
        assert!((28.5..29.0).contains(&got[0].end), "{got:?}");
        assert_eq!((got[1].start, got[1].end), (got[0].end, 40.0));
        assert_eq!(pieces(Range { start: 5.0, end: 9.0 }, 30.0, &loud).len(), 1);
        assert_eq!(pieces(Range { start: 0.0, end: 70.0 }, 30.0, &[]).len(), 3);
    }

    #[test]
    fn words_are_read_and_shifted() {
        let j = json!({"transcription": [
            {"text": "今日は", "offsets": {"from": 0, "to": 900}, "words": [
                {"text": "今日", "offsets": {"from": 100, "to": 500}},
                {"text": " ", "offsets": {"from": 500, "to": 500}},
                {"text": "は", "offsets": {"from": 500, "to": 500}}]},
            {"text": "はい", "offsets": {"from": 1000, "to": 1400}}]});
        let w = parse_words(&j, 10.0);
        let got: Vec<_> = w.iter().map(|w| (w.text.as_str(), w.start)).collect();
        assert_eq!(got, [("今日", 10.1), ("は", 10.5), ("はい", 11.0)]);
        assert!(w.iter().all(|w| w.end > w.start));
    }

    #[test]
    fn wav_slices_have_the_right_samples() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("a.wav"), tmp.path().join("b.wav"));
        let samples: Vec<u8> = (0..32_000u32).flat_map(|i| ((i / 16_000 * 1000) as i16).to_le_bytes()).collect();
        let mut wav = b"RIFF\0\0\0\0WAVELIST\x04\0\0\0abcddata\0\0\0\0".to_vec();
        wav.extend(samples);
        fs::write(&a, wav).unwrap();
        slice_wav(&a, &b, Range { start: 1.0, end: 1.5 }).unwrap();
        let p = peaks::from_wav(&b).unwrap();
        assert_eq!((p.len(), p[0]), (100, (1000 >> 7) as u8));
    }
}
