//! Writing the finished clips.

use crate::{ffmpeg::{self, Quality}, job::Job, log, model::{Doc, Media, Range}, subtitles};
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::{fs, path::{Path, PathBuf}};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Mp4,
    Srt,
    Ass,
}

/// One file to write.
#[derive(Clone, Debug, Deserialize)]
pub struct Piece {
    pub name: String,
    /// None is the whole video.
    pub range: Option<Range>,
}

/// Make a title safe to use as a file name on Windows.
fn file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c })
        .take(120)
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches(['.', ' ']);
    let stem = clean.split('.').next().unwrap_or("").to_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")));
    match clean {
        "" => "video".into(),
        c if device => format!("{c}_"),
        c => c.into(),
    }
}

/// A path that doesn't exist yet, so exporting never overwrites anything.
fn free_path(dir: &Path, name: &str, ext: &str) -> PathBuf {
    let name = file_name(name);
    std::iter::once(dir.join(format!("{name}.{ext}")))
        .chain((2..).map(|n| dir.join(format!("{name} ({n}).{ext}"))))
        .find(|p| !p.exists())
        .unwrap()
}

pub struct Export<'a> {
    pub video: &'a Path,
    pub media: &'a Media,
    pub doc: &'a Doc,
    pub format: Format,
    pub out_dir: &'a Path,
    pub work_dir: &'a Path,
}

impl Export<'_> {
    pub async fn run(&self, job: &Job, pieces: &[Piece]) -> Result<Vec<PathBuf>> {
        if pieces.is_empty() {
            bail!("There is nothing selected to export.");
        }
        fs::create_dir_all(self.out_dir).context("The export folder could not be opened")?;
        let mut written = Vec::new();
        for (i, piece) in pieces.iter().enumerate() {
            let n = pieces.len() as f64;
            let part = job.part(i as f64 / n, (i + 1) as f64 / n);
            written.push(self.one(&part, piece).await?);
        }
        job.report(1.0, "Done");
        Ok(written)
    }

    async fn one(&self, job: &Job, piece: &Piece) -> Result<PathBuf> {
        let whole = Range { start: 0.0, end: self.media.duration };
        let range = piece.range.map_or(whole, |r| Range { start: r.start.max(0.0), end: r.end.min(whole.end) });
        if range.end <= range.start {
            bail!("“{}” is outside the video.", piece.name);
        }
        let lines = subtitles::within(&self.doc.lines, range);
        let style = &self.doc.style;
        let ass = || subtitles::ass(&lines, style, self.media.width, self.media.height);
        let text = match self.format {
            Format::Srt => Some(("srt", subtitles::srt(&lines, style))),
            Format::Ass => Some(("ass", ass())),
            Format::Mp4 => None,
        };
        if let Some((ext, text)) = text {
            let out = free_path(self.out_dir, &piece.name, ext);
            fs::write(&out, text).with_context(|| format!("Could not write {}", out.display()))?;
            return Ok(out);
        }

        // ffmpeg runs inside the work folder so the subtitle file needs no path:
        // its filter syntax can't cope with Windows ones like C:\...
        fs::write(self.work_dir.join("burn.ass"), ass())?;
        let out = free_path(self.out_dir, &piece.name, "mp4");
        let part = out.with_extension("part.mp4");
        let length = range.end - range.start;
        let args = |codec: Vec<String>| {
            let mut a: Vec<String> = Vec::new();
            let mut add = |items: &[&str]| a.extend(items.iter().map(|s| s.to_string()));
            add(&["-ss", &format!("{:.3}", range.start), "-t", &format!("{length:.3}")]);
            add(&["-i", &self.video.to_string_lossy(), "-map", "0:v:0", "-map", "0:a:0?", "-sn", "-dn"]);
            // H.264 needs even dimensions.
            add(&["-vf", "crop=trunc(iw/2)*2:trunc(ih/2)*2,subtitles=burn.ass,format=yuv420p"]);
            a.extend(codec);
            a.extend(["-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"].map(String::from));
            a.push(part.to_string_lossy().into_owned());
            a
        };
        let message = format!("Exporting {}", piece.name);
        let result = ffmpeg::encode(job, Quality::Export, Some(self.work_dir), length, &message, args).await;
        if let Err(e) = result {
            let _ = fs::remove_file(&part);
            return Err(e);
        }
        fs::rename(&part, &out)?;
        log::write(format!("exported {}", out.display()));
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_safe_on_windows() {
        assert_eq!(file_name("【切り抜き】 何: これ?/最高"), "【切り抜き】 何 これ 最高");
        assert_eq!(file_name(" ... "), "video");
        assert_eq!(file_name("con"), "con_");
        assert_eq!(file_name("COM1.a"), "COM1.a_");
    }

    #[test]
    fn existing_files_are_kept() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("a.srt"), "").unwrap();
        fs::write(tmp.path().join("a (2).srt"), "").unwrap();
        assert_eq!(free_path(tmp.path(), "a", "srt"), tmp.path().join("a (3).srt"));
    }
}
