//! Fetching the large model files the first time they are needed.

use crate::job::{Job, CANCELLED};
use anyhow::{bail, Context, Result};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path, time::Duration};

pub struct Download {
    /// "speech model": how messages name it.
    pub what: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
}

impl Download {
    pub fn ready(&self, root: &Path) -> bool {
        root.join("models").join(self.file).is_file()
    }

    /// Path relative to the data folder. Helper programs are started there and given
    /// this, because they may not cope with a Windows user name that isn't plain English.
    pub fn relative_path(&self) -> String {
        format!("models/{}", self.file)
    }

    /// Download the file if it isn't here yet. Picks up where it left off.
    pub async fn ensure(&self, job: &Job, root: &Path) -> Result<()> {
        if self.ready(root) {
            return Ok(());
        }
        let what = self.what;
        let why = || format!("The {what} could not be downloaded. Check your internet connection and try again; it will continue where it stopped.");
        let dir = root.join("models");
        fs::create_dir_all(&dir)?;
        let part = dir.join(format!("{}.part", self.file));
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .read_timeout(Duration::from_secs(60))
            .build()?;
        job.report(0.0, &format!("Downloading the {what} (first time only)"));
        let have = fs::metadata(&part).map_or(0, |m| m.len());
        let mut request = client.get(self.url);
        if have > 0 {
            request = request.header("Range", format!("bytes={have}-"));
        }
        let response = request.send().await.with_context(why)?;
        if response.status() == 416 {
            // Nothing left to fetch: either it is complete and only the check is missing, or it is wrong.
            return self.finish(job, &part, root).await;
        }
        let response = response.error_for_status().with_context(why)?;
        let resumed = response.status() == 206;
        let mut done = if resumed { have } else { 0 };
        let total = done + response.content_length().unwrap_or(0);
        let mut file = fs::OpenOptions::new().create(true).write(true).append(resumed).truncate(!resumed).open(&part)?;
        let mut body = response.bytes_stream();
        loop {
            let chunk = tokio::select! {
                _ = job.cancel.cancelled() => bail!(CANCELLED),
                c = body.next() => c,
            };
            let Some(chunk) = chunk else { break };
            let chunk = chunk.with_context(why)?;
            file.write_all(&chunk).with_context(|| format!("The {what} could not be saved. Is the disk full?"))?;
            done += chunk.len() as u64;
            if total > 0 {
                let mb = |b: u64| b / 1_000_000;
                job.report(done as f64 / total as f64, &format!("Downloading the {what} (first time only), {} of {} MB", mb(done), mb(total)));
            }
        }
        file.sync_all()?;
        drop(file);
        if done < total {
            bail!(why());
        }
        self.finish(job, &part, root).await
    }

    async fn finish(&self, job: &Job, part: &Path, root: &Path) -> Result<()> {
        job.report(1.0, &format!("Checking the {}", self.what));
        let check = part.to_path_buf();
        let hash = tokio::task::spawn_blocking(move || -> Result<String> {
            let mut hash = Sha256::new();
            std::io::copy(&mut fs::File::open(check)?, &mut hash)?;
            Ok(format!("{:x}", hash.finalize()))
        })
        .await??;
        if hash != self.sha256 {
            fs::remove_file(part)?;
            bail!("The downloaded {} was damaged. Please try again.", self.what);
        }
        fs::rename(part, root.join("models").join(self.file))?;
        Ok(())
    }
}
