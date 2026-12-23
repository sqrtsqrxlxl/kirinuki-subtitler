//! Progress and cancellation for long-running work.

use std::{collections::HashMap, sync::{Arc, Mutex}};
use tokio_util::sync::CancellationToken;

type Report = Arc<dyn Fn(f64, &str) + Send + Sync>;

/// Error text the UI recognises as "the person pressed Cancel".
pub const CANCELLED: &str = "cancelled";

#[derive(Clone)]
pub struct Job {
    pub cancel: CancellationToken,
    report: Report,
}

impl Job {
    pub fn new(cancel: CancellationToken, report: impl Fn(f64, &str) + Send + Sync + 'static) -> Self {
        Job { cancel, report: Arc::new(report) }
    }

    pub fn report(&self, fraction: f64, message: &str) {
        (self.report)(fraction.clamp(0.0, 1.0), message)
    }

    /// A job whose 0..1 progress covers only `from..to` of this one.
    pub fn part(&self, from: f64, to: f64) -> Job {
        let parent = self.report.clone();
        Job {
            cancel: self.cancel.clone(),
            report: Arc::new(move |f, m| parent(from + (to - from) * f, m)),
        }
    }

    pub fn check(&self) -> anyhow::Result<()> {
        if self.cancel.is_cancelled() {
            anyhow::bail!(CANCELLED);
        }
        Ok(())
    }
}

/// Running jobs by the id the UI gave them.
#[derive(Default)]
pub struct Jobs(Mutex<HashMap<String, CancellationToken>>);

impl Jobs {
    pub fn start(&self, id: &str) -> CancellationToken {
        let token = CancellationToken::new();
        self.0.lock().unwrap().insert(id.to_string(), token.clone());
        token
    }
    pub fn finish(&self, id: &str) {
        self.0.lock().unwrap().remove(id);
    }
    pub fn cancel(&self, id: &str) {
        if let Some(token) = self.0.lock().unwrap().get(id) {
            token.cancel();
        }
    }
    pub fn cancel_all(&self) {
        self.0.lock().unwrap().values().for_each(|t| t.cancel());
    }
}
