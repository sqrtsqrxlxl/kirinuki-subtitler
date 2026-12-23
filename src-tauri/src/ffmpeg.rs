//! Finding and running ffmpeg.

use crate::{job::{Job, CANCELLED}, log, model::Media};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::{ffi::OsStr, path::{Path, PathBuf}, process::Stdio, sync::OnceLock};
use tokio::{io::{AsyncBufReadExt, AsyncReadExt, BufReader}, process::Command, sync::OnceCell};

static BUNDLED: OnceLock<PathBuf> = OnceLock::new();

/// Folder of helper programs shipped with the app.
pub fn set_bundled_dir(dir: PathBuf) {
    let _ = BUNDLED.set(dir);
}

/// Path of a helper program: the copy shipped with the app, else whatever is on PATH.
pub fn tool(name: &str) -> PathBuf {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    BUNDLED.get().map(|d| d.join(&file)).filter(|p| p.is_file()).unwrap_or_else(|| {
        PathBuf::from(&file).file_name().map(PathBuf::from).unwrap_or_default()
    })
}

/// A child process that shows no console window and dies with its handle.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut c = Command::new(program);
    c.kill_on_drop(true).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    c
}

fn last_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}

/// Run ffmpeg, reporting progress against `duration` seconds of output.
pub async fn run(job: &Job, args: &[String], cwd: Option<&Path>, duration: f64, message: &str) -> Result<()> {
    job.check()?;
    log::write(format!("ffmpeg {}", args.join(" ")));
    let mut cmd = command(tool("ffmpeg"));
    cmd.args(["-hide_banner", "-loglevel", "warning", "-y", "-nostats", "-progress", "pipe:1"]).args(args);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn().context("ffmpeg could not be started. It should be installed with the app.")?;
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut stderr = child.stderr.take().unwrap();
    let errors = tokio::spawn(async move {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf).await;
        String::from_utf8_lossy(&buf).into_owned()
    });
    loop {
        tokio::select! {
            _ = job.cancel.cancelled() => {
                let _ = child.kill().await;
                bail!(CANCELLED);
            }
            line = lines.next_line() => match line? {
                Some(line) => {
                    if let Some(us) = line.strip_prefix("out_time_us=").and_then(|v| v.trim().parse::<f64>().ok()) {
                        if duration > 0.0 {
                            job.report(us / 1e6 / duration, message);
                        }
                    }
                }
                None => break,
            }
        }
    }
    let status = child.wait().await?;
    let errors = errors.await.unwrap_or_default();
    if !status.success() {
        log::write(format!("ffmpeg failed ({status}): {}", last_lines(&errors, 30)));
        bail!("ffmpeg reported a problem:\n{}", last_lines(&errors, 4));
    }
    Ok(())
}

async fn probe_json(video: &Path) -> Result<Value> {
    let out = command(tool("ffprobe"))
        .args(["-v", "error", "-show_format", "-show_streams", "-of", "json"])
        .arg(video)
        .output()
        .await
        .context("ffprobe could not be started. It should be installed with the app.")?;
    if !out.status.success() {
        bail!("This file could not be read as a video:\n{}", last_lines(&String::from_utf8_lossy(&out.stderr), 3));
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

/// How a source file can be shown in the app window.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Preview {
    Direct,
    Remux,
    Encode,
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}

fn ratio(v: &Value, separator: char) -> Option<f64> {
    let (a, b) = v.as_str()?.split_once(separator)?;
    let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
    (a > 0.0 && b > 0.0).then_some(a / b)
}

fn describe(info: &Value) -> Result<(Media, Preview)> {
    let empty = Vec::new();
    let streams = info["streams"].as_array().unwrap_or(&empty);
    let of_type = |t: &str| {
        streams.iter().find(|s| s["codec_type"] == t && s["disposition"]["attached_pic"] != 1)
    };
    let video = of_type("video").ok_or_else(|| anyhow!("This file has no video in it."))?;
    let audio = of_type("audio");

    let duration = number(&info["format"]["duration"]).or_else(|| number(&video["duration"])).unwrap_or(0.0);
    if duration <= 0.0 {
        bail!("The length of this video could not be read. The file may be incomplete.");
    }
    let mut width = number(&video["width"]).unwrap_or(0.0) * ratio(&video["sample_aspect_ratio"], ':').unwrap_or(1.0);
    let mut height = number(&video["height"]).unwrap_or(0.0);
    let rotation = video["side_data_list"].as_array().into_iter().flatten().find_map(|d| number(&d["rotation"]));
    if rotation.is_some_and(|r| (r.abs() - 90.0).abs() < 1.0 || (r.abs() - 270.0).abs() < 1.0) {
        std::mem::swap(&mut width, &mut height);
    }

    let container = info["format"]["format_name"].as_str().unwrap_or("");
    let vcodec = video["codec_name"].as_str().unwrap_or("");
    let acodec = audio.map(|a| a["codec_name"].as_str().unwrap_or(""));
    let eight_bit = matches!(video["pix_fmt"].as_str(), Some("yuv420p" | "yuvj420p"));
    let plays = eight_bit
        && matches!(vcodec, "h264" | "vp9" | "vp8" | "av1")
        && matches!(acodec, None | Some("aac" | "mp3" | "opus"));
    let is_mp4 = container.contains("mp4");
    let is_webm = container.contains("webm") && vcodec != "h264" && matches!(acodec, None | Some("opus"));
    let preview = match plays {
        true if is_mp4 => Preview::Direct,
        // ffprobe calls every Matroska file "matroska,webm"; browsers accept the webm codecs in either.
        true if is_webm => Preview::Direct,
        true if vcodec != "vp8" => Preview::Remux,
        _ => Preview::Encode,
    };
    let media = Media {
        duration,
        width: width.round() as u32,
        height: height.round() as u32,
        fps: ratio(&video["avg_frame_rate"], '/').unwrap_or(30.0),
        has_audio: audio.is_some(),
        sample_rate: audio.and_then(|a| number(&a["sample_rate"])).unwrap_or(0.0) as u32,
        direct: preview == Preview::Direct,
    };
    Ok((media, preview))
}

/// Facts written before 0.8 lack the sample rate.
pub async fn sample_rate(video: &Path) -> Result<u32> {
    Ok(describe(&probe_json(video).await?)?.0.sample_rate)
}

/// Get a video ready to work on: a playable preview, 16 kHz audio and a thumbnail.
/// `force_encode` is for files the app window turned out not to be able to play.
pub async fn prepare(job: &Job, video: &Path, dir: &Path, force_encode: bool) -> Result<Media> {
    job.report(0.0, "Reading the video");
    let (mut media, mut preview) = describe(&probe_json(video).await?)?;
    if force_encode {
        preview = Preview::Encode;
        media.direct = false;
    }
    log::write(format!("prepare {}: {media:?} {preview:?}", video.display()));
    let input = video.to_string_lossy().into_owned();
    let s = |args: &[&str]| args.iter().map(|a| a.to_string()).collect::<Vec<_>>();

    if media.has_audio {
        let part = dir.join("audio.part.wav");
        let mut args = s(&["-i", &input, "-map", "0:a:0", "-vn", "-ac", "1"]);
        // first_pts=0 keeps the audio lined up when it starts later than the picture.
        args.extend(s(&["-af", "aresample=16000:async=1:first_pts=0", "-c:a", "pcm_s16le", &part.to_string_lossy()]));
        let end = if preview == Preview::Direct { 0.95 } else { 0.3 };
        run(&job.part(0.02, end), &args, None, media.duration, "Reading the sound").await?;
        std::fs::rename(&part, dir.join("audio.wav"))?;
    }

    let part = dir.join("preview.part.mp4");
    let part_name = part.to_string_lossy().into_owned();
    let maps = s(&["-i", &input, "-map", "0:v:0", "-map", "0:a:0?", "-sn", "-dn"]);
    let finish = s(&["-movflags", "+faststart", &part_name]);
    let made = match preview {
        Preview::Direct => false,
        Preview::Remux => {
            let args = [maps, s(&["-c", "copy"]), finish].concat();
            run(&job.part(0.3, 0.95), &args, None, media.duration, "Preparing the preview").await?;
            true
        }
        Preview::Encode => {
            let shrink = s(&["-vf", "scale=w='if(gt(iw,ih),-2,min(720,iw))':h='if(gt(iw,ih),min(720,ih),-2)',format=yuv420p"]);
            let audio = s(&["-c:a", "aac", "-b:a", "128k"]);
            encode(&job.part(0.3, 0.95), Quality::Preview, None, media.duration, "Converting the video for preview", |codec| {
                [maps.clone(), shrink.clone(), codec, audio.clone(), finish.clone()].concat()
            })
            .await?;
            true
        }
    };
    if made {
        std::fs::rename(&part, dir.join("preview.mp4"))?;
    }

    let at = format!("{:.2}", (media.duration * 0.1).min(60.0));
    let thumb = dir.join("thumb.jpg").to_string_lossy().into_owned();
    let args = s(&["-ss", &at, "-i", &input, "-frames:v", "1", "-vf", "scale=320:-2", "-update", "1", &thumb]);
    if let Err(e) = run(job, &args, None, 0.0, "").await {
        job.check()?;
        log::write(format!("no thumbnail: {e}"));
    }
    job.report(1.0, "Ready");
    Ok(media)
}

#[derive(Clone, Copy, Debug)]
pub enum Quality {
    Preview,
    Export,
}

fn codec_args(encoder: &str, quality: Quality) -> Vec<String> {
    let args: &[&str] = match (encoder, quality) {
        ("h264_nvenc", Quality::Preview) => &["-preset", "p2", "-cq", "28", "-b:v", "0"],
        ("h264_nvenc", Quality::Export) => &["-preset", "p6", "-tune", "hq", "-rc", "vbr", "-cq", "19", "-b:v", "0"],
        ("h264_qsv", Quality::Preview) => &["-preset", "veryfast", "-global_quality", "28"],
        ("h264_qsv", Quality::Export) => &["-preset", "slow", "-global_quality", "19"],
        ("h264_amf", Quality::Preview) => &["-quality", "speed", "-rc", "cqp", "-qp_i", "28", "-qp_p", "28"],
        ("h264_amf", Quality::Export) => &["-quality", "quality", "-rc", "cqp", "-qp_i", "19", "-qp_p", "19"],
        (_, Quality::Preview) => &["-preset", "ultrafast", "-crf", "24"],
        (_, Quality::Export) => &["-preset", "fast", "-crf", "18"],
    };
    // Frequent keyframes make seeking in the preview quick.
    let gop: &[&str] = if matches!(quality, Quality::Preview) { &["-g", "30"] } else { &[] };
    ["-c:v", encoder].iter().chain(args).chain(gop).map(|a| a.to_string()).collect()
}

/// The graphics card's video encoder if one really works here, else the processor.
async fn best_encoder() -> &'static str {
    static FOUND: OnceCell<&'static str> = OnceCell::const_new();
    FOUND
        .get_or_init(|| async {
            for encoder in ["h264_nvenc", "h264_qsv", "h264_amf"] {
                let test = command(tool("ffmpeg"))
                    .args(["-v", "error", "-f", "lavfi", "-i", "color=black:s=640x360:d=0.2", "-pix_fmt", "yuv420p"])
                    .args(codec_args(encoder, Quality::Export))
                    .args(["-f", "null", "-"])
                    .status()
                    .await;
                if test.is_ok_and(|s| s.success()) {
                    log::write(format!("video encoder: {encoder}"));
                    return encoder;
                }
            }
            log::write("video encoder: libx264 (no working graphics card encoder)");
            "libx264"
        })
        .await
}

/// Encode video with the fastest encoder that works, falling back to the processor.
pub async fn encode(
    job: &Job, quality: Quality, cwd: Option<&Path>, duration: f64, message: &str,
    args: impl Fn(Vec<String>) -> Vec<String>,
) -> Result<()> {
    let encoder = best_encoder().await;
    let result = run(job, &args(codec_args(encoder, quality)), cwd, duration, message).await;
    if result.is_ok() || encoder == "libx264" || job.cancel.is_cancelled() {
        return result;
    }
    log::write(format!("{encoder} failed, trying again with libx264"));
    run(job, &args(codec_args("libx264", quality)), cwd, duration, message).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn info(container: &str, v: &str, pix: &str, a: Option<&str>) -> Value {
        let mut streams = vec![json!({"codec_type":"video","codec_name":v,"pix_fmt":pix,"width":1920,"height":1080,"avg_frame_rate":"30000/1001"})];
        if let Some(a) = a {
            streams.push(json!({"codec_type":"audio","codec_name":a}));
        }
        json!({"format":{"format_name":container,"duration":"12.5"},"streams":streams})
    }

    #[test]
    fn picks_the_cheapest_working_preview() {
        let kind = |c, v, p, a| describe(&info(c, v, p, a)).unwrap().1;
        assert_eq!(kind("mov,mp4,m4a", "h264", "yuv420p", Some("aac")), Preview::Direct);
        assert_eq!(kind("mov,mp4,m4a", "h264", "yuv420p", None), Preview::Direct);
        assert_eq!(kind("matroska,webm", "vp9", "yuv420p", Some("opus")), Preview::Direct);
        assert_eq!(kind("matroska,webm", "h264", "yuv420p", Some("aac")), Preview::Remux);
        assert_eq!(kind("mpegts", "h264", "yuv420p", Some("aac")), Preview::Remux);
        assert_eq!(kind("mov,mp4,m4a", "h264", "yuv420p10le", Some("aac")), Preview::Encode);
        assert_eq!(kind("mov,mp4,m4a", "hevc", "yuv420p", Some("aac")), Preview::Encode);
        assert_eq!(kind("matroska,webm", "h264", "yuv420p", Some("ac3")), Preview::Encode);
    }

    #[test]
    fn rotated_phone_video_is_portrait() {
        let mut i = info("mov,mp4,m4a", "h264", "yuv420p", None);
        i["streams"][0]["side_data_list"] = json!([{"rotation": -90}]);
        let m = describe(&i).unwrap().0;
        assert_eq!((m.width, m.height, m.has_audio), (1080, 1920, false));
    }

    #[test]
    fn audio_only_files_are_refused() {
        let i = json!({"format":{"format_name":"mp3","duration":"3"},"streams":[{"codec_type":"audio","codec_name":"mp3"}]});
        assert!(describe(&i).unwrap_err().to_string().contains("no video"));
    }
}
