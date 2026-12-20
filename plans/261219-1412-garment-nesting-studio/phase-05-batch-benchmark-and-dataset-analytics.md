---
phase: 5
title: "1000-File Batch Benchmark Runner & Dataset Analytics"
status: completed
priority: P1
effort: "2h"
dependencies: [3, 4]
---

# Phase 5: 1000-File Batch Benchmark Runner & Dataset Analytics

## Goal

Fetch the official 1,000-file `miqua2308/ITHackathon` training dataset (`train/set_000000.json`..`set_000999.json`) and deliver both a zero-network CLI batch benchmark command (`nesting-cli bench`) and an interactive Web Benchmark & Dataset Analytics view with CSV/JSON reporting and one-click CAD inspection.

## Requirements

- **Functional Requirements**:
  <!-- Updated: Red Team Review - Reuse Phase 1 dataset fetch, drop --file-jobs, add --seed & timeout precedence, exit 2 only on invalid/>120s, lightweight BenchFileRecord + server cached GET /api/bench/result/:name & /api/bench/preset, guarded BenchRequest -->
  - **Dataset Reuse (`scripts/fetch-dataset.ps1` from Phase 1)**:
    - Reuse the already-verified `data/ITHackathon/train/set_000000.json`..`set_000999.json` (`1,000` files fetched and schema-validated in Phase 1).
  - **Offline CLI Batch Benchmark (`nesting-cli bench`)**:
    - Subcommand `nesting-cli bench --dir data/ITHackathon/train [--limit N] [--stride K] [--timeout-ms M] [--preset fast|balanced|max] [--seed S] [--csv-out path.csv] [--json-out path.json]` (requiring `stride >= 1`, default `--seed 42`, and explicit precedence: `--timeout-ms` always overrides `--preset`).
    - Evaluate selected dataset files sequentially so per-file `rayon` multi-threading inside `nesting-core` mirrors real single-instance competition evaluation timing without nested thread-pool contention.
    - Mandatory **Exact Checker Gate** on every single file: run `checker::validate_exact` on the 12-decimal serialized-and-reparsed `OutputSpec` of every file; exit CLI with non-zero code `2` strictly when `invalid_count > 0 || max_ms > 120_000` (logging soft budget overruns `elapsed_ms > timeout_ms` as telemetry rather than aborting on OS timer jitter).
    - Compute lightweight scalar per-file records (`BenchFileRecord`: `file_name`, `piece_types`, `pieces_per_set`, `max_vertices`, `set_area_mm2`, `n_max`, `complete_sets`, `wasted_area_mm2`, `utilization_pct`, `elapsed_ms`, `valid`) and aggregate metrics in `BenchSummary` (`files_evaluated`, `valid_count`, `invalid_count`, `total_sets`, `mean_sets`, `mean_utilization_pct`, `median_utilization_pct`, `mean_wasted_area_mm2`, `p50_ms`, `p95_ms`, `max_ms`, `seed`, `timeout_ms`, `records`) — keeping a 1,000-file `bench.json` compact (`< 500 KB`)!
  - **Web Studio Dataset Browser & Batch Analytics (`BenchmarkView.tsx` + `/api/bench`)**:
    - Dataset quick-picker in Studio toolbar to load any `set_000000.json`..`set_000999.json` directly into the CAD Canvas.
    - `POST /api/bench` (SSE stream), `POST /api/bench/stop`, `GET /api/bench/result/:name` (serving per-file `OutputSpec` from a bounded server-side cache `target/bench-cache/<run_id>/<name>.json` cleaned on new run/shutdown), and `GET /api/bench/preset` (serving `docs/bench-1000.json` once generated in Phase 6). `dataset_dir` is injected strictly via `AppState` (NEVER accepted from `BenchRequest`); validate `stride >= 1`, `1 <= limit <= 1000`, per-file budget `200ms..5000ms`, and cap total HTTP bench wall time.
    - Pure-SVG analytics charts (zero heavy charting library bloat): Utilization % histogram, Total Pieces-per-Set vs Achieved `n` scatter plot, KPI summary cards, sortable per-file result table, Export CSV button, offline `bench.json` importer, and **"Open in CAD Studio"** row button loading the file's `InputSpec` plus its cached `GET /api/bench/result/:name` `OutputSpec` (or running a fast deterministic single-file solve fallback when opened from an imported offline `bench.json`).
- **Non-Functional Invariants**:
  - `data/ITHackathon/` MUST remain gitignored so 1,000 dataset JSONs are never committed to the team's submission repository.
  - Zero test-case fingerprinting: `bench` reads each JSON into `InputSpec` and passes `&InputSpec` alone to `nesting-core::solver`.

## Architecture & Data Flow

```text
data/ITHackathon/train/set_000000..000999.json
       │
       ├──► nesting-cli bench --dir ... --seed 42 --csv-out target/bench.csv --json-out target/bench.json
       │      └── Per file: parse InputSpec -> solve_with_callback -> JSON roundtrip -> validate_exact
       │                    (hard fail exit 2 strictly if invalid_count > 0 || max_ms > 120_000)
       │
       └──► nesting-server POST /api/bench (SSE scalar records + server cache GET /api/bench/result/:name)
              OR GET /api/bench/preset (docs/bench-1000.json) / Import bench.json
              └── BenchmarkView.tsx: KPI Cards + SVG Utilization Histogram + Scatter + "Open in CAD Studio"
```

## Files to Create / Modify

- Modify: `crates/nesting-core/src/model.rs` — Add scalar `BenchFileRecord` (`file_name`, `piece_types`, `pieces_per_set`, `max_vertices`, `set_area_mm2`, `n_max`, `complete_sets`, `wasted_area_mm2`, `utilization_pct`, `elapsed_ms`, `valid`) and `BenchSummary` (`files_evaluated`, `valid_count`, `invalid_count`, `total_sets`, `mean_sets`, `mean_utilization_pct`, `median_utilization_pct`, `mean_wasted_area_mm2`, `p50_ms`, `p95_ms`, `max_ms`, `seed`, `timeout_ms`, `records: Vec<BenchFileRecord>`).
- Modify: `crates/nesting-cli/src/main.rs` — Implement `bench` subcommand with `--dir`, `--limit`, `--stride` (`>= 1`), `--timeout-ms` (overrides `--preset`), `--preset`, `--seed`, `--csv-out`, `--json-out`, deterministic sorting of `set_*.json`, and strict post-serialization `validate_exact` assertion (exit `2` on `invalid_count > 0 || max_ms > 120_000`).
- Modify: `crates/nesting-server/src/state.rs` & `crates/nesting-server/src/routes.rs` — Add `POST /api/bench` (using `AppState.dataset_dir`, `stride >= 1`, `1 <= limit <= 1000`, `200 <= timeout_ms <= 5000`, SSE per-file scalar progress + final `BenchSummary`), `POST /api/bench/stop`, `GET /api/bench/result/:name` (bounded cached `OutputSpec`), and `GET /api/bench/preset` (serving `docs/bench-1000.json` when present).
- Modify: `web/src/types/nesting.ts` & `web/src/lib/api.ts` — Add `BenchRequest`, `BenchFileRecord`, `BenchSummary`, and `runBenchStream` / `stopBench` / `fetchBenchResult` / `fetchBenchPreset` helpers.
- Create: `web/src/components/BenchmarkView.tsx` — Stratified/full batch controls (`200ms..5000ms`), preset `docs/bench-1000.json` & offline `bench.json` loader, live progress bar, KPI cards, pure-SVG utilization histogram & piece-count scatter chart, sortable results table, CSV export, and "Open in CAD Studio" loader.
- Modify: `web/src/App.tsx` — Add top-level mode switch (`CAD Nesting Studio` | `Dataset & Batch Benchmark`) and toolbar quick-loader for `set_000000..set_000999`.

## Tasks & Steps

- [x] Implement scalar `BenchFileRecord` / `BenchSummary` in `model.rs` and `nesting-cli bench` in `crates/nesting-cli/src/main.rs` with CSV + compact JSON export, `--seed`, `--timeout-ms` precedence over `--preset`, `stride >= 1` guard, and exit-code `2` on `invalid_count > 0 || max_ms > 120_000`.
- [x] Add `POST /api/bench` SSE streaming, `POST /api/bench/stop`, `GET /api/bench/result/:name`, and `GET /api/bench/preset` to `crates/nesting-server` reusing monotonic `ActiveJob` + RAII `Drop` cancellation, plus route unit test constructing `AppState` with a temp 3-file directory (never accepting `dir` from HTTP request JSON) and asserting `stride: 0` returns `400`.
- [x] Build `BenchmarkView.tsx` with live SSE batch runner, offline `bench.json` / preset `docs/bench-1000.json` loader, SVG histogram & scatter analytics, CSV export, and one-click "Open in CAD Studio" transfer via `GET /api/bench/result/:name` (or deterministic single-file solve fallback).
- [x] Run a real stratified validation sweep over `data/ITHackathon/train` verifying `0` invalid placements across real trouser contours (`6..16` piece types, `4..96` vertices).

## Verification

Run in PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
cargo run --release -p nesting-cli -- bench --dir data/ITHackathon/train --stride 20 --timeout-ms 500 --seed 42 --csv-out target/bench_50.csv --json-out target/bench_50.json
cargo test --workspace
cargo test --manifest-path crates/nesting-server/Cargo.toml
cd web
pnpm typecheck
pnpm test
pnpm build
cd ..
```

**Expected Pass Criteria**:
- `nesting-cli bench` evaluates 50 stratified official files (`set_000000`, `set_000020`, ..., `set_000980`), prints summary table with `invalid_count: 0`, writes `target/bench_50.csv` and compact `target/bench_50.json`, and exits `0`.
- `cargo test --workspace`, `cargo test --manifest-path crates/nesting-server/Cargo.toml`, `pnpm typecheck`, `pnpm test`, and `pnpm build` all exit `0`.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *GitHub network fetch of `miqua2308/ITHackathon` could be slow or offline on demo day*: *Break signal*: `git clone` fails when offline. *Pre-decided response*: `scripts/fetch-dataset.ps1` verifies all `1,000` non-empty files `set_000000..set_000999.json` locally and exits `0` without network access once cached in Phase 1; Web Studio gracefully supports arbitrary local file upload when `dataset_available == false`.
  2. *Running all 1,000 files at `30s` each would take 8.3 hours*: *Break signal*: user clicks "All 1000 files" in UI expecting a 1-minute demo. *Pre-decided response*: default UI preset uses stratified `50 files (stride 20) @ 500 ms` (`~25s` live demo) AND supports `All 1000 files @ 200 ms` (`~3.3 min` full dataset sweep!) plus instant load of pre-generated compact `docs/bench-1000.json` via `GET /api/bench/preset` (emitted in Phase 6).
- **Rollback Strategy**: Delete `target/bench_*` artifacts and revert `BenchmarkView.tsx` tab if needed; core CAD Studio and `nesting-cli solve/check` remain unaffected.
