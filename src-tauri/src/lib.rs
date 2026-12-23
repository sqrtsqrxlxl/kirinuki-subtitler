//! The desktop app: what the window can ask the Rust side to do.

pub mod download;
pub mod export;
pub mod ffmpeg;
pub mod job;
pub mod llm;
pub mod local;
mod log;
pub mod model;
pub mod peaks;
pub mod server;
pub mod spectrogram;
pub mod speech;
pub mod store;
pub mod subtitles;
pub mod translate;

use export::{Export, Format, Piece};
use job::{Job, Jobs};
use llm::Llm;
use model::{merge_ranges, Doc, Line, Media, Project, Range};
use serde::Serialize;
use std::{collections::{BTreeMap, BTreeSet, HashMap}, future::Future, path::{Path, PathBuf}, sync::Arc};
use store::{CustomService, ProjectSummary, Provider, Store};
use tauri::{ipc::Response, AppHandle, Emitter, Manager, State};

type Answer<T> = Result<T, String>;

struct App {
    store: Arc<Store>,
    jobs: Jobs,
    media_url: String,
}

/// Errors reach the person as one readable sentence; the full chain goes in the log.
fn say(e: anyhow::Error) -> String {
    if e.to_string() != job::CANCELLED {
        log::write(format!("error: {e:#}"));
    }
    e.to_string()
}

#[derive(Clone, Serialize)]
struct Progress<'a> {
    id: &'a str,
    fraction: f64,
    message: &'a str,
}

/// Run something slow under the id the window chose, so it can show progress and cancel.
async fn with_job<T, F: Future<Output = anyhow::Result<T>>>(
    app: &AppHandle, state: &App, id: &str, work: impl FnOnce(Job) -> F,
) -> Answer<T> {
    let token = state.jobs.start(id);
    let (handle, name) = (app.clone(), id.to_string());
    let job = Job::new(token, move |fraction, message| {
        let _ = handle.emit("progress", Progress { id: &name, fraction, message });
    });
    let result = work(job).await;
    state.jobs.finish(id);
    result.map_err(say)
}

#[tauri::command]
fn list_projects(state: State<App>) -> Answer<Vec<ProjectSummary>> {
    state.store.list().map_err(say)
}

#[tauri::command]
fn create_project(state: State<App>, path: String, file: String) -> Answer<Project> {
    state.store.create(Path::new(&path), Path::new(&file)).map_err(say)
}

#[tauri::command]
fn open_project(state: State<App>, file: String) -> Answer<Project> {
    state.store.open(Path::new(&file)).map_err(say)
}

#[tauri::command]
fn save_project_as(state: State<App>, id: String, file: String) -> Answer<Project> {
    state.store.save_as(&id, Path::new(&file)).map_err(say)
}

#[tauri::command]
fn delete_project(state: State<App>, id: String) -> Answer<()> {
    state.store.delete(&id).map_err(say)
}

#[tauri::command]
fn load_project(state: State<App>, id: String) -> Answer<Project> {
    state.store.load(&id).map_err(say)
}

#[tauri::command]
fn project_file(state: State<App>, id: String) -> Option<PathBuf> {
    state.store.project_file(&id)
}

#[tauri::command]
fn relink_project(state: State<App>, id: String, path: String) -> Answer<Project> {
    state.store.relink(&id, Path::new(&path)).map_err(say)
}

#[tauri::command]
fn save_doc(state: State<App>, id: String, doc: Doc) -> Answer<()> {
    state.store.save_doc(&id, doc).map_err(say)
}

/// Make sure the preview, sound and waveform exist, and describe the video.
#[tauri::command]
async fn prepare_media(app: AppHandle, state: State<'_, App>, job: String, id: String, force: bool) -> Answer<Media> {
    let store = state.store.clone();
    with_job(&app, &state, &job, |job| async move {
        let project = store.load(&id)?;
        let video = Path::new(&project.video_path);
        store::check_video(video)?;
        let dir = store.dir(&id)?;
        if let (Some(mut media), false) = (store.media(&id), force) {
            if media.has_audio && media.sample_rate == 0 {
                media.sample_rate = ffmpeg::sample_rate(video).await.unwrap_or(0);
                store::write_json(&dir.join("media.json"), &media)?;
            }
            return Ok(media);
        }
        let media = ffmpeg::prepare(&job, video, &dir, force).await?;
        if media.has_audio {
            let (wav, out) = (dir.join("audio.wav"), dir.join("peaks.bin"));
            tokio::task::spawn_blocking(move || store::write_atomic(&out, &peaks::from_wav(&wav)?)).await??;
        }
        // Written last: its presence means everything above finished.
        store::write_json(&dir.join("media.json"), &media)?;
        Ok(media)
    })
    .await
}

#[tauri::command]
fn load_peaks(state: State<App>, id: String) -> Answer<Response> {
    let file = state.store.dir(&id).map_err(say)?.join("peaks.bin");
    Ok(Response::new(std::fs::read(file).unwrap_or_default()))
}

/// See `spectrogram::columns`.
#[tauri::command]
async fn load_spectrogram(state: State<'_, App>, id: String, first: u32, columns: u32, per_second: f64) -> Answer<Response> {
    let wav = state.store.dir(&id).map_err(say)?.join("audio.wav");
    tokio::task::spawn_blocking(move || spectrogram::columns(&wav, first, columns, per_second)).await.map_err(|e| e.to_string())?.map(Response::new).map_err(say)
}

#[tauri::command]
async fn load_samples(state: State<'_, App>, id: String, first: u32, count: u32) -> Answer<Response> {
    let wav = state.store.dir(&id).map_err(say)?.join("audio.wav");
    spectrogram::samples(&wav, first, count).map(Response::new).map_err(say)
}

#[derive(Serialize)]
struct Generated {
    ranges: Vec<Range>,
    lines: Vec<Line>,
    problem: Option<String>,
}

/// Speech to translated subtitle lines. The window decides what to do with them.
#[tauri::command]
async fn make_subtitles(app: AppHandle, state: State<'_, App>, job: String, id: String, ranges: Vec<Range>, about: String) -> Answer<Generated> {
    let store = state.store.clone();
    with_job(&app, &state, &job, |job| async move {
        let settings = store.settings();
        let mut start = 0.0;
        if settings.provider == Provider::Local {
            let model = settings.local.download();
            if !model.ready(store.root()) {
                start = 0.5;
                model.ensure(&job.part(0.0, start), store.root()).await?;
            }
        } else {
            // Find out about a bad key now, not after minutes of transcribing.
            job.report(0.0, "Checking the translation service");
            let llm = Llm::new(&settings)?;
            tokio::select! {
                _ = job.cancel.cancelled() => anyhow::bail!(job::CANCELLED),
                r = llm.test() => match r {
                    Err(e) if e.fatal => return Err(e.into()),
                    _ => {}
                }
            }
        }
        let job = job.part(start, 1.0);
        let ranges = merge_ranges(ranges);
        let words = speech::transcribe(&job.part(0.0, 0.6), store.root(), &id, &ranges).await?;
        if words.is_empty() {
            anyhow::bail!("No speech was found in this part of the video.");
        }
        // Opened only now: a local model must not compete with the speech model for memory.
        let llm = Llm::open(&settings, &job.part(0.6, 0.6), store.root()).await?;
        let made = translate::make_lines(&job.part(0.6, 1.0), &llm, &about, &words, &ranges).await?;
        Ok(Generated { ranges, lines: made.lines, problem: made.problem })
    })
    .await
}

#[tauri::command]
async fn translate_lines(app: AppHandle, state: State<'_, App>, job: String, lines: Vec<Line>, wanted: Vec<String>, about: String) -> Answer<HashMap<String, String>> {
    let store = state.store.clone();
    with_job(&app, &state, &job, |job| async move {
        let settings = store.settings();
        let downloading = settings.provider == Provider::Local && !settings.local.download().ready(store.root());
        let split = if downloading { 0.7 } else { 0.0 };
        let llm = Llm::open(&settings, &job.part(0.0, split), store.root()).await?;
        translate::translate_lines(&job.part(split, 1.0), &llm, &about, &lines, &wanted).await
    })
    .await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn export_project(
    app: AppHandle, state: State<'_, App>, job: String, id: String, doc: Doc, format: Format, pieces: Vec<Piece>, dir: String,
) -> Answer<Vec<PathBuf>> {
    let store = state.store.clone();
    with_job(&app, &state, &job, |job| async move {
        let project = store.load(&id)?;
        let video = Path::new(&project.video_path);
        store::check_video(video)?;
        let media = store.media(&id).ok_or_else(|| anyhow::anyhow!("The video is not ready yet."))?;
        let work_dir = store.dir(&id)?;
        let files = Export { video, media: &media, doc: &doc, format, out_dir: Path::new(&dir), work_dir: &work_dir }.run(&job, &pieces).await?;
        store.update_settings(|s| s.export_dir = dir.clone())?;
        Ok(files)
    })
    .await
}

#[tauri::command]
fn cancel_job(state: State<App>, id: String) {
    state.jobs.cancel(&id);
}

/// Settings as the window sees them. Keys themselves are never sent back to it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsView {
    provider: Provider,
    has_key: HashMap<Provider, bool>,
    custom: CustomService,
    export_dir: String,
    speech_ready: bool,
    local: local::Model,
    /// The local models that are already downloaded.
    local_ready: Vec<local::Model>,
    media_url: String,
    version: String,
}

#[tauri::command]
fn get_settings(app: AppHandle, state: State<App>) -> SettingsView {
    let s = state.store.settings();
    SettingsView {
        has_key: s.keys.iter().map(|(p, k)| (*p, !k.is_empty())).collect(),
        provider: s.provider,
        custom: s.custom,
        export_dir: s.export_dir,
        speech_ready: speech::MODEL.download.ready(state.store.root()),
        local: s.local,
        local_ready: local::Model::ALL.into_iter().filter(|m| m.download().ready(state.store.root())).collect(),
        media_url: state.media_url.clone(),
        version: app.package_info().version.to_string(),
    }
}

/// `key` is None when the person left the saved key alone.
#[tauri::command]
fn save_translation(state: State<App>, provider: Provider, key: Option<String>, custom: CustomService, local: local::Model) -> Answer<()> {
    state
        .store
        .update_settings(|s| {
            s.provider = provider;
            s.custom = custom;
            s.local = local;
            if let Some(key) = key {
                s.keys.insert(provider, key.trim().to_string());
            }
        })
        .map_err(say)
}

#[tauri::command]
async fn test_translation(state: State<'_, App>) -> Answer<()> {
    if state.store.settings().provider == Provider::Local {
        return Ok(()); // nothing to get wrong; the first real use starts it
    }
    let llm = Llm::new(&state.store.settings()).map_err(|e| e.message)?;
    llm.test().await.map_err(|e| e.message)
}

#[derive(Serialize)]
struct Font {
    name: String,
    weights: Vec<u16>,
}

#[tauri::command]
async fn list_fonts() -> Vec<Font> {
    tokio::task::spawn_blocking(|| {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let mut weights = BTreeMap::<String, BTreeSet<u16>>::new();
        for face in db.faces() {
            for (name, _) in face.families.iter().filter(|(n, _)| !n.starts_with(['.', '@'])) {
                weights.entry(name.clone()).or_default().insert(face.weight.0);
            }
        }
        let mut fonts: Vec<Font> = weights
            .into_iter()
            .map(|(name, mut weights)| {
                // Without a bold of its own, a font can still be thickened.
                if weights.iter().all(|&w| w < 600) {
                    weights.insert(700);
                }
                Font { name, weights: weights.into_iter().collect() }
            })
            .collect();
        fonts.sort_by_key(|f| f.name.to_lowercase());
        fonts
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
fn log_path() -> Option<PathBuf> {
    log::path().map(Path::to_path_buf)
}

/// Problems in the window itself, so they end up in the same log.
#[tauri::command]
fn log_problem(message: String) {
    log::write(format!("window: {}", message.chars().take(4000).collect::<String>()));
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let root = std::env::var_os("SUBTITLER_DATA").map(PathBuf::from).map_or_else(|| app.path().app_local_data_dir(), Ok)?;
            let store = Arc::new(Store::new(root.clone())?);
            log::init(root.join("log.txt"));
            log::write(format!("Subtitler {} started", app.package_info().version));
            if let Ok(dir) = app.path().resource_dir() {
                ffmpeg::set_bundled_dir(dir.join("bin"));
            }
            let files = store.clone();
            let media_url = server::start(move |id, name| {
                let dir = files.dir(id).ok()?;
                match name {
                    "thumb" => Some(dir.join("thumb.jpg")),
                    "preview" if files.media(id)?.direct => Some(files.load(id).ok()?.video_path.into()),
                    "preview" => Some(dir.join("preview.mp4")),
                    _ => None,
                }
            })?;
            app.manage(App { store, jobs: Jobs::default(), media_url });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Destroyed = event {
                window.state::<App>().jobs.cancel_all();
            }
        })
        .invoke_handler(tauri::generate_handler![
            list_projects, create_project, open_project, save_project_as, load_spectrogram, load_samples, delete_project, load_project, project_file, relink_project, save_doc,
            prepare_media, load_peaks, make_subtitles, translate_lines, export_project, cancel_job,
            get_settings, save_translation, test_translation, list_fonts, log_path, log_problem
        ])
        .run(tauri::generate_context!())
        .expect("the app window could not be opened");
}
