# Phase 3 Report: CLI Wall-Clock Budget and Loopback SSE Server Resilience

## Outcome

Phase 3 is complete. Every task in `phase-03-cli-budget-and-server-sse-resilience.md` is implemented and ticked, and the phase frontmatter is `status: completed`. The `plan.md` phase table was left for the orchestrator.

- `cargo test --workspace --release`: CLI 4/4 and core 31/31 passed with zero compiler warnings, including the concurrent solver edits as they stood at the time of the run.
- `cargo test --manifest-path crates/nesting-server/Cargo.toml --release`: 19/19 passed with zero compiler warnings. Clippy reports nothing in the owned files.
- `cargo tree -p nesting-cli` contains none of tokio, hyper, axum, reqwest, mio or socket2, and the root `Cargo.lock` has none of them either.
- In a real-file smoke test, `nesting-cli solve set_000000.json --timeout-ms 1000` took 793 ms of wall time, with 764 ms inside the solver. Its compact output passes `nesting-cli check` with 0 violations.

## Files modified

- `crates/nesting-cli/src/main.rs`
- `crates/nesting-server/src/main.rs`
- `crates/nesting-server/src/state.rs`
- `crates/nesting-server/src/routes.rs`

## What changed

**CLI**
- `solve` starts its wall clock before reading the input. It then subtracts the read and parse time plus I/O slack from the solver budget: 150 ms for budgets of 1 s or more, 15 ms for shorter ones, and never less than the 10 ms floor.
- `solve` streams compact JSON through a `BufWriter` and checks the flush. Its stdout line now also prints `wall_ms`.
- `bench` applies the same budget rule to each file and records wall-clock `elapsed_ms` on every record, including failed ones.
- Failed `bench` records use `safe_sheet_area`.
- The CSV and JSON outputs go through `BufWriter`, and every write or flush error exits with code 1.
- Directory listing keeps only regular files. `pieces_per_set` uses a saturating sum.

**Server state**
- Dataset listing, counting and `resolve_dataset_file` accept only regular files.
- The bench cache root is resolved in this order: `CARGO_TARGET_DIR`, then `<repo>/target` if it exists, then the OS temp directory.
- `prepare_bench_cache` prunes only old job directories, meaning directories with a numeric name other than the current job or `last_completed_bench_job_id`. It never touches symlinks or unrelated entries.
- `BenchCacheWriter` writes each result to a `.tmp` file and renames it into place. It enforces a 256 MB quota that also counts the retained completed job.
- `resolve_bench_cache_file` canonicalizes the path and checks it stays inside the cache root.

**Server routes**
- The `Host` check now rejects by default:
  - more than one `Host` header returns 400;
  - a missing `Host` with no absolute URI returns 403;
  - `@`, whitespace, control characters or path delimiters return 403;
  - malformed `[::1]…` forms return 403;
  - a `Host` that disagrees with the request URI returns 403;
  - a port other than the bound one returns 403, with 5173 also allowed in dev mode.
- CORS allows an origin only if it exactly matches `http://{127.0.0.1,localhost,[::1]}:{port}`. Port 5173 is allowed only when `NESTING_DEV_CORS=1` or `web/dist` is missing.
- `build_router_with_port` is new, and `build_router` now calls it with port 3001. The server binds first and then passes the port it actually bound to the router.
- In `/api/validate` and in the locked-placement check of `/api/solve`, the validation permit now moves into the `spawn_blocking` closure. A 5 s timeout sets the cancel flag. More than 5,000 locked placements returns 413.
- All filesystem work now runs on blocking threads instead of Tokio's async threads.
- `/api/bench` no longer uses `blocking_send`. The sweep returns its summary, which now carries `job_id`, and reads files through `resolve_dataset_file`.
  - A read, parse or solve failure produces a `valid: false` record with a finite area, plus a `progress` frame carrying `error`.
  - Every `progress` frame includes `job_id`.
- In both `/api/solve` and `/api/bench`, a serialization failure now sends an SSE `error` frame. Both call `finish_job` before trying to send the final event, and give the client up to 15 s to receive it.
- `GET /api/bench/result/:name` accepts a typed `?job_id=` (`Option<u64>`). `0` and non-numeric values return 400, and unknown ids return 404.

## New tests

All 9 server integration tests listed in the phase file are in place. Each one asserts the specific behavior it targets:

| Test | What it checks |
|------|----------------|
| `test_host_guard_is_fail_closed` | Missing, duplicate, `@`, malformed IPv6, wrong-port and conflicting `Host` or authority |
| `test_dev_server_origin_allowed_only_in_dev_mode` | Production rejects `:5173`, dev mode allows it, and a missing SPA build falls back to dev mode |
| `test_custom_port_drives_cors_and_host_guard` | A custom port is allowed by both CORS and the `Host` check; `:3001` is then rejected |
| `test_stalled_sse_client_releases_active_job` | With 80 failing files, the 64-slot channel is full and the client never reads. The job slot is still freed, and the summary arrives once reading resumes |
| `test_bench_counts_corrupt_and_extreme_files_as_invalid` | A sheet of `L = W = 1e308` and a truncated JSON file each give `invalid_count: 1`, finite area, `job_id` on every frame and no `error` event |
| `test_bench_result_lookup_by_typed_job_id` | Valid, `0`, non-numeric, overflowing and unknown `job_id` values return the expected statuses |

The other new tests are:
- `test_solve_rejects_oversized_locked_placements`;
- a permit-release assertion added to the existing validate test;
- 5 unit tests in `state.rs`;
- 4 unit tests in the CLI.

## Deviations

- A `Host` header without a port is treated as port 80, so it is rejected unless the server is bound to port 80. Browsers always send the port when it is not the default, so this only blocks hand-made requests. No existing test sent a `Host` without a port.
- The pre-flight `validate_input_spec` check in `/api/solve` still runs inline, as before. It is bounded by the input-size limits, and running it under the validation permit would make plain solves return 503 whenever all validation slots are busy. Only the locked-placement check takes a permit.
- I added `wall_ms` to the CLI `solve` stdout line as evidence for the wall-clock budget. No script parses that line.
- The corrupt and extreme dataset cases run as two separate sweeps, each asserting `invalid_count: 1`, to match the wording in the phase file.
- I fixed three existing clippy lints in the owned files, and changed `&PathBuf` parameters to `&Path` in the CLI.
- Builds used `CARGO_TARGET_DIR=target/phase3` to avoid lock contention with the other agent.

## Unresolved questions

- The web client already sends `?job_id=` and reads `job_id` from progress frames. It does not yet use the new optional `error` field on progress frames.
- When the `CARGO_TARGET_DIR` environment variable is not set and `<repo>/target` does not exist, the bench cache lives in the OS temp directory. Two server instances on different ports would share that directory and could prune each other's cached results. This is unlikely with a single loopback user.
