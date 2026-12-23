//! The saved shape of a project. The UI edits a `Doc`; everything else about a
//! project is owned by the Rust side.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Clip {
    pub id: String,
    pub start: f64,
    pub end: f64,
    #[serde(default)]
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Line {
    pub id: String,
    pub start: f64,
    pub end: f64,
    /// What was said.
    pub source: String,
    /// The translation shown on screen.
    pub target: String,
    /// Id of who says it. Lines without one use the document's own style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    /// Where this one line goes, instead of where its style puts it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<Pos>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    Left,
    #[default]
    Center,
    Right,
}

fn weight<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Weight {
        Bold(bool),
        Number(u16),
    }
    Ok(match Weight::deserialize(d)? {
        Weight::Bold(bold) => if bold { 700 } else { 400 },
        Weight::Number(n) => n,
    })
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Row {
    Top,
    Middle,
    #[default]
    Bottom,
}

fn row<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Row, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Saved {
        Top(bool),
        Row(Row),
    }
    Ok(match Saved::deserialize(d)? {
        Saved::Top(top) => if top { Row::Top } else { Row::Bottom },
        Saved::Row(row) => row,
    })
}

/// Where the text is held: halfway its height, and at its left edge, middle or right edge
/// depending on the alignment. As shares of the picture's width and height.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Pos {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Style {
    pub font: String,
    /// Sizes are in units where the short side of the video is 1080.
    pub size: f64,
    /// 100 to 900; 400 is regular and 700 bold. Before 0.6 this was `bold`, yes or no.
    #[serde(alias = "bold", deserialize_with = "weight")]
    pub weight: u16,
    pub align: Align,
    pub color: String,
    pub outline_color: String,
    pub outline_width: f64,
    /// How far the shadow falls; 0 is none.
    pub shadow: f64,
    /// With `align`, one of the nine standard places. Before 0.7 this was `top`, yes or no.
    #[serde(alias = "top", deserialize_with = "row")]
    pub row: Row,
    /// Distance from the top or bottom edge.
    pub margin: f64,
    /// A free place in the picture, instead of `row` and `margin`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pos: Option<Pos>,
    /// Show the original line under the translation.
    pub bilingual: bool,
    /// How the original looks. Until it is given a look of its own, it is like the translation, but smaller.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<TextStyle>,
}

/// Where the original goes when it has a place of its own, instead of under the translation.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Place {
    pub align: Align,
    pub row: Row,
    pub margin: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pos: Option<Pos>,
}

/// The look of the original line; everything else about it comes from its `Style`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TextStyle {
    pub font: String,
    pub size: f64,
    pub weight: u16,
    pub color: String,
    pub outline_color: String,
    pub outline_width: f64,
    #[serde(default)]
    pub shadow: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
}

impl Style {
    /// Keep in step with `sourceOf` in src/lib/edit.ts.
    pub fn source_style(&self) -> TextStyle {
        self.source.clone().unwrap_or_else(|| TextStyle {
            font: self.font.clone(),
            size: (self.size * 0.6).round(),
            weight: self.weight,
            color: self.color.clone(),
            outline_color: self.outline_color.clone(),
            outline_width: self.outline_width,
            shadow: self.shadow,
            place: None,
        })
    }
}

impl Default for Style {
    fn default() -> Self {
        Style {
            font: "Microsoft YaHei".into(),
            size: 72.0,
            weight: 700,
            align: Align::Center,
            color: "#FFFFFF".into(),
            outline_color: "#000000".into(),
            outline_width: 4.0,
            shadow: 0.0,
            row: Row::Bottom,
            margin: 48.0,
            pos: None,
            bilingual: false,
            source: None,
        }
    }
}

/// Someone who talks in the video. Each has a track in the timeline and a look of their own.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Speaker {
    pub id: String,
    pub name: String,
    /// Marks them in the app; the subtitle's own colours are in `style`.
    pub color: String,
    pub style: Style,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Doc {
    pub clips: Vec<Clip>,
    pub lines: Vec<Line>,
    pub style: Style,
    pub speakers: Vec<Speaker>,
    /// The show and the names in it, in the user's own words. The translator reads it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
}

impl Doc {
    /// Number of the line's speaker, and the style the line is drawn in.
    pub fn style_of(&self, line: &Line) -> (Option<usize>, &Style) {
        let i = line.speaker.as_ref().and_then(|id| self.speakers.iter().position(|s| s.id == *id));
        (i, i.map_or(&self.style, |i| &self.speakers[i].style))
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        let bad = |start: f64, end: f64| !start.is_finite() || !end.is_finite() || start < 0.0 || end <= start;
        if self.lines.iter().any(|l| bad(l.start, l.end)) {
            anyhow::bail!("A subtitle line has an end time that is not after its start time.");
        }
        if self.clips.iter().any(|c| bad(c.start, c.end)) {
            anyhow::bail!("A clip has an end time that is not after its start time.");
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub video_path: String,
    pub updated_ms: u64,
    #[serde(default)]
    pub doc: Doc,
}

/// Facts about the video, written once its preview and audio are ready.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    pub duration: f64,
    /// Size as displayed, after rotation and pixel aspect ratio.
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub has_audio: bool,
    /// Of the video's own sound. 0 when not known.
    #[serde(default)]
    pub sample_rate: u32,
    /// The original file plays in the app window without a converted copy.
    pub direct: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Word {
    pub start: f64,
    pub end: f64,
    pub text: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Range {
    pub start: f64,
    pub end: f64,
}

/// Sort and join overlapping ranges, so no moment is processed twice.
pub fn merge_ranges(mut ranges: Vec<Range>) -> Vec<Range> {
    ranges.retain(|r| r.end > r.start);
    ranges.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut out: Vec<Range> = Vec::new();
    for r in ranges {
        match out.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..10].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_ranges_are_joined() {
        let r = |start, end| Range { start, end };
        assert_eq!(
            merge_ranges(vec![r(10.0, 20.0), r(0.0, 5.0), r(15.0, 30.0), r(40.0, 40.0)]),
            vec![r(0.0, 5.0), r(10.0, 30.0)]
        );
    }
}
