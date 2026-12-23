//! Projects and settings on disk. Every write goes to a temporary file first and
//! is then swapped in, so a crash can't leave half a project behind.

use crate::model::{new_id, Doc, Media, Project};
use anyhow::{bail, Context, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{collections::HashMap, fs, io::Write, path::{Path, PathBuf}, sync::Mutex, time::SystemTime};

pub const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mkv", "mov", "avi", "webm", "ts", "m2ts", "flv", "m4v", "wmv"];

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    let mut f = fs::File::create(&tmp).with_context(|| format!("Could not write {}", tmp.display()))?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, path).with_context(|| format!("Could not save {}", path.display()))
}

pub fn write_json(path: &Path, value: &impl Serialize) -> Result<()> {
    write_atomic(path, &serde_json::to_vec_pretty(value)?)
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = fs::read(path).with_context(|| format!("Could not read {}", path.display()))?;
    serde_json::from_slice(&bytes).with_context(|| format!("{} is damaged", path.display()))
}

/// The service that does the translating.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    #[default]
    DeepSeek,
    OpenAI,
    Anthropic,
    Custom,
    /// A model on this computer (local.rs).
    Local,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CustomService {
    pub base_url: String,
    pub model: String,
    /// Speaks the Anthropic format rather than the OpenAI one.
    pub anthropic: bool,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub provider: Provider,
    /// One key per service, so switching back and forth doesn't lose any.
    pub keys: HashMap<Provider, String>,
    pub custom: CustomService,
    pub export_dir: String,
}

impl Settings {
    pub fn key(&self) -> &str {
        self.keys.get(&self.provider).map_or("", |k| k.as_str())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub updated_ms: u64,
    pub clips: usize,
    pub lines: usize,
    pub duration: Option<f64>,
    pub video_missing: bool,
}

pub struct Store {
    root: PathBuf,
    write_lock: Mutex<()>,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub fn check_video(path: &Path) -> Result<()> {
    if !path.is_file() {
        bail!("The video file was not found: {}", path.display());
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if !VIDEO_EXTENSIONS.contains(&ext.as_str()) {
        bail!("This kind of file isn't supported. Use one of: {}", VIDEO_EXTENSIONS.join(", "));
    }
    Ok(())
}

impl Store {
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(root.join("projects"))?;
        Ok(Store { root, write_lock: Mutex::new(()) })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn dir(&self, id: &str) -> Result<PathBuf> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
            bail!("Invalid project id");
        }
        Ok(self.root.join("projects").join(id))
    }

    pub fn create(&self, video: &Path) -> Result<Project> {
        check_video(video)?;
        let project = Project {
            version: 1,
            id: new_id(),
            name: video.file_stem().map_or("Video".into(), |s| s.to_string_lossy().into_owned()),
            video_path: video.to_string_lossy().into_owned(),
            updated_ms: now_ms(),
            doc: Doc::default(),
        };
        let dir = self.dir(&project.id)?;
        fs::create_dir_all(&dir)?;
        write_json(&dir.join("project.json"), &project)?;
        Ok(project)
    }

    pub fn load(&self, id: &str) -> Result<Project> {
        read_json(&self.dir(id)?.join("project.json"))
    }

    fn update(&self, id: &str, change: impl FnOnce(&mut Project)) -> Result<Project> {
        let _guard = self.write_lock.lock().unwrap();
        let mut project = self.load(id)?;
        change(&mut project);
        project.updated_ms = now_ms();
        write_json(&self.dir(id)?.join("project.json"), &project)?;
        Ok(project)
    }

    pub fn save_doc(&self, id: &str, doc: Doc) -> Result<()> {
        doc.validate()?;
        self.update(id, |p| p.doc = doc).map(|_| ())
    }

    pub fn relink(&self, id: &str, video: &Path) -> Result<Project> {
        check_video(video)?;
        let _ = fs::remove_file(self.dir(id)?.join("media.json"));
        self.update(id, |p| p.video_path = video.to_string_lossy().into_owned())
    }

    /// Present only once the preview and audio have been fully prepared.
    pub fn media(&self, id: &str) -> Option<Media> {
        read_json(&self.dir(id).ok()?.join("media.json")).ok()
    }

    pub fn list(&self) -> Result<Vec<ProjectSummary>> {
        let mut out = Vec::new();
        for entry in fs::read_dir(self.root.join("projects"))?.flatten() {
            let id = entry.file_name().to_string_lossy().into_owned();
            let Ok(p) = self.load(&id) else { continue };
            out.push(ProjectSummary {
                duration: self.media(&id).map(|m| m.duration),
                video_missing: !Path::new(&p.video_path).is_file(),
                id,
                name: p.name,
                updated_ms: p.updated_ms,
                clips: p.doc.clips.len(),
                lines: p.doc.lines.len(),
            });
        }
        out.sort_by_key(|p| std::cmp::Reverse(p.updated_ms));
        Ok(out)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        let _guard = self.write_lock.lock().unwrap();
        fs::remove_dir_all(self.dir(id)?).context("Could not delete the project")
    }

    pub fn settings(&self) -> Settings {
        read_json(&self.root.join("settings.json")).unwrap_or_default()
    }

    pub fn update_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<()> {
        let _guard = self.write_lock.lock().unwrap();
        let mut s = self.settings();
        change(&mut s);
        write_json(&self.root.join("settings.json"), &s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Line;

    fn store_with_project() -> (tempfile::TempDir, Store, Project) {
        let tmp = tempfile::tempdir().unwrap();
        let video = tmp.path().join("配信 テスト.mp4");
        fs::write(&video, b"x").unwrap();
        let store = Store::new(tmp.path().join("data")).unwrap();
        let project = store.create(&video).unwrap();
        (tmp, store, project)
    }

    #[test]
    fn project_round_trips_and_lists() {
        let (_tmp, store, p) = store_with_project();
        let mut doc = Doc::default();
        doc.lines.push(Line { id: "a".into(), start: 1.0, end: 2.0, source: "はい".into(), target: "是".into() });
        store.save_doc(&p.id, doc.clone()).unwrap();
        assert_eq!(store.load(&p.id).unwrap().doc, doc);
        let list = store.list().unwrap();
        assert_eq!((list.len(), list[0].name.as_str(), list[0].lines), (1, "配信 テスト", 1));
    }

    #[test]
    fn a_bad_save_leaves_the_old_project_alone() {
        let (_tmp, store, p) = store_with_project();
        let mut doc = Doc::default();
        doc.lines.push(Line { id: "a".into(), start: 2.0, end: 1.0, source: String::new(), target: String::new() });
        assert!(store.save_doc(&p.id, doc).is_err());
        assert_eq!(store.load(&p.id).unwrap().doc, Doc::default());
    }

    #[test]
    fn project_ids_cannot_escape_the_folder() {
        let (_tmp, store, _) = store_with_project();
        assert!(store.delete("../data").is_err());
        assert!(store.load("").is_err());
    }
}
