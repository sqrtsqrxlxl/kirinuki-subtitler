//! Projects and settings on disk. Every write goes to a temporary file first and
//! is then swapped in, so a crash can't leave half a project behind.

use crate::{local, model::{new_id, Doc, Media, Project}};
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
    /// Used when the provider is Local.
    pub local: local::Model,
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
    /// The project file; None for projects from before 0.5, which the app keeps to itself.
    pub file: Option<PathBuf>,
    pub file_missing: bool,
}

/// The ending of project files.
pub const PROJECT_EXTENSION: &str = "subtitler";
const VERSION: u32 = 1;

/// In a project's working folder: which project file it belongs to, and enough to list the
/// project when that file is on a drive that isn't connected.
#[derive(Serialize, Deserialize)]
struct Link {
    file: PathBuf,
    name: String,
    updated_ms: u64,
}

fn name_of(path: &Path) -> String {
    path.file_stem().map_or("Project".into(), |s| s.to_string_lossy().into_owned())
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

    fn link(&self, id: &str) -> Option<Link> {
        read_json(&self.dir(id).ok()?.join("link.json")).ok()
    }

    /// None for projects from before 0.5, until they are saved as a file.
    pub fn project_file(&self, id: &str) -> Option<PathBuf> {
        self.link(id).map(|l| l.file)
    }

    /// Where a project's clips and subtitles are saved.
    fn file(&self, id: &str) -> Result<PathBuf> {
        let own = self.dir(id)?.join("project.json");
        Ok(self.link(id).map_or(own, |l| l.file))
    }

    fn write(&self, project: &Project) -> Result<()> {
        let dir = self.dir(&project.id)?;
        fs::create_dir_all(&dir)?;
        if let Some(link) = self.link(&project.id) {
            write_json(&link.file, project)?;
            return write_json(&dir.join("link.json"), &Link { name: project.name.clone(), updated_ms: project.updated_ms, ..link });
        }
        write_json(&dir.join("project.json"), project)
    }

    /// Start a project for a video, saved as `file`.
    pub fn create(&self, video: &Path, file: &Path) -> Result<Project> {
        check_video(video)?;
        let project = Project {
            version: VERSION,
            id: new_id(),
            name: name_of(file),
            video_path: video.to_string_lossy().into_owned(),
            updated_ms: now_ms(),
            doc: Doc::default(),
        };
        self.attach(&project, file)?;
        Ok(project)
    }

    /// Save `project` as `file` and remember that this is where it lives.
    fn attach(&self, project: &Project, file: &Path) -> Result<()> {
        write_json(file, project)?;
        let dir = self.dir(&project.id)?;
        fs::create_dir_all(&dir)?;
        write_json(&dir.join("link.json"), &Link { file: file.into(), name: project.name.clone(), updated_ms: project.updated_ms })
    }

    /// Open a project file from anywhere on the computer.
    pub fn open(&self, file: &Path) -> Result<Project> {
        let _guard = self.write_lock.lock().unwrap();
        let mut project: Project = read_json(file).context("This is not a Subtitler project, or it is damaged.")?;
        if project.version > VERSION {
            bail!("This project was made with a newer version of Subtitler.");
        }
        project.doc.validate()?;
        // A copied file still has the id of the original. It becomes a project of its own, so the
        // two never share a working folder.
        let taken = self.link(&project.id).is_some_and(|l| l.file != file && l.file.is_file())
            || self.dir(&project.id).is_ok_and(|d| d.join("project.json").is_file());
        if taken || self.dir(&project.id).is_err() {
            project.id = new_id();
        }
        project.name = name_of(file);
        // A project folder moved as a whole still finds the video lying next to it.
        let video = Path::new(&project.video_path);
        if !video.is_file() {
            // The path may come from another system, so cut the name off by hand.
            let name = project.video_path.rsplit(['/', '\\']).next().unwrap_or("");
            if let Some(near) = file.parent().map(|d| d.join(name)).filter(|p| p.is_file()) {
                project.video_path = near.to_string_lossy().into_owned();
            }
        }
        self.attach(&project, file)?;
        Ok(project)
    }

    /// Carry on in another file. The old one stays as it is.
    pub fn save_as(&self, id: &str, file: &Path) -> Result<Project> {
        let _guard = self.write_lock.lock().unwrap();
        let mut project = self.load(id)?;
        project.name = name_of(file);
        self.attach(&project, file)?;
        let _ = fs::remove_file(self.dir(id)?.join("project.json"));
        Ok(project)
    }

    pub fn load(&self, id: &str) -> Result<Project> {
        let project: Project = read_json(&self.file(id)?)?;
        // Another project may have been saved over the file.
        if project.id != id {
            bail!("The project file now holds a different project.");
        }
        Ok(project)
    }

    fn update(&self, id: &str, change: impl FnOnce(&mut Project)) -> Result<Project> {
        let _guard = self.write_lock.lock().unwrap();
        let mut project = self.load(id)?;
        change(&mut project);
        project.updated_ms = now_ms();
        self.write(&project)?;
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
            let link = self.link(&id);
            let p = match (self.load(&id), &link) {
                (Ok(p), _) => p,
                (Err(_), Some(l)) => {
                    out.push(ProjectSummary {
                        id, name: l.name.clone(), updated_ms: l.updated_ms, clips: 0, lines: 0, duration: None,
                        video_missing: false, file: Some(l.file.clone()), file_missing: true,
                    });
                    continue;
                }
                _ => continue,
            };
            out.push(ProjectSummary {
                file: link.map(|l| l.file),
                file_missing: false,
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

    /// Take a project off the list with everything the app made for it. A project file stays;
    /// a project without one is gone.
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
    use crate::model::{Line, Style};

    fn store_with_project() -> (tempfile::TempDir, Store, Project) {
        let tmp = tempfile::tempdir().unwrap();
        let video = tmp.path().join("配信 テスト.mp4");
        fs::write(&video, b"x").unwrap();
        let store = Store::new(tmp.path().join("data")).unwrap();
        let project = store.create(&video, &tmp.path().join("企画 1.subtitler")).unwrap();
        (tmp, store, project)
    }

    #[test]
    fn project_round_trips_and_lists() {
        let (_tmp, store, p) = store_with_project();
        let mut doc = Doc::default();
        doc.lines.push(Line { id: "a".into(), start: 1.0, end: 2.0, source: "はい".into(), target: "是".into(), speaker: None, pos: None });
        store.save_doc(&p.id, doc.clone()).unwrap();
        assert_eq!(store.load(&p.id).unwrap().doc, doc);
        let list = store.list().unwrap();
        assert_eq!((list.len(), list[0].name.as_str(), list[0].lines), (1, "企画 1", 1));
    }

    #[test]
    fn a_bad_save_leaves_the_old_project_alone() {
        let (_tmp, store, p) = store_with_project();
        let mut doc = Doc::default();
        doc.lines.push(Line { id: "a".into(), start: 2.0, end: 1.0, source: String::new(), target: String::new(), speaker: None, pos: None });
        assert!(store.save_doc(&p.id, doc).is_err());
        assert_eq!(store.load(&p.id).unwrap().doc, Doc::default());
    }

    #[test]
    fn project_files_can_be_moved_copied_and_removed_from_the_list() {
        let (tmp, store, p) = store_with_project();
        let first = tmp.path().join("企画 1.subtitler");
        // A copy is a project of its own.
        let copy = tmp.path().join("copy.subtitler");
        fs::copy(&first, &copy).unwrap();
        let other = store.open(&copy).unwrap();
        assert!(other.id != p.id && other.name == "copy" && store.list().unwrap().len() == 2);
        assert_eq!(store.open(&copy).unwrap().id, other.id);
        // Moved together with its video, it finds both again and keeps its working folder.
        let new = tmp.path().join("new place");
        fs::create_dir(&new).unwrap();
        fs::rename(&first, new.join("企画 1.subtitler")).unwrap();
        assert!(store.list().unwrap().iter().any(|s| s.id == p.id && s.file_missing));
        fs::rename(tmp.path().join("配信 テスト.mp4"), new.join("配信 テスト.mp4")).unwrap();
        let moved = store.open(&new.join("企画 1.subtitler")).unwrap();
        assert_eq!((moved.id.as_str(), Path::new(&moved.video_path)), (p.id.as_str(), new.join("配信 テスト.mp4").as_path()));
        // Leaving the list keeps the file.
        store.delete(&p.id).unwrap();
        assert!(new.join("企画 1.subtitler").is_file() && store.load(&p.id).is_err());
        fs::write(&copy, "{}").unwrap();
        assert!(store.open(&copy).unwrap_err().to_string().contains("not a Subtitler project"));
    }

    #[test]
    fn projects_from_before_project_files_open_and_can_become_files() {
        let (tmp, store, p) = store_with_project();
        let dir = store.dir(&p.id).unwrap();
        fs::remove_file(dir.join("link.json")).unwrap();
        // Exactly what 0.4 wrote, without speakers.
        let old = serde_json::json!({"version": 1, "id": p.id, "name": "old", "videoPath": p.video_path, "updatedMs": 5, "doc": {
            "clips": [], "style": Style::default(), "lines": [{"id": "a", "start": 1.0, "end": 2.0, "source": "はい", "target": "是"}]}});
        fs::write(dir.join("project.json"), old.to_string()).unwrap();
        assert!(store.list().unwrap()[0].file.is_none());
        let doc = store.load(&p.id).unwrap().doc;
        store.save_doc(&p.id, doc.clone()).unwrap();
        let file = tmp.path().join("now a file.subtitler");
        store.save_as(&p.id, &file).unwrap();
        assert_eq!(store.load(&p.id).unwrap().doc, doc);
        assert!(!dir.join("project.json").exists() && store.open(&file).unwrap().id == p.id);
    }

    #[test]
    fn project_ids_cannot_escape_the_folder() {
        let (_tmp, store, _) = store_with_project();
        assert!(store.delete("../data").is_err());
        assert!(store.load("").is_err());
    }
}
