# Code Review: v2 hardening (excluding solver.rs / geom.rs)

## Outcome

There are no Critical findings. I found one High and three Medium correctness issues, all in the web/server state handling around reports and the benchmark cache. The new Rust validation (forbidden zones, grainline windows, cancellation, min-clearance sweep, rigid-fit witness, serde backward compatibility) checked out as correct, and so did the Host/CORS/CSRF guard, the semaphore-in-`spawn_blocking` design, SSE teardown, upload validation, CSV neutralization and both PowerShell scripts.

Checks run (read-only, `CARGO_TARGET_DIR=target/review`, via `ak host gate`):
- `cargo test --release` for nesting-server: 19 passed.
- `cargo test --release -p nesting-core --lib -- checker model`: 20 passed.
- `cargo test --release -p nesting-cli`: 4 passed.
- `pnpm typecheck`: clean. `vitest run`: 48 passed.

## High

### H1. A locked-placement conflict report is shown as the current layout's report, so Focus and Snap act on the wrong pieces
- Where: `web/src/App.tsx:365-371` (SSE `error` with `report`), `web/src/App.tsx:378-383` (HTTP 422 `ApiConflictError.report`), the gate at `web/src/App.tsx:894`, and the no-op `revalidateIfStale` at `web/src/App.tsx:206` and `:391`.
- Cause: `/api/solve` validates only `config.locked_placements` (`routes.rs:419-442`). The `placement_index_*` values in that report therefore index the locked subset, not `editorStates`. The client writes the report into `report` and `reportRef` but leaves `validatedRevisionRef` alone. In the usual case it already equals `layoutRevisionRef`, so `revalidateIfStale()` in `finally` returns immediately and the stale-index report stays on screen.
- Scenario: states are `[A(set 1, unlocked), A(set 2, locked), ...]`. Locked A(set 2) overlaps something, and the user clicks "Solve / Compact Remaining". The 422 report has `placement_index_a = 0`. `ViolationList` enables Snap because `busy` is false. `planViolationSnap` resolves `states[0]`, and `stillMatches` passes because only `piece_id` is compared. The result is that unlocked A(set 1) gets moved along a witness vector that belongs to a different piece. Focus likewise selects the wrong instance.
- Fix (either works):
  - Show the conflict report only as an error, for example a separate `lockConflictReport` state. Then call `revalidateIfStale` unconditionally, or bump the revision so a fresh full-layout report replaces it.
  - Or remap indices before storing: build `lockedIndexToStateIndex` from `current.filter(s => s.locked)` and rewrite `placement_index_a/b`.
  - Also tighten `stillMatches` to compare `set_id` as well as `piece_id`.

## Medium

### M1. Snap checks the revision gate before flushing a pending inspector edit
- Where: `web/src/App.tsx:894-896`.
- Cause: the gate `validatedRevisionRef === layoutRevisionRef` is checked first. Only then does `flushPendingInspectorEditRef.current?.()` run, which can commit a pose (`commitPose`, then `commitEditorMutation` and `bumpRevision`). `planViolationSnap` then pairs the old report's witnesses with the freshly edited pose.
- Scenario: the user types a new `cx` for piece P without pressing Enter, then clicks Snap on a clearance violation involving P. The flush moves P, and the snap then shifts P by `1.005 - old_gap` along the old witness direction, starting from its new position. Re-validation catches the result, but the snap lands somewhere arbitrary and leaves an extra undo entry.
- Fix: flush first, then check the gate, and abort if the flush changed the revision (`const rev = layoutRevisionRef.current; flush(); if (layoutRevisionRef.current !== rev || validatedRevisionRef.current !== rev) return;`).

### M2. Pruning the bench cache can fail while the previous job is still writing, which disables caching for the whole new sweep
- Where: `crates/nesting-server/src/state.rs:108-118` (5 s handover timeout), `state.rs:199-226` (`prune_old_bench_caches` uses `?` on `remove_dir_all`), and `routes.rs:772-781`.
- Scenario: a canceled sweep overruns the 5 s handover; `validate_exact` in `bench_one_file` (`routes.rs:729`) cannot be cancelled. `start_new_job` gives up waiting, and the new sweep's `prepare_bench_cache` calls `remove_dir_all` on the directory the old worker is still writing (`.tmp` files, then rename). On Windows this fails with sharing or "directory not empty" errors. The `?` aborts the whole prune and `prepare_bench_cache` returns `Err`. The new sweep then runs with `cache = None`, so every "Open in CAD" for it silently falls back to a quick re-solve, and stale directories after the failing entry are never pruned.
- Fix:
  - Make the prune best-effort per entry (log and continue).
  - Never fail `prepare_bench_cache` on a prune error.
  - Optionally skip directories whose job is still running, by tracking in-flight bench ids.

### M3. The Open-in-CAD fallback re-solves with a different seed and budget than the sweep, and the quota makes that fallback common
- Where: `state.rs:205` (bytes of the retained completed sweep count against the new sweep's 256 MiB quota) and `web/src/App.tsx:807-817` (fallback always uses `seed: 42, timeout_ms: 500`).
- Scenario: the user runs a 1000-file sweep. The next sweep starts with most of the quota already used by the retained previous sweep, so later files are not cached (`routes.rs:802-806` only logs to stderr). Opening such a row shows a layout solved with seed 42 at 500 ms, not the sweep's `seed` and `timeout_ms`. The sets and utilization therefore differ from the benchmark row the user clicked. The provenance label says "Benchmark Quick-Solve", but nothing says it differs from the row.
- Fix:
  - Pass the sweep's `seed` and `timeout_ms` (available on `BenchSummary`) through `BenchOpenContext` into the fallback.
  - Mark the result in the UI as not cached.
  - Optionally exclude the retained sweep from the new sweep's quota, or evict it once the new sweep needs the space.

## Low

- **L1. Job ids are reused across server restarts while the cache root persists** (`state.rs:84`, where `next_job_id` starts at 1, and `default_bench_cache_root` under `target/bench-cache`). A browser tab kept open across a restart still holds `liveJobId = N`. Once the new process runs its own job N, `?job_id=N` serves a different sweep's output. Fix: seed `next_job_id` from the largest existing cache directory id plus 1, or add a per-process nonce to the cache path and job id.
- **L2. A drag in progress when a dataset or file load completes is committed against the new document** (`CadCanvas.tsx:207-220`, `App.tsx:474-499`). `loadNewInput` empties the states, then pointer-up commits a "Manual Drag" that matches nothing. This adds an empty undo snapshot and a misleading provenance event. Fix: have `loadNewInput` clear the canvas interaction, or have `handleCommitDragOrRotate` ignore ids that are not present.

## Verified non-issues (checked, no change needed)
- **Orientation check:** the `q_area > 0` rejection in `procrustes_rigid_fit_so2_with_witness` is safe because `is_simple_polygon` already requires a CCW definition (`geom.rs:350-355`).
- **Angle windows:** `normalize_angle_windows` and `angle_in_windows` handle wrapping windows (`[357, 3]`), full turns, and modular tolerance at both ends correctly. The TS mirror (`rigid.ts:520-534`) enforces the same span rule.
- **`min_clearance_sweep` pruning:** both bounds are sound. Ordering by `min` on the sweep axis makes `gap_sweep` monotonic, so `break` is safe, and the cross-axis AABB gap is a lower bound, so `continue` is safe.
- **Serde backward compatibility:** fixture round-trip tests pass. `forbidden_zones`, `allowed_angles_deg` and `job_id` are omitted when absent.
- **Validation semaphore:** the permit is moved into `spawn_blocking`, so a timed-out validation keeps its slot until the thread exits. Cancellation is polled every 256 items and every 4096 pairs.
- **SSE teardown:** `finish_job` runs before the bounded terminal flush, and `SseCancelOnDrop` cancels on disconnect. The stalled-client test passes.
- **Host/CORS/CSRF:** the Host guard is fail-closed (multiple Host headers, absolute-form conflicts, port 0, userinfo). `:5173` is trusted only in dev mode. POST requests need `X-Nesting-Studio: 1`, which forces a CORS preflight.
- **CSV export:** fields are RFC 4180-quoted, and leading `= + - @ TAB CR` is neutralized.
- **SPDX evaluator:** precedence (OR/`/` below AND below atom), WITH pairing and the dev-only MPL handling are correct, and the self-tests cover them.

## Unresolved questions
1. `solver.rs` was out of scope. Does the solver honour `forbidden_zones` and `allowed_angles_deg`? If it does not, every solve of an input that uses them will fail the checker.
2. The CLI now silently clamps a user-supplied `--timeout-ms` to 115 000 (`crates/nesting-cli/src/main.rs:224-226`). Is this intended as a contract change?

Status: DONE_WITH_CONCERNS
Summary: No Critical issues. One High (a locked-conflict report with subset indices drives Focus/Snap on the wrong pieces) and three Medium state and cache issues should be fixed. The Rust checker, server guards, scripts and upload/CSV hardening are sound, and all tests and the typecheck pass.

## Fixes applied

I checked all six findings against the code before changing anything, and each one was accurate. Both `/api/solve` rejection paths (HTTP 422 and the SSE `error` event raised by `SolveError::InvalidLockedPlacements`) return a report indexed over `config.locked_placements` only.

| Finding | Change | Test evidence |
|---|---|---|
| H1 | `web/src/App.tsx`: a locked-placement conflict report no longer replaces `report`/`reportRef`. The banner summarises it through `describeLockConflict`. The violation list keeps the full-layout checker report, which already contains the same locked-piece conflicts with full-list indices. If that report is stale, the existing `revalidateIfStale()` in `finally` refreshes it. `web/src/lib/violation-snap.ts`: `stillMatches` now compares `set_id` as well as `piece_id`. The new `resolveViolationPlacement` makes Focus select a piece only when the report is current and its index still names the same set and piece. | `violation-snap.test.ts`: a clearance snap and a bounds snap are refused when the index names the same piece in another set. There are also tests for `resolveViolationPlacement` (match, set mismatch, null or out-of-range index) and for the banner text. |
| M1 | `handleSnapViolation` flushes the pending inspector edit first. It aborts with "Layout changed since this report; wait for re-validation" if the flush bumped the revision or if the report does not cover the revision. | Covered by typecheck and build. This is component wiring and the repo has no DOM test harness. |
| M2 | `crates/nesting-server/src/state.rs`: `prune_old_bench_caches` is now best-effort. It attempts every stale directory and returns the failures instead of stopping at the first `?`. `prepare_bench_cache` logs those failures and continues. `bench_cache_bytes` skips unreadable job directories. A `RunningBenchGuard`, registered in `run_bench_sweep` in `routes.rs`, keeps a sweep's directory out of pruning until its worker returns, even after a newer job takes the active slot. | `prune_skips_sweeps_whose_worker_is_still_running` and `cache_setup_survives_an_unprunable_entry`. The second test locks a file inside a stale job directory (an exclusive open on Windows, a read-only directory elsewhere). It then checks that setup succeeds, that the later stale directory is still pruned and that the busy one is left in place. |
| M3 | `BenchOpenContext` now carries `seed` and `timeoutMs`. `BenchmarkView` fills them from the finished summary, or from the parameters actually sent while a live sweep is still streaming. `benchResolveConfig` in `web/src/lib/bench-stats.ts` builds the fallback config with the sweep's seed and budget (`Custom`, early stop, the same as the server's bench config), and falls back to 42 / 500 ms only when the parameters are unknown. The Studio header shows an amber "Re-solved, not cached" pill, with a tooltip giving the parameters, until the next load or solve. The provenance action reads "Benchmark Re-Solve (not cached)". | `bench-stats.test.ts`: the config reuses the run's parameters, and falls back to the defaults for null, negative, fractional or NaN inputs. |
| L1 | `AppState::with_paths` seeds `next_job_id` at one above the largest canonical job directory already in the cache root. A stale `?job_id=N` therefore either finds that sweep's original output or nothing, never a new sweep. | `job_ids_continue_above_cache_dirs_left_by_an_earlier_process`: with directories `3`, `12`, `notes` and `099`, the next id is 13, and a missing root gives 1. |
| L2 | `App.tsx` records the document id when a canvas gesture starts, and `loadNewInput` clears it. `handlePreviewPose` and `handleCommitDragOrRotate` ignore a gesture from an earlier document, and the commit also ignores an instance id that is no longer present. No "Manual Drag" history entry or provenance event is recorded against the new document. | Covered by typecheck and build, for the same reason as M1. |

Verification:
- `cargo test --manifest-path crates/nesting-server/Cargo.toml --release`: 22 passed, 0 warnings.
- `pnpm typecheck`: clean. `pnpm test`: 57 passed. `pnpm build`: succeeded.

All commands ran through `ak host gate`. A context hook blocks any command path that contains `target`, so cargo used an isolated `CARGO_TARGET_DIR` in the session scratchpad instead of `target/review-fix`. That still avoids lock contention.

The optional quota change under M3 (excluding or evicting the retained sweep) was not made. The re-solve now uses the same parameters and is labelled as a re-solve, which covers the user-visible mismatch.
