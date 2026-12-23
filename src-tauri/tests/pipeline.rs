//! The slow parts for real: ffmpeg, the speech model and the export, on this machine.
//! Needs ffmpeg and crispasr (SUBTITLER_BIN or PATH), and downloads the speech model.
//!
//!     cargo test --test pipeline -- --ignored --nocapture

use std::{fs, path::{Path, PathBuf}, process::Command};
use subtitler_lib::{
    export::{Export, Format, Piece},
    ffmpeg, job::Job, model::{Doc, Range}, peaks, speech, store::Store, translate,
};
use tokio_util::sync::CancellationToken;

fn make(tool: &Path, args: &[&str], out: &Path) {
    let ok = Command::new(tool).args(["-v", "error", "-y"]).args(args).arg(out).status().unwrap().success();
    assert!(ok, "could not make {}", out.display());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "slow, downloads the speech model"]
async fn video_to_subtitles_to_video() {
    if let Some(bin) = std::env::var_os("SUBTITLER_BIN") {
        ffmpeg::set_bundled_dir(PathBuf::from(bin));
    }
    let tmp = tempfile::tempdir().unwrap();
    let data = std::env::var_os("SUBTITLER_DATA").map_or(tmp.path().join("data"), PathBuf::from);
    let store = Store::new(data.clone()).unwrap();
    let job = Job::new(CancellationToken::new(), |f, m| if f == 0.0 || f == 1.0 { println!("{f:.0} {m}") });
    let ff = ffmpeg::tool("ffmpeg");
    let speech_file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/speech-ja.ogg");
    let picture = "testsrc2=s=641x361:r=30:d=7";

    // Awkward on purpose: Japanese name with spaces and an apostrophe, odd size, Matroska.
    let mkv = tmp.path().join("配信 テスト's.mkv");
    make(&ff, &["-f", "lavfi", "-i", picture, "-i", &speech_file.to_string_lossy(), "-c:v", "libx264", "-pix_fmt", "yuv444p", "-c:a", "aac"], &mkv);
    let project = store.create(&mkv, &tmp.path().join("p.subtitler")).unwrap();
    let dir = store.dir(&project.id).unwrap();
    let media = ffmpeg::prepare(&job, &mkv, &dir, false).await.unwrap();
    assert!(media.has_audio && !media.direct && dir.join("preview.mp4").is_file() && dir.join("thumb.jpg").is_file(), "{media:?}");
    let loud = peaks::from_wav(&dir.join("audio.wav")).unwrap();
    assert!((loud.len() as f64 / peaks::PER_SECOND as f64 - media.duration).abs() < 0.5);
    fs::write(dir.join("peaks.bin"), &loud).unwrap();

    let whole = Range { start: 0.0, end: media.duration };
    let words = speech::transcribe(&job, store.root(), &project.id, &[whole]).await.unwrap();
    let text: String = words.iter().map(|w| w.text.as_str()).collect();
    println!("heard: {text}");
    assert!(text.contains("エアロスミス") && text.contains("コンサート"), "{text}");
    assert!(words.windows(2).all(|w| w[1].start >= w[0].start) && words.last().unwrap().end <= media.duration + 0.2);

    let mut doc = Doc { lines: translate::lines_without_translation(&words, &[whole]), ..Doc::default() };
    doc.lines.iter_mut().for_each(|l| l.target = "史密斯飞船取消了演唱会".into());
    let out = tmp.path().join("出力 フォルダ");
    let piece = Piece { name: "切り抜き: 1".into(), range: Some(Range { start: 0.5, end: 4.5 }) };
    for format in [Format::Mp4, Format::Srt, Format::Ass] {
        let export = Export { video: &mkv, media: &media, doc: &doc, format, out_dir: &out, work_dir: &dir };
        let files = export.run(&job, std::slice::from_ref(&piece)).await.unwrap();
        assert!(fs::metadata(&files[0]).unwrap().len() > 60, "{files:?}");
        if format == Format::Mp4 {
            let again = store.create(&files[0], &tmp.path().join("q.subtitler")).unwrap();
            let made = ffmpeg::prepare(&job, &files[0], &store.dir(&again.id).unwrap(), false).await.unwrap();
            assert!((made.duration - 4.0).abs() < 0.15 && made.direct && made.has_audio, "{made:?}");
        }
    }

    // A video without sound still opens and exports.
    let silent = tmp.path().join("silent.mp4");
    make(&ff, &["-f", "lavfi", "-i", "testsrc2=s=360x640:d=2", "-c:v", "libx264", "-pix_fmt", "yuv420p"], &silent);
    let p = store.create(&silent, &tmp.path().join("silent.subtitler")).unwrap();
    let dir = store.dir(&p.id).unwrap();
    let media = ffmpeg::prepare(&job, &silent, &dir, false).await.unwrap();
    assert!(!media.has_audio && media.direct);
    let export = Export { video: &silent, media: &media, doc: &doc, format: Format::Mp4, out_dir: &out, work_dir: &dir };
    export.run(&job, &[Piece { name: "silent".into(), range: None }]).await.unwrap();

    // Cancelling stops at once and leaves no half-written file.
    let stop = CancellationToken::new();
    stop.cancel();
    let export = Export { video: &mkv, media: &media, doc: &doc, format: Format::Mp4, out_dir: &out, work_dir: &dir };
    let e = export.run(&Job::new(stop, |_, _| {}), &[Piece { name: "stopped".into(), range: None }]).await.unwrap_err();
    assert_eq!(e.to_string(), "cancelled");
    assert!(fs::read_dir(&out).unwrap().flatten().all(|f| !f.file_name().to_string_lossy().contains("part")));
}
