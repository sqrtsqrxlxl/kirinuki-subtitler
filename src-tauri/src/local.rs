//! Translating on this computer: llama.cpp's server with one of three models.
//!
//! The server runs only while a job needs it, so its memory (and the graphics
//! card's) is free the rest of the time.

use crate::{download::Download, ffmpeg::{command, tool}, job::{Job, CANCELLED}, llm::Skill, log};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{fs, net::TcpListener, path::Path, time::{Duration, Instant}};
use tokio::process::Child;

/// The models to choose from, all Apache 2.0. What the window says about them is in src/lib/services.ts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Model {
    /// Hy-MT3 7B by Tencent, the smallest. Only translates: it can't follow other instructions.
    #[default]
    HyMt3Small,
    /// Gemma 4 12B by Google. Still fits a graphics card with 8 GB.
    Gemma4,
    /// Hy-MT3 30B by Tencent. Needs 32 GB of memory; only part of it works at a time, so it runs without a large graphics card.
    HyMt3Large,
}

impl Model {
    pub const ALL: [Model; 3] = [Model::HyMt3Small, Model::Gemma4, Model::HyMt3Large];

    pub fn download(self) -> Download {
        let (file, url, sha256) = match self {
            Model::HyMt3Small => (
                "Hy-MT3-7B-Q4_K_M.gguf",
                "https://huggingface.co/tencent/Hy-MT3-7B-GGUF/resolve/main/Hy-MT3-7B-Q4_K_M.gguf",
                "e08a5098918c6615e1a84fbe714637237bfdc832e17761bdde4bb65878eb17c9",
            ),
            Model::Gemma4 => (
                "gemma-4-12B-it-qat-UD-Q4_K_XL.gguf",
                "https://huggingface.co/unsloth/gemma-4-12B-it-qat-GGUF/resolve/980b060c40a8539ac159e0501a3e0f66a6365af3/gemma-4-12B-it-qat-UD-Q4_K_XL.gguf",
                "90fd44e29e0d7cffeb0fd00dc73cfdab9ed0b0e95306ecf7821ea634c940c370",
            ),
            Model::HyMt3Large => (
                "Hy-MT3-30B-A3B-Q4_K_M.gguf",
                "https://huggingface.co/tencent/Hy-MT3-30B-A3B-GGUF/resolve/f42e8581c94e4d1b2259d6171fa199a7fae56edd/Hy-MT3-30B-A3B-Q4_K_M.gguf",
                "6e301af0e6d374ff16953dd61665c53e2993ef0b439e2d5ee28f1b6f6570bfea",
            ),
        };
        Download { what: "translation model", file, url, sha256 }
    }

    pub fn skill(self) -> Skill {
        match self {
            Model::HyMt3Small | Model::HyMt3Large => Skill::Numbers,
            Model::Gemma4 => Skill::Lines,
        }
    }

    /// How to run each model. Gemma's makers say more freely, but that suits translating less.
    pub fn options(self) -> Value {
        match self {
            Model::HyMt3Small => json!({"temperature": 0.7, "top_p": 0.6, "top_k": 20, "repeat_penalty": 1.05}),
            Model::Gemma4 => json!({"temperature": 0.7, "top_p": 0.8, "top_k": 20, "chat_template_kwargs": {"enable_thinking": false}, "response_format": {"type": "json_object"}}),
            Model::HyMt3Large => json!({"temperature": 0.7, "top_p": 1.0, "top_k": 0, "repeat_penalty": 1.0}),
        }
    }
}

/// The model is read from disk while starting, which is slow on an old hard disk.
const START_TIMEOUT: Duration = Duration::from_secs(300);

pub struct Server {
    pub url: String,
    pub key: String,
    // Killed when this is dropped.
    _child: Child,
}

impl Server {
    /// Start the server, on the graphics card if that works. Fetches the model first if needed.
    pub async fn start(job: &Job, root: &Path, model: Model) -> Result<Server> {
        model.download().ensure(job, root).await?;
        job.report(0.0, "Starting the translation model");
        match Self::launch(job, root, model, false).await {
            Err(e) if e.to_string() != CANCELLED => {
                log::write(format!("local translation did not start, trying without the graphics card: {e:#}"));
                Self::launch(job, root, model, true).await
            }
            other => other,
        }
    }

    async fn launch(job: &Job, root: &Path, model: Model, cpu_only: bool) -> Result<Server> {
        // Ask the system for a free port, then hand it over.
        let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let key = uuid::Uuid::new_v4().simple().to_string();
        let output = fs::File::create(root.join("translation-model.log"))?;
        let mut cmd = command(tool("llama/llama-server"));
        cmd.current_dir(root)
            .args(["-m", &model.download().relative_path(), "-c", "8192", "-np", "1", "--offline", "--no-ui"])
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            // Other programs on this computer can't use the server without it.
            .env("LLAMA_API_KEY", &key)
            .stdout(output.try_clone()?)
            .stderr(output);
        if model == Model::HyMt3Large {
            // Otherwise the processor's part is in memory twice, and 32 GB is not enough.
            cmd.arg("--no-repack");
        }
        if cpu_only {
            cmd.args(["--device", "none"]);
        }
        let mut child = cmd.spawn().context("The translation program could not be started. It should be installed with the app.")?;
        #[cfg(windows)]
        end_with_app(&child);
        let url = format!("http://127.0.0.1:{port}");
        let http = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(5)).build()?;
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                bail!("The translation model could not be started ({status}). This computer may not have enough free memory.");
            }
            if http.get(format!("{url}/health")).send().await.is_ok_and(|r| r.status().is_success()) {
                return Ok(Server { url: format!("{url}/v1"), key, _child: child });
            }
            if started.elapsed() > START_TIMEOUT {
                bail!("The translation model took too long to start.");
            }
            tokio::select! {
                _ = job.cancel.cancelled() => bail!(CANCELLED),
                _ = tokio::time::sleep(Duration::from_millis(300)) => {}
            }
        }
    }
}

/// The server never stops by itself, so have Windows end it if the app goes away for any reason.
#[cfg(windows)]
fn end_with_app(child: &Child) {
    use std::sync::OnceLock;
    static GROUP: OnceLock<Option<win32job::Job>> = OnceLock::new();
    let group = GROUP.get_or_init(|| {
        let mut limits = win32job::ExtendedLimitInfo::new();
        limits.limit_kill_on_job_close();
        win32job::Job::create_with_limit_info(&limits).ok()
    });
    let done = group.as_ref().zip(child.raw_handle()).is_some_and(|(g, h)| g.assign_process(h as isize).is_ok());
    if !done {
        log::write("the translation program could not be tied to the app");
    }
}
