---
phase: 3
title: "CLI Wall-Clock Budget & Loopback SSE Server Resilience"
status: completed
priority: P1
effort: "2.5h"
dependencies: [1, 2]
---

# Phase 3: CLI Wall-Clock Budget & Loopback SSE Server Resilience

## Goal

Bring CLI file I/O under the hard wall-clock budget with compact streaming JSON output, harden `nesting-server` loopback `Host` and production CORS security, eliminate `validate_semaphore` timeout permit leaks and Tokio-blocking calls, and guarantee deadlock-free SSE teardown and accurate `api_bench` accounting and cache safety.

## Context & Audit Coverage

<!-- Updated: Red Team Review - Move semaphore permit into spawn_blocking + cancel token, gate :5173 CORS to dev mode, reject @/conflicting Host/wrong port, typed ?job_id: Option<u64> + canonicalize + 256 MB cache cap, compact streaming CLI solve JSON, job_id in bench progress frames, and 15s post-finish_job SSE flush -->
- Addresses verified `--ultra` review findings `U-A4` (CLI wall-clock), `U-A11`, `U-A12`, and `U-A19`.
- Preserves root Cargo workspace isolation (`Cargo.toml` excludes `crates/nesting-server` so `nesting-cli` and root `Cargo.lock` keep zero network crates).

## Files to Create / Modify

- Modify: `crates/nesting-cli/src/main.rs` — Track `wall_start` before `read_input`, reserve I/O slack from `SolverConfig::timeout_ms`, stream compact JSON via `serde_json::to_writer(BufWriter::new(file), &outcome.output)` in `Commands::Solve` (replacing multi-hundred-MB `to_string_pretty` at `line 172`), wrap `--csv-out` in `BufWriter` propagating every `writeln!`/`flush` error, use `nesting_core::model::safe_sheet_area(spec.l, spec.w)` on invalid records, and filter `read_dir` with `is_file()`.
- Modify: `crates/nesting-server/src/main.rs` — Pass bound `port` into `build_router_with_port(Arc::clone(&state), port)`.
- Modify: `crates/nesting-server/src/state.rs` — Filter directory entries with `is_file()`, honor `CARGO_TARGET_DIR` (or temp dir) for `bench_cache_root` with a `256 MB` quota, add safe stale-job cache pruning (`prune_old_bench_caches`), and track `last_completed_bench_job_id`.
- Modify: `crates/nesting-server/src/routes.rs` — Make `host_allowlist_middleware` fail-closed (reject missing `Host` + missing authority, `> 1` `Host` headers, `@`/whitespace, conflicting `Host` vs `req.uri().authority()`, and non-bound ports); add `build_router_with_port(state, port)` gating `:5173` CORS behind `NESTING_DEV_CORS=1` or `!state.web_dist_dir.exists()` (keeping `build_router(state)` delegating to `3001`); move `validate_semaphore` `_permit` INSIDE `spawn_blocking` + trip an `AtomicBool` cancel flag on `5s` timeout in BOTH `api_validate` and `api_solve` (`locked_placements <= 5_000` -> `413`); offload FS ops via `spawn_blocking`; route `api_bench` reads through `state.resolve_dataset_file`; use `safe_sheet_area` + record `valid: false` `BenchFileRecord`s on errors; include `job_id` in EVERY `api_bench` `progress` frame and `BenchSummary`; parse `?job_id=` as typed `Option<u64>` with `canonicalize` containment; remove `tx.blocking_send`, emit SSE `error` on serialization failure in both `api_solve` and `api_bench`, and call `finish_job` BEFORE a `15s` bounded terminal SSE flush.

## Tasks & Steps

- [x] Update `crates/nesting-cli/src/main.rs` `Commands::Solve` and `Commands::Bench`:
  - Start `wall_start = Instant::now()` before reading input JSON, subtract read/parse overhead + I/O slack (`150 ms` for budgets `>= 1,000 ms`, `15 ms` for short budgets) from solver timeout, and record `wall_start.elapsed().as_millis()` on `BenchFileRecord`.
  - Stream compact JSON via `serde_json::to_writer(std::io::BufWriter::new(file), &outcome.output)` in `Commands::Solve` (`line 172`) to prevent multi-second pretty-print RAM/I/O spikes on `20,000`-placement outputs.
  - Write `--csv-out` through `BufWriter` checking every `writeln!` and `flush()` (`ExitCode::from(1)` on error), use `nesting_core::model::safe_sheet_area(spec.l, spec.w)` on failed records, and filter `read_dir` entries with `file_type().is_ok_and(|ft| ft.is_file())`.
- [x] Harden `host_allowlist_middleware` and `CorsLayer` in `crates/nesting-server/src/routes.rs` & `main.rs`:
  - Reject `> 1` `Host` headers (`400 Bad Request`), reject any `@` userinfo, whitespace, or conflicting `Host` vs `req.uri().authority()` (`403 Forbidden`), fail closed (`403`) when both are absent, and restrict allowed ports to the bound `port` (plus `5173` only in dev mode).
  - Add `pub fn build_router_with_port(state: Arc<AppState>, port: u16) -> Router` (keeping `pub fn build_router(state)` delegating to `3001`) using `AllowOrigin::predicate` allowing `http://{127.0.0.1,localhost,[::1]}:{port}` in production, and adding `:5173` ONLY when `std::env::var("NESTING_DEV_CORS").as_deref() == Ok("1") || !state.web_dist_dir.exists()`.
- [x] Fix `validate_semaphore` permit leak and Tokio blocking calls in `routes.rs`:
  - In BOTH `api_validate` and `api_solve` (`locked_placements.len() <= MAX_HTTP_VALIDATE_PLACEMENTS` -> `413`), acquire `_permit`, create `let cancel = Arc::new(AtomicBool::new(false))`, **move `_permit` into the `spawn_blocking` closure** running `validate_exact_cancellable` / `validate_locked_cancellable`, and store `cancel.store(true, Ordering::Relaxed)` if the `5s` `tokio::time::timeout` fires so the semaphore slot stays occupied until the blocking thread exits cleanly.
  - Offload `count_dataset_files`, `list_dataset_files`, `resolve_dataset_file` (with `is_file()`), and cache pruning off async Tokio threads.
- [x] Fix SSE channel deadlock, cache safety & `api_bench` accounting in `state.rs` and `routes.rs`:
  - Return `summary` (with `job_id: Some(job_id)`) from `api_bench`'s `spawn_blocking` (removing `tx.blocking_send`); read dataset files via `state.resolve_dataset_file`; use `safe_sheet_area(spec.l, spec.w)` and record `BenchFileRecord { valid: false, ... }` + emit `progress` (including `"job_id": job_id`) on read/parse/solve errors.
  - Write cached outputs atomically via `.tmp` + `std::fs::rename` enforcing a `256 MB` total cache quota (honoring `CARGO_TARGET_DIR` / temp dir), pruning only stale job directories (`id != current_job_id && id != last_completed_bench_job_id`).
  - Extract `?job_id=` on `GET /api/bench/result/:name` via `Query<BenchResultQuery>` with typed `job_id: Option<u64>` (rejecting `Some(0)` and verifying `fs::canonicalize` stays inside `canonical_cache_root`).
  - Emit SSE `error` on serialization failure in BOTH `api_solve` and `api_bench`; call `state_clone.finish_job(job_id, done_tx).await` **before** flushing the terminal SSE frame with a `15s` timeout so `active_job` never wedges while throttled tabs still receive completed outcomes.
- [x] Add integration tests in `crates/nesting-server/src/routes.rs` covering: missing `Host` (`403`), duplicate `Host` (`400`), `@` authority spoof (`403`), malformed IPv6 `[::1].evil.com:3001` (`403`), production `:5173` CORS rejection vs dev opt-in allow, custom `NESTING_PORT` CORS allow, stalled bounded SSE receiver releasing `active_job` promptly, typed `?job_id=` cache lookup, and corrupt/extreme dataset file counted as `invalid_count: 1` without serialization failure in `/api/bench`.

## Verification

```powershell
cargo test --workspace --release
cargo test --manifest-path crates/nesting-server/Cargo.toml --release
cargo tree -p nesting-cli
```

**Expected Pass Criteria**:
- All workspace and `nesting-server` tests pass with `0` warnings.
- `cargo tree -p nesting-cli` and root `Cargo.lock` contain zero network crates (`tokio`, `hyper`, `axum`, `reqwest`, `mio`, `socket2`).

## Risk Assessment & Rollback

- **Risk**: Tightening `host_allowlist_middleware` port checks could break `oneshot` tests omitting `:3001` in `Host`. **Mitigation**: Verify all existing tests pass `127.0.0.1:3001` and accept default portless `127.0.0.1` / `localhost` / `[::1]` only when explicitly matched or port equals bound `port`.
- **Rollback**: Revert `crates/nesting-cli/src/main.rs` and `crates/nesting-server/src/{main.rs,state.rs,routes.rs}`.
