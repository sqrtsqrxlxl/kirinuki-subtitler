//! Translating on this computer: llama.cpp's server with a translation model.
//!
//! The server runs only while a job needs it, so its memory (and the graphics
//! card's) is free the rest of the time.

use crate::{download::Download, ffmpeg::{command, tool}, job::{Job, CANCELLED}, log};
use anyhow::{bail, Context, Result};
use std::{fs, net::TcpListener, path::Path, time::{Duration, Instant}};
use tokio::process::Child;

/// Hy-MT3 7B by Tencent, Apache 2.0. Only translates: it can't follow other instructions.
pub const MODEL: Download = Download {
    what: "translation model",
    file: "Hy-MT3-7B-Q4_K_M.gguf",
    url: "https://huggingface.co/tencent/Hy-MT3-7B-GGUF/resolve/main/Hy-MT3-7B-Q4_K_M.gguf",
    sha256: "e08a5098918c6615e1a84fbe714637237bfdc832e17761bdde4bb65878eb17c9",
};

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
    pub async fn start(job: &Job, root: &Path) -> Result<Server> {
        MODEL.ensure(job, root).await?;
        job.report(0.0, "Starting the translation model");
        match Self::launch(job, root, false).await {
            Err(e) if e.to_string() != CANCELLED => {
                log::write(format!("local translation did not start, trying without the graphics card: {e:#}"));
                Self::launch(job, root, true).await
            }
            other => other,
        }
    }

    async fn launch(job: &Job, root: &Path, cpu_only: bool) -> Result<Server> {
        // Ask the system for a free port, then hand it over.
        let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let key = uuid::Uuid::new_v4().simple().to_string();
        let output = fs::File::create(root.join("translation-model.log"))?;
        let mut cmd = command(tool("llama/llama-server"));
        cmd.current_dir(root)
            .args(["-m", &MODEL.relative_path(), "-c", "8192", "-np", "1", "--offline", "--no-ui"])
            .args(["--host", "127.0.0.1", "--port", &port.to_string()])
            // Other programs on this computer can't use the server without it.
            .env("LLAMA_API_KEY", &key)
            .stdout(output.try_clone()?)
            .stderr(output);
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
