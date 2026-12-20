use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Mutex, Semaphore, watch};

pub struct ActiveJob {
    pub job_id: u64,
    pub kind: &'static str,
    pub cancel: Arc<AtomicBool>,
    pub done_rx: watch::Receiver<bool>,
}

pub struct AppState {
    pub dataset_dir: PathBuf,
    pub web_dist_dir: PathBuf,
    pub preset_bench_path: PathBuf,
    pub bench_cache_root: PathBuf,
    pub validate_semaphore: Arc<Semaphore>,
    next_job_id: AtomicU64,
    transition_lock: Mutex<()>,
    active_job: Mutex<Option<ActiveJob>>,
    pub last_bench_job_id: AtomicU64,
}

impl AppState {
    pub fn discover() -> Arc<Self> {
        let root = discover_repo_root();
        Arc::new(Self::with_paths(
            root.join("data").join("ITHackathon").join("train"),
            root.join("web").join("dist"),
            root.join("docs").join("bench-1000.json"),
            root.join("target").join("bench-cache"),
        ))
    }

    pub fn with_paths(
        dataset_dir: PathBuf,
        web_dist_dir: PathBuf,
        preset_bench_path: PathBuf,
        bench_cache_root: PathBuf,
    ) -> Self {
        Self {
            dataset_dir,
            web_dist_dir,
            preset_bench_path,
            bench_cache_root,
            validate_semaphore: Arc::new(Semaphore::new(4)),
            next_job_id: AtomicU64::new(1),
            transition_lock: Mutex::new(()),
            active_job: Mutex::new(None),
            last_bench_job_id: AtomicU64::new(0),
        }
    }

    pub async fn start_new_job(
        &self,
        kind: &'static str,
    ) -> (u64, Arc<AtomicBool>, watch::Sender<bool>) {
        // Serialize job transitions to prevent TOCTOU races overwriting an active job
        let _transition = self.transition_lock.lock().await;
        let prev = {
            let mut guard = self.active_job.lock().await;
            guard.take()
        };
        if let Some(mut old) = prev {
            old.cancel.store(true, Ordering::SeqCst);
            let _ = tokio::time::timeout(Duration::from_secs(5), async {
                while !*old.done_rx.borrow_and_update() {
                    if old.done_rx.changed().await.is_err() {
                        break;
                    }
                }
            })
            .await;
        }

        let job_id = self.next_job_id.fetch_add(1, Ordering::SeqCst);
        let cancel = Arc::new(AtomicBool::new(false));
        let (done_tx, done_rx) = watch::channel(false);

        let mut guard = self.active_job.lock().await;
        *guard = Some(ActiveJob {
            job_id,
            kind,
            cancel: Arc::clone(&cancel),
            done_rx,
        });
        (job_id, cancel, done_tx)
    }

    pub async fn finish_job(&self, job_id: u64, done_tx: watch::Sender<bool>) {
        let _ = done_tx.send(true);
        let mut guard = self.active_job.lock().await;
        if let Some(slot) = guard.as_ref() {
            if slot.job_id == job_id {
                *guard = None;
            }
        }
    }

    pub async fn stop_active_job(&self, kind_filter: Option<&str>) -> bool {
        let guard = self.active_job.lock().await;
        if let Some(slot) = guard.as_ref() {
            if kind_filter.map_or(true, |k| slot.kind == k) {
                slot.cancel.store(true, Ordering::SeqCst);
                return true;
            }
        }
        false
    }

    pub fn count_dataset_files(&self) -> (bool, usize) {
        let Ok(entries) = fs::read_dir(&self.dataset_dir) else {
            return (false, 0);
        };
        let count = entries
            .filter_map(|e| e.ok())
            .filter(|de| {
                de.file_name()
                    .to_str()
                    .map_or(false, is_valid_dataset_filename)
            })
            .count();
        (count > 0, count)
    }

    pub fn list_dataset_files(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.dataset_dir) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter_map(|de| {
                let s = de.file_name().to_str()?.to_string();
                if is_valid_dataset_filename(&s) {
                    Some(s)
                } else {
                    None
                }
            })
            .collect();
        names.sort();
        names
    }

    pub fn resolve_dataset_file(&self, name: &str) -> Result<PathBuf, &'static str> {
        if !is_valid_dataset_filename(name) {
            return Err("invalid dataset filename; expected set_XXXXXX.json");
        }
        let canonical_dir = fs::canonicalize(&self.dataset_dir)
            .map_err(|_| "dataset directory unavailable")?;
        let candidate = canonical_dir.join(name);
        let canonical_file = fs::canonicalize(&candidate).map_err(|_| "dataset file not found")?;
        if !canonical_file.starts_with(&canonical_dir) {
            return Err("path traversal rejected");
        }
        Ok(canonical_file)
    }
}

/// Strict ASCII validator matching `set_000000.json`..`set_999999.json` (15 bytes total).
pub fn is_valid_dataset_filename(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 15
        && &b[0..4] == b"set_"
        && &b[10..15] == b".json"
        && b[4..10].iter().all(|c| c.is_ascii_digit())
}

fn discover_repo_root() -> PathBuf {
    if let Ok(cwd) = std::env::current_dir() {
        if is_repo_root(&cwd) {
            return cwd;
        }
        if let Some(parent) = cwd.parent().and_then(|p| p.parent()) {
            if is_repo_root(parent) {
                return parent.to_path_buf();
            }
        }
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    if let Some(root) = manifest_dir.parent().and_then(|p| p.parent()) {
        if is_repo_root(root) {
            return root.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn is_repo_root(path: &Path) -> bool {
    path.join("Cargo.toml").exists() && path.join("crates").join("nesting-core").exists()
}
