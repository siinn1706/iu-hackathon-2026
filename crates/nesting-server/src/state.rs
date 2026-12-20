use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, MutexGuard as StdMutexGuard};
use std::time::Duration;

use tokio::sync::{Mutex, Semaphore, watch};

/// Total on-disk budget for cached benchmark outputs across all retained job directories.
pub const BENCH_CACHE_QUOTA_BYTES: u64 = 256 * 1024 * 1024;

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
    /// Single permit held by the blocking thread of a solve or benchmark sweep until it exits.
    /// The solver parallelizes on rayon's global pool, so two overlapping runs would queue each
    /// other's tasks and overrun their time budgets; a run that cannot get the permit is refused.
    pub solver_permit: Arc<Semaphore>,
    next_job_id: AtomicU64,
    transition_lock: Mutex<()>,
    active_job: Mutex<Option<ActiveJob>>,
    /// Most recently started benchmark sweep (default target of cached-result lookups).
    pub last_bench_job_id: AtomicU64,
    /// Most recent sweep whose worker returned a summary; its cache survives pruning.
    pub last_completed_bench_job_id: AtomicU64,
    /// Sweeps whose worker thread is still running (and may still be writing its cache).
    running_bench_jobs: StdMutex<HashSet<u64>>,
}

/// Marks a benchmark sweep as running until dropped, protecting its cache directory from
/// pruning even after a newer job took over the active-job slot.
pub struct RunningBenchGuard<'a> {
    state: &'a AppState,
    job_id: u64,
}

impl Drop for RunningBenchGuard<'_> {
    fn drop(&mut self) {
        self.state.running_bench_jobs().remove(&self.job_id);
    }
}

/// Per-job writer for cached benchmark outputs that enforces the shared byte quota.
pub struct BenchCacheWriter {
    dir: PathBuf,
    used_bytes: u64,
    quota_bytes: u64,
}

impl BenchCacheWriter {
    /// Atomically store `bytes` as `name` (temp file + rename). Returns `Ok(false)`
    /// without writing when the quota would be exceeded.
    pub fn store(&mut self, name: &str, bytes: &[u8]) -> io::Result<bool> {
        let len = bytes.len() as u64;
        if self.used_bytes.saturating_add(len) > self.quota_bytes {
            return Ok(false);
        }
        let final_path = self.dir.join(name);
        let tmp_path = self.dir.join(format!("{name}.tmp"));
        let written = fs::write(&tmp_path, bytes).and_then(|()| fs::rename(&tmp_path, &final_path));
        if let Err(e) = written {
            let _ = fs::remove_file(&tmp_path);
            return Err(e);
        }
        self.used_bytes += len;
        Ok(true)
    }
}

impl AppState {
    pub fn discover() -> Arc<Self> {
        let root = discover_repo_root();
        Arc::new(Self::with_paths(
            root.join("data").join("ITHackathon").join("train"),
            root.join("web").join("dist"),
            root.join("docs").join("bench-1000.json"),
            default_bench_cache_root(&root),
        ))
    }

    pub fn with_paths(
        dataset_dir: PathBuf,
        web_dist_dir: PathBuf,
        preset_bench_path: PathBuf,
        bench_cache_root: PathBuf,
    ) -> Self {
        // Continue above any job directory a previous server process left in the cache,
        // so a stale `?job_id=` from a long-lived browser tab never names a new sweep.
        let first_job_id = first_free_job_id(&bench_cache_root);
        Self {
            dataset_dir,
            web_dist_dir,
            preset_bench_path,
            bench_cache_root,
            validate_semaphore: Arc::new(Semaphore::new(4)),
            solver_permit: Arc::new(Semaphore::new(1)),
            next_job_id: AtomicU64::new(first_job_id),
            transition_lock: Mutex::new(()),
            active_job: Mutex::new(None),
            last_bench_job_id: AtomicU64::new(0),
            last_completed_bench_job_id: AtomicU64::new(0),
            running_bench_jobs: StdMutex::new(HashSet::new()),
        }
    }

    fn running_bench_jobs(&self) -> StdMutexGuard<'_, HashSet<u64>> {
        // The set holds plain ids, so a panic elsewhere cannot leave it logically corrupt.
        self.running_bench_jobs.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Registers `job_id` as a running sweep for the lifetime of the returned guard.
    pub fn register_running_bench(&self, job_id: u64) -> RunningBenchGuard<'_> {
        self.running_bench_jobs().insert(job_id);
        RunningBenchGuard { state: self, job_id }
    }

    /// Job id currently occupying the single active-job slot, if any.
    #[cfg(test)]
    pub async fn active_job_id(&self) -> Option<u64> {
        self.active_job.lock().await.as_ref().map(|j| j.job_id)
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
            if kind_filter.is_none_or(|k| slot.kind == k) {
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
            .filter(is_dataset_file_entry)
            .count();
        (count > 0, count)
    }

    pub fn list_dataset_files(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(&self.dataset_dir) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter(is_dataset_file_entry)
            .filter_map(|de| de.file_name().to_str().map(str::to_string))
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
        if !canonical_file.is_file() {
            return Err("dataset file not found");
        }
        Ok(canonical_file)
    }

    /// Prune stale job caches (best-effort), reset `job_id`'s directory and return a
    /// quota-aware writer for it. A directory that cannot be pruned never fails the setup.
    /// Blocking filesystem work: call from a blocking thread.
    pub fn prepare_bench_cache(&self, job_id: u64) -> io::Result<BenchCacheWriter> {
        fs::create_dir_all(&self.bench_cache_root)?;
        for (path, e) in self.prune_old_bench_caches(job_id) {
            eprintln!("could not prune bench cache '{}': {e}", path.display());
        }
        let dir = self.bench_cache_root.join(job_id.to_string());
        if dir.exists() {
            // Left over from an earlier server process that reused this id.
            fs::remove_dir_all(&dir)?;
        }
        fs::create_dir_all(&dir)?;
        let used_bytes = self.bench_cache_bytes()?;
        Ok(BenchCacheWriter {
            dir,
            used_bytes,
            quota_bytes: BENCH_CACHE_QUOTA_BYTES,
        })
    }

    /// Remove numeric job directories other than `current_job_id`, the last completed
    /// sweep and sweeps whose worker is still running. Non-numeric entries and symlinks are
    /// never touched. Best-effort: every removable directory is attempted, and the
    /// directories that could not be removed are returned with their errors.
    pub fn prune_old_bench_caches(&self, current_job_id: u64) -> Vec<(PathBuf, io::Error)> {
        let keep_completed = self.last_completed_bench_job_id.load(Ordering::SeqCst);
        let running = self.running_bench_jobs().clone();
        let entries = match fs::read_dir(&self.bench_cache_root) {
            Ok(e) => e,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Vec::new(),
            Err(e) => return vec![(self.bench_cache_root.clone(), e)],
        };
        let mut failures = Vec::new();
        for de in entries.filter_map(|e| e.ok()) {
            if !de.file_type().is_ok_and(|ft| ft.is_dir()) {
                continue;
            }
            let Some(id) = de.file_name().to_str().and_then(parse_job_dir_name) else {
                continue;
            };
            if id == current_job_id || id == keep_completed || running.contains(&id) {
                continue;
            }
            let path = de.path();
            if let Err(e) = fs::remove_dir_all(&path) {
                failures.push((path, e));
            }
        }
        failures
    }

    /// Bytes held by regular files inside numeric job directories of the cache root.
    fn bench_cache_bytes(&self) -> io::Result<u64> {
        let mut total = 0u64;
        for de in fs::read_dir(&self.bench_cache_root)?.filter_map(|e| e.ok()) {
            let is_job_dir = de.file_type().is_ok_and(|ft| ft.is_dir())
                && de.file_name().to_str().and_then(parse_job_dir_name).is_some();
            if !is_job_dir {
                continue;
            }
            // A directory vanishing or locked mid-scan is skipped rather than failing setup.
            let Ok(files) = fs::read_dir(de.path()) else {
                continue;
            };
            for f in files.filter_map(|e| e.ok()) {
                if let Ok(meta) = f.metadata() {
                    if meta.is_file() {
                        total = total.saturating_add(meta.len());
                    }
                }
            }
        }
        Ok(total)
    }

    /// Resolve a cached benchmark output for `job_id`, rejecting anything that
    /// escapes the canonical cache root. Blocking: call from a blocking thread.
    pub fn resolve_bench_cache_file(&self, job_id: u64, name: &str) -> Result<PathBuf, &'static str> {
        if job_id == 0 {
            return Err("job_id must be >= 1");
        }
        if !is_valid_dataset_filename(name) {
            return Err("invalid dataset filename");
        }
        let canonical_root =
            fs::canonicalize(&self.bench_cache_root).map_err(|_| "cached result not found")?;
        let candidate = canonical_root.join(job_id.to_string()).join(name);
        let canonical_file = fs::canonicalize(&candidate).map_err(|_| "cached result not found")?;
        if !canonical_file.starts_with(&canonical_root) || !canonical_file.is_file() {
            return Err("cached result not found");
        }
        Ok(canonical_file)
    }
}

fn is_dataset_file_entry(de: &fs::DirEntry) -> bool {
    de.file_type().is_ok_and(|ft| ft.is_file())
        && de.file_name().to_str().is_some_and(is_valid_dataset_filename)
}

/// One above the largest canonical job directory id under `cache_root` (1 when none).
fn first_free_job_id(cache_root: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(cache_root) else {
        return 1;
    };
    entries
        .filter_map(|e| e.ok())
        .filter(|de| de.file_type().is_ok_and(|ft| ft.is_dir()))
        .filter_map(|de| de.file_name().to_str().and_then(parse_job_dir_name))
        .max()
        .map_or(1, |max| max.saturating_add(1))
}

/// Canonical decimal job id (`1`, `42`; never `0`, `007` or `+3`).
fn parse_job_dir_name(name: &str) -> Option<u64> {
    let id: u64 = name.parse().ok()?;
    (id != 0 && id.to_string() == name).then_some(id)
}

/// `$CARGO_TARGET_DIR/bench-cache` when set, else `<repo>/target/bench-cache` when the
/// repository target directory exists, else a directory under the OS temp dir.
fn default_bench_cache_root(repo_root: &Path) -> PathBuf {
    if let Some(dir) = std::env::var_os("CARGO_TARGET_DIR").filter(|v| !v.is_empty()) {
        let dir = PathBuf::from(dir);
        let dir = if dir.is_relative() { repo_root.join(dir) } else { dir };
        return dir.join("bench-cache");
    }
    let repo_target = repo_root.join("target");
    if repo_target.is_dir() {
        return repo_target.join("bench-cache");
    }
    std::env::temp_dir().join("nesting-studio-bench-cache")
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

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_state(tag: &str) -> (PathBuf, AppState) {
        let base = std::env::temp_dir().join(format!("nesting_state_{tag}_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("train")).unwrap();
        let state = AppState::with_paths(
            base.join("train"),
            base.join("dist"),
            base.join("bench.json"),
            base.join("cache"),
        );
        (base, state)
    }

    #[test]
    fn dataset_listing_and_resolution_ignore_directories() {
        let (base, state) = scratch_state("listing");
        fs::write(base.join("train").join("set_000001.json"), "{}").unwrap();
        fs::create_dir_all(base.join("train").join("set_000002.json")).unwrap();
        fs::write(base.join("train").join("readme.json"), "{}").unwrap();

        assert_eq!(state.list_dataset_files(), vec!["set_000001.json".to_string()]);
        assert_eq!(state.count_dataset_files(), (true, 1));
        assert!(state.resolve_dataset_file("set_000001.json").is_ok());
        assert_eq!(
            state.resolve_dataset_file("set_000002.json"),
            Err("dataset file not found")
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn prune_keeps_current_and_last_completed_jobs_only() {
        let (base, state) = scratch_state("prune");
        let root = base.join("cache");
        for id in ["1", "2", "3", "notes", "007"] {
            fs::create_dir_all(root.join(id)).unwrap();
        }
        state.last_completed_bench_job_id.store(2, Ordering::SeqCst);
        assert!(state.prune_old_bench_caches(3).is_empty());

        assert!(!root.join("1").exists());
        assert!(root.join("2").exists());
        assert!(root.join("3").exists());
        assert!(root.join("notes").exists(), "foreign entries are never deleted");
        assert!(root.join("007").exists(), "non-canonical ids are never deleted");
        let _ = fs::remove_dir_all(&base);
    }

    /// Makes `remove_dir_all(dir)` fail while alive, like a cache file an overrunning
    /// worker still holds open: an exclusively opened file on Windows, a read-only
    /// directory elsewhere.
    struct DirRemovalBlocker {
        #[cfg(windows)]
        _file: fs::File,
        #[cfg(not(windows))]
        dir: PathBuf,
    }

    impl DirRemovalBlocker {
        fn new(dir: &Path) -> Self {
            let file_path = dir.join("set_000000.json.tmp");
            fs::write(&file_path, b"{}").unwrap();
            #[cfg(windows)]
            {
                use std::os::windows::fs::OpenOptionsExt;
                let file = fs::OpenOptions::new()
                    .read(true)
                    .share_mode(0)
                    .open(&file_path)
                    .unwrap();
                Self { _file: file }
            }
            #[cfg(not(windows))]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(dir, fs::Permissions::from_mode(0o555)).unwrap();
                Self { dir: dir.to_path_buf() }
            }
        }
    }

    #[cfg(not(windows))]
    impl Drop for DirRemovalBlocker {
        fn drop(&mut self) {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&self.dir, fs::Permissions::from_mode(0o755));
        }
    }

    #[test]
    fn prune_skips_sweeps_whose_worker_is_still_running() {
        let (base, state) = scratch_state("prune_running");
        let root = base.join("cache");
        for id in ["4", "5", "6"] {
            fs::create_dir_all(root.join(id)).unwrap();
        }
        let guard = state.register_running_bench(4);
        assert!(state.prune_old_bench_caches(6).is_empty());
        assert!(root.join("4").exists(), "a running sweep keeps its cache");
        assert!(!root.join("5").exists());

        drop(guard);
        assert!(state.prune_old_bench_caches(6).is_empty());
        assert!(!root.join("4").exists(), "a finished, superseded sweep is pruned");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn cache_setup_survives_an_unprunable_entry() {
        let (base, state) = scratch_state("prune_failure");
        let root = base.join("cache");
        fs::create_dir_all(root.join("1")).unwrap();
        fs::create_dir_all(root.join("3")).unwrap();
        let blocker = DirRemovalBlocker::new(&root.join("1"));

        let writer = state.prepare_bench_cache(7);
        assert!(writer.is_ok(), "pruning failures never disable the cache");
        assert!(root.join("1").exists(), "the busy directory could not be pruned");
        assert!(!root.join("3").exists(), "later stale entries are still pruned");
        assert!(root.join("7").is_dir());
        drop(blocker);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn job_ids_continue_above_cache_dirs_left_by_an_earlier_process() {
        let (base, _) = scratch_state("job_seed");
        let root = base.join("cache");
        for id in ["3", "12", "notes", "099"] {
            fs::create_dir_all(root.join(id)).unwrap();
        }
        let state = AppState::with_paths(
            base.join("train"),
            base.join("dist"),
            base.join("bench.json"),
            root.clone(),
        );
        assert_eq!(state.next_job_id.load(Ordering::SeqCst), 13);
        assert_eq!(first_free_job_id(&base.join("missing")), 1);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn cache_writer_is_atomic_and_enforces_quota() {
        let (base, state) = scratch_state("quota");
        let mut writer = state.prepare_bench_cache(5).unwrap();
        assert!(writer.store("set_000000.json", b"{\"placements\":[]}").unwrap());
        let dir = base.join("cache").join("5");
        assert!(dir.join("set_000000.json").is_file());
        assert!(!dir.join("set_000000.json.tmp").exists());

        writer.used_bytes = BENCH_CACHE_QUOTA_BYTES - 4;
        assert!(!writer.store("set_000001.json", b"12345").unwrap());
        assert!(!dir.join("set_000001.json").exists());

        // Bytes of the retained completed job count against the next job's quota
        state.last_completed_bench_job_id.store(5, Ordering::SeqCst);
        let next = state.prepare_bench_cache(6).unwrap();
        assert_eq!(next.used_bytes, "{\"placements\":[]}".len() as u64);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn cache_lookup_rejects_zero_id_bad_names_and_missing_files() {
        let (base, state) = scratch_state("lookup");
        let mut writer = state.prepare_bench_cache(9).unwrap();
        writer.store("set_000003.json", b"{}").unwrap();

        assert!(state.resolve_bench_cache_file(9, "set_000003.json").is_ok());
        assert!(state.resolve_bench_cache_file(0, "set_000003.json").is_err());
        assert!(state.resolve_bench_cache_file(9, "../9/set_000003.json").is_err());
        assert!(state.resolve_bench_cache_file(8, "set_000003.json").is_err());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn job_dir_names_must_be_canonical_positive_integers() {
        assert_eq!(parse_job_dir_name("12"), Some(12));
        assert_eq!(parse_job_dir_name("0"), None);
        assert_eq!(parse_job_dir_name("012"), None);
        assert_eq!(parse_job_dir_name("+3"), None);
        assert_eq!(parse_job_dir_name("x"), None);
    }
}
