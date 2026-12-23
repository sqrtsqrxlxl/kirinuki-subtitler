//! Translating with the real local model. Needs llama-server (SUBTITLER_BIN) and
//! downloads 5.1 GB unless SUBTITLER_DATA points at a folder that has the model.
//!
//!     cargo test --test local -- --ignored --nocapture

use std::path::PathBuf;
use subtitler_lib::{ffmpeg, job::Job, llm::Llm, model::{Line, Range, Word}, store::{Provider, Settings}, translate};
use tokio_util::sync::CancellationToken;

fn is_chinese(text: &str) -> bool {
    !text.is_empty() && !text.contains('\n') && !text.chars().any(|c| ('\u{3041}'..='\u{30fa}').contains(&c))
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "slow, downloads the translation model"]
async fn translates_on_this_computer() {
    if let Some(bin) = std::env::var_os("SUBTITLER_BIN") {
        ffmpeg::set_bundled_dir(PathBuf::from(bin));
    }
    let tmp = tempfile::tempdir().unwrap();
    let root = std::env::var_os("SUBTITLER_DATA").map_or(tmp.path().to_path_buf(), PathBuf::from);
    let job = Job::new(CancellationToken::new(), |_, _| {});
    let settings = Settings { provider: Provider::Local, ..Settings::default() };
    let llm = Llm::open(&settings, &job, &root).await.unwrap();

    let said = ["え、", "待って", "待って、", "今の", "見た？", "やばい、", "完全に", "やらかした", "んだけど。"];
    let words: Vec<Word> = said.iter().enumerate().map(|(i, t)| Word { start: i as f64 * 0.4, end: i as f64 * 0.4 + 0.4, text: t.to_string() }).collect();
    let made = translate::make_lines(&job, &llm, &words, &[Range { start: 0.0, end: 5.0 }]).await.unwrap();
    println!("{:?}", made.lines);
    assert!(made.problem.is_none() && made.lines.len() == 2 && made.lines.iter().all(|l| is_chinese(&l.target)));

    let line = |id: &str, source: &str| Line { id: id.into(), start: 0.0, end: 1.0, source: source.into(), target: String::new(), speaker: None, pos: None };
    let got = translate::translate_lines(&job, &llm, &[line("a", "もう無理、心臓もたないって"), line("b", "また明日ね")], &["b".into()]).await.unwrap();
    println!("{got:?}");
    assert!(got.len() == 1 && is_chinese(&got["b"]));
}
