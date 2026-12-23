//! Turning lines into SRT and ASS subtitle files.

use crate::model::{Align, Doc, Line, Place, Pos, Range, Row, Style, TextStyle};

/// Lines inside `range`, with times counted from its start.
pub fn within(lines: &[Line], range: Range) -> Vec<Line> {
    let mut out: Vec<Line> = lines
        .iter()
        .filter(|l| l.end > range.start && l.start < range.end)
        .map(|l| Line {
            start: (l.start - range.start).max(0.0),
            end: l.end.min(range.end) - range.start,
            ..l.clone()
        })
        .collect();
    out.sort_by(|a, b| a.start.total_cmp(&b.start));
    out
}

/// What goes on screen for a line, or None when there is nothing to show.
fn texts<'a>(line: &'a Line, style: &Style) -> Option<(&'a str, Option<&'a str>)> {
    let (source, target) = (line.source.trim(), line.target.trim());
    match (target.is_empty(), source.is_empty()) {
        (true, _) => (style.bilingual && !source.is_empty()).then_some((source, None)),
        (false, false) if style.bilingual => Some((target, Some(source))),
        _ => Some((target, None)),
    }
}

/// Split a time into h, m, s and a remainder. Rounds first, so 1.9996 s is 2.000 s.
fn split_time(t: f64, per_second: u64) -> (u64, u64, u64, u64) {
    let units = (t.max(0.0) * per_second as f64).round() as u64;
    let s = units / per_second;
    (s / 3600, s / 60 % 60, s % 60, units % per_second)
}

/// `doc` gives the styles and speakers; its own lines are not looked at.
pub fn srt(lines: &[Line], doc: &Doc) -> String {
    let time = |t| {
        let (h, m, s, ms) = split_time(t, 1000);
        format!("{h:02}:{m:02}:{s:02},{ms:03}")
    };
    // The byte-order mark makes players on Chinese Windows read the file as UTF-8.
    let mut out = String::from("\u{feff}");
    for (i, (line, (top, below))) in lines.iter().filter_map(|l| Some((l, texts(l, doc.style_of(l).1)?))).enumerate() {
        out += &format!("{}\r\n{} --> {}\r\n{}\r\n", i + 1, time(line.start), time(line.end), top.replace('\n', "\r\n"));
        if let Some(below) = below {
            out += &format!("{}\r\n", below.replace('\n', "\r\n"));
        }
        out += "\r\n";
    }
    out
}

fn ass_color(hex: &str) -> String {
    let h = hex.trim_start_matches('#');
    match (h.len() == 6 && h.is_ascii()).then(|| (&h[0..2], &h[2..4], &h[4..6])) {
        Some((r, g, b)) => format!("&H00{b}{g}{r}").to_uppercase(),
        None => "&H00FFFFFF".into(),
    }
}

/// Text can't be allowed to look like ASS formatting commands.
fn ass_text(text: &str) -> String {
    text.replace('\\', "\u{29f5}").replace('{', "\u{ff5b}").replace('}', "\u{ff5d}").replace('\n', "\\N")
}

/// The size of the drawing area subtitles are laid out in: short side 1080.
pub fn canvas(width: u32, height: u32) -> (u32, u32) {
    let short = width.min(height).max(1) as f64;
    let scale = |v: u32| (v as f64 * 1080.0 / short).round() as u32;
    (scale(width), scale(height))
}

/// Formatting for the original line, which a style has no room for.
fn ass_override(t: &TextStyle) -> String {
    let color = |hex: &str| ass_color(hex).replacen("&H00", "&H", 1) + "&";
    let font = ass_text(&t.font.replace([',', '\n'], " "));
    format!("{{\\fn{font}\\fs{}\\b{}\\1c{}\\3c{}\\bord{}\\shad{}}}", t.size, t.weight, color(&t.color), color(&t.outline_color), t.outline_width, t.shadow)
}

/// Left, middle and right on the bottom row of the keypad that ASS numbers positions by.
fn column(align: Align) -> u8 {
    match align {
        Align::Left => 1,
        Align::Center => 2,
        Align::Right => 3,
    }
}

/// The number of one of the nine standard places.
fn keypad(align: Align, row: Row) -> u8 {
    column(align) + match row { Row::Bottom => 0, Row::Middle => 3, Row::Top => 6 }
}

fn ass_style(name: &str, style: &Style, side: u32) -> String {
    format!(
        "Style: {name},{font},{size},{color},{color},{outline},&H00000000,{bold},0,0,0,100,100,0,0,1,{ow},{shadow},{align},{side},{side},{margin},1\n",
        font = style.font.replace([',', '\n'], " "),
        size = style.size,
        color = ass_color(&style.color),
        outline = ass_color(&style.outline_color),
        bold = if style.weight >= 600 { -1 } else { 0 },
        ow = style.outline_width,
        shadow = style.shadow,
        align = keypad(style.align, style.row),
        margin = style.margin.round() as i64,
    )
}

/// `doc` gives the styles and speakers; its own lines are not looked at.
pub fn ass(lines: &[Line], doc: &Doc, width: u32, height: u32) -> String {
    let (w, h) = canvas(width, height);
    let time = |t: f64| {
        // Rounded down, so a line that starts on a frame is there for that whole frame.
        let (h, m, s, cs) = split_time((t * 100.0 + 1e-4).floor() / 100.0, 100);
        format!("{h}:{m:02}:{s:02}.{cs:02}")
    };
    let side = w / 20;
    // Numbered, because two speakers may share a name.
    let plain = |s: &str| s.replace([',', '\n', '\r'], " ").trim().to_string();
    let names: Vec<String> = doc.speakers.iter().enumerate().map(|(i, s)| format!("{} {}", i + 1, plain(&s.name)).trim().to_string()).collect();
    let mut out = format!(
        "\u{feff}[Script Info]\nScriptType: v4.00+\nPlayResX: {w}\nPlayResY: {h}\nWrapStyle: 0\n\
         ScaledBorderAndShadow: yes\nYCbCr Matrix: None\n\n[V4+ Styles]\n\
         Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, \
         Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, \
         MarginR, MarginV, Encoding\n",
    );
    out += &ass_style("Default", &doc.style, side);
    for (name, speaker) in names.iter().zip(&doc.speakers) {
        out += &ass_style(name, &speaker.style, side);
    }
    out += "\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";
    for line in lines {
        let (speaker, style) = doc.style_of(line);
        let Some((top, below)) = texts(line, style) else { continue };
        let source = style.source_style();
        let (style_name, name) = speaker.map_or(("Default", String::new()), |i| (names[i].as_str(), plain(&doc.speakers[i].name)));
        let mut say = |margin: i64, text: &str| {
            out += &format!("Dialogue: 0,{},{},{style_name},{name},0,0,{margin},,{text}\n", time(line.start), time(line.end));
        };
        let at = |align, p: Pos| format!("{{\\an{}\\pos({:.0},{:.0})}}", column(align) + 3, p.x * w as f64, p.y * h as f64);
        // The original apart from the translation, when it has a place of its own.
        let apart = |text: &str, to: Place| match to.pos {
            Some(p) => (0, format!("{}{}{}", at(to.align, p), ass_override(&source), ass_text(text))),
            // A margin of 0 would mean the style's.
            None => ((to.margin.round() as i64).max(1), format!("{{\\an{}}}{}{}", keypad(to.align, to.row), ass_override(&source), ass_text(text))),
        };
        if let (true, Some(to)) = (line.target.trim().is_empty(), source.place) {
            let (margin, text) = apart(top, to);
            say(margin, &text);
            continue;
        }
        let mut text = line.pos.or(style.pos).map_or(String::new(), |p| at(style.align, p));
        if line.target.trim().is_empty() {
            text += &ass_override(&source);
        } else if !matches!(style.weight, 400 | 700) {
            // A style can only say bold or not.
            text += &format!("{{\\b{}}}", style.weight);
        }
        text += &ass_text(top);
        match (below, source.place) {
            (Some(below), None) => {
                text += &format!("\\N{}{}", ass_override(&source), ass_text(below));
                say(0, &text);
            }
            (Some(below), Some(to)) => {
                say(0, &text);
                let (margin, text) = apart(below, to);
                say(margin, &text);
            }
            _ => say(0, &text),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Speaker;

    fn line(start: f64, end: f64, source: &str, target: &str) -> Line {
        Line { id: "x".into(), start, end, source: source.into(), target: target.into(), speaker: None, pos: None }
    }

    #[test]
    fn times_round_without_overflowing() {
        let out = srt(&[line(1.9996, 3599.9999, "", "好")], &Doc::default());
        assert!(out.contains("00:00:02,000 --> 01:00:00,000"), "{out}");
        let out = ass(&[line(1.996, 2.5, "", "好")], &Doc::default(), 1920, 1080);
        assert!(out.contains("0:00:01.99,0:00:02.50"), "{out}");
    }

    #[test]
    fn clip_lines_are_cut_and_shifted() {
        let lines = [line(1.0, 3.0, "", "a"), line(9.0, 12.0, "", "b"), line(20.0, 21.0, "", "c")];
        let got = within(&lines, Range { start: 2.0, end: 10.0 });
        let times: Vec<_> = got.iter().map(|l| (l.start, l.end, l.target.as_str())).collect();
        assert_eq!(times, [(0.0, 1.0, "a"), (7.0, 8.0, "b")]);
    }

    #[test]
    fn untranslated_lines_are_left_out_of_chinese_only_files() {
        let lines = [line(0.0, 1.0, "はい", ""), line(1.0, 2.0, "ええ", "对")];
        let plain = srt(&lines, &Doc::default());
        assert!(!plain.contains("はい") && plain.contains("1\r\n00:00:01"));
        let both = srt(&lines, &Doc { style: Style { bilingual: true, ..Style::default() }, ..Doc::default() });
        assert!(both.contains("はい") && both.contains("对\r\nええ"));
    }

    #[test]
    fn text_cannot_inject_formatting() {
        let out = ass(&[line(0.0, 1.0, "", "{\\fs999}hi\nyo")], &Doc::default(), 1080, 1920);
        assert!(out.contains("｛⧵fs999｝hi\\Nyo") && out.contains("PlayResX: 1080\nPlayResY: 1920"), "{out}");
    }

    #[test]
    fn speakers_have_their_own_style_and_place() {
        let speaker = |id: &str, name: &str, style| Speaker { id: id.into(), name: name.into(), color: "#000000".into(), style };
        let doc = Doc {
            speakers: vec![
                speaker("a", "佐藤, A", Style { row: Row::Top, ..Style::default() }),
                speaker("b", "", Style { pos: Some(Pos { x: 0.25, y: 0.5 }), ..Style::default() }),
            ],
            ..Doc::default()
        };
        let said = |by: &str, pos| Line { speaker: Some(by.into()), pos, ..line(0.0, 1.0, "", "好") };
        let lines = [said("a", None), said("b", None), said("a", Some(Pos { x: 0.5, y: 0.1 })), said("gone", None)];
        let out = ass(&lines, &doc, 1920, 1080);
        assert!(out.contains("Style: 1 佐藤  A,Microsoft YaHei") && out.contains("Style: 2,"), "{out}");
        assert!(out.contains(",1 佐藤  A,佐藤  A,0,0,0,,好") && out.contains(",2,,0,0,0,,{\\an5\\pos(480,540)}好"), "{out}");
        assert!(out.contains("{\\an5\\pos(960,108)}好") && out.contains(",Default,,0,0,0,,好"), "{out}");
    }

    #[test]
    fn weight_and_alignment_reach_the_file() {
        let doc = Doc { style: Style { weight: 500, align: Align::Left, row: Row::Top, ..Style::default() }, ..Doc::default() };
        let out = ass(&[line(0.0, 1.0, "", "好")], &doc, 1920, 1080);
        assert!(out.contains(",0,0,0,0,100,100,0,0,1,4,0,7,") && out.contains("{\\b500}好"), "{out}");
        let old: Style = serde_json::from_str(r#"{"font":"A","bold":false}"#).unwrap();
        assert_eq!((old.weight, old.align), (400, Align::Center));
        let old: Style = serde_json::from_str(r#"{"top":true}"#).unwrap();
        assert_eq!(old.row, Row::Top);
    }

    #[test]
    fn the_original_has_its_own_look() {
        let source = TextStyle { font: "Yu Gothic".into(), size: 40.0, weight: 400, color: "#FFEE00".into(), outline_color: "#112233".into(), outline_width: 2.5, shadow: 4.0, place: None };
        let doc = Doc { style: Style { bilingual: true, row: Row::Middle, source: Some(source), ..Style::default() }, ..Doc::default() };
        let out = ass(&[line(0.0, 1.0, "はい", "是"), line(2.0, 3.0, "はい", "")], &doc, 1920, 1080);
        let look = "{\\fnYu Gothic\\fs40\\b400\\1c&H00EEFF&\\3c&H332211&\\bord2.5\\shad4}はい";
        assert!(out.contains(&format!(",是\\N{look}")) && out.contains(&format!(",,{look}")), "{out}");
        assert!(out.contains(",0,5,96,96,48,1"), "{out}");
    }

    #[test]
    fn the_original_can_go_somewhere_else() {
        let to = Place { align: Align::Right, row: Row::Top, margin: 30.0, pos: None };
        let with = |place| {
            let style = Style { bilingual: true, ..Style::default() };
            let source = Some(TextStyle { place: Some(place), ..style.source_style() });
            ass(&[line(0.0, 1.0, "はい", "是"), line(2.0, 3.0, "ええ", "")], &Doc { style: Style { source, ..style }, ..Doc::default() }, 1920, 1080)
        };
        let out = with(to);
        assert!(out.contains(",0,0,0,,是\n") && out.contains(",0,0,30,,{\\an9}{\\fn") && out.matches("Dialogue").count() == 3, "{out}");
        let out = with(Place { pos: Some(Pos { x: 0.5, y: 0.25 }), ..to });
        assert!(out.contains("{\\an6\\pos(960,270)}{\\fnMicrosoft"), "{out}");
    }

    #[test]
    fn colours_are_blue_green_red() {
        assert_eq!(ass_color("#FF8001"), "&H000180FF");
        assert_eq!(ass_color("nonsense"), "&H00FFFFFF");
    }
}
