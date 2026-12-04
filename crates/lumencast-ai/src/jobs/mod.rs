//! Queue-style generation jobs (images in v0.1).

pub mod download;
pub mod fal;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub use fal::Fal;

use crate::provider::{JobProvider, JobRequest, JobStatus};
use crate::AiError;

/// Options for [`run_job`].
#[derive(Debug, Clone)]
pub struct RunOptions {
    pub poll_interval: Duration,
    /// Give up (with [`AiError::Timeout`]) after this long.
    pub timeout: Duration,
    /// Set to `true` from another task to stop waiting ([`AiError::Cancelled`]).
    pub cancel: Option<Arc<AtomicBool>>,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self { poll_interval: Duration::from_millis(1500), timeout: Duration::from_secs(600), cancel: None }
    }
}

/// Submit, poll until finished, then download outputs into `dest_dir`.
/// `on_status` sees every polled status (for progress UI).
pub async fn run_job(
    provider: &dyn JobProvider,
    req: JobRequest,
    dest_dir: &Path,
    opts: &RunOptions,
    on_status: &mut (dyn FnMut(&JobStatus) + Send),
) -> Result<Vec<PathBuf>, AiError> {
    let cancelled = || opts.cancel.as_ref().is_some_and(|c| c.load(Ordering::Relaxed));
    let deadline = tokio::time::Instant::now() + opts.timeout;
    let handle = provider.submit(req).await?;
    loop {
        if cancelled() {
            return Err(AiError::Cancelled);
        }
        let status = provider.poll(&handle).await?;
        on_status(&status);
        match status {
            JobStatus::Done => break,
            JobStatus::Failed(msg) => return Err(AiError::Provider(msg)),
            _ if tokio::time::Instant::now() >= deadline => return Err(AiError::Timeout),
            _ => tokio::time::sleep(opts.poll_interval).await,
        }
    }
    provider.fetch(&handle, dest_dir).await
}
