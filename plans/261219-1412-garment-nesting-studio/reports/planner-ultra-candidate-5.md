# Anonymized Plan — Candidate E

=== FILE: plan.md ===
---
title: "IT Hackathon 2026 — 2D Garment CAD Nesting Studio & Rust Solver"
description: "Vertical-slice implementation plan for an IEEE-754 exact-verified Rust 2D irregular complete-set nesting engine, offline CLI, streaming local axum server, and React/TypeScript CAD Nesting Studio."
status: pending
priority: P1
effort: 26h
branch: main
tags: [feature, backend, frontend, api, critical]
blockedBy: []
blocks: []
created: 2026-12-19
---

# IT Hackathon 2026 — 2D Garment CAD Nesting Studio & Rust Solver

## Overview

Deliver a competition-ready 2D Irregular Garment Pattern Nesting system before `2026-12-20 23:59 GMT+7`: a zero-network Rust core (`nesting-core`) implementing the exact IEEE-754 Official Checker (`ε = 1e-6 mm`, `g = 1 mm`, `det(Rot) = +1`, true circles) and a multi-threaded anytime complete-set solver, exposed through both a standalone Offline CLI (`nesting-cli`) and a local HTTP/SSE server (`nesting-server`) driving a React + TypeScript + Vite + Tailwind CAD Nesting Studio (`web/`).

## Scope Challenge

- **Existing code**: Greenfield workspace (`F:\Nam\UIT\IU Hackathon 2026`); official 1,000-file training corpus fetched from `https://github.com/miqua2308/ITHackathon.git` (`train/set_000000.json`..`set_000999.json`).
- **Requested scope**: Rust core solver + exact checker, Offline CLI (single & batch), local Rust HTTP/SSE server, React/TS CAD Studio (live auto-solver `5s/30s/115s`, SVG vector checker overlay, `+Y`-up interactive drag & `0°..360°` rotate editor with piece/set locking & "Solve / Compact Remaining", 1,000-file batch benchmark & analytics, Responsible AI & Compliance Drawer per Điều 10/11/15/22, `README.md` + Hồ sơ 01 B3/B5 stats).
- **Complexity**: 3 Rust workspace crates + 1 Vite React SPA across 6 vertical-slice phases; zero auth, zero external DB, zero cloud dependencies.
- **Selected mode**: `HOLD SCOPE` — 100% requested scope delivered vertical-slice-first (Phase 02 already yields a valid standalone competition deliverable).

## Extension Trace (Final Round — Điều 9 Inheritance)

- **Credible Final Round variant**: Fabric defect/forbidden zones (`defects` polygons/circles on sheet `L x W`) + garment grainline/nap angle rules (`grain_rule`: fixed `0°/180°` or `±Δθ` tilt tolerance per piece).
- **Contracts that stay stable**: `PlacementOutput` JSON (`{set_id, piece_id, vertices | center}`), Kabsch proper rigid-fit math, `1 mm` pairwise clearance, SSE job lifecycle, and UI canonical state `(set_id, piece_id, tx, ty, theta_rad, locked)`.
- **Pieces that change**: `#[serde(default)]` fields on `NestingInput`/`PieceSpec` (`nesting-core::model`); defect-distance & recovered-`θ` checks in `nesting-core::checker`; static obstacle pre-seeding in `SpatialIndex` + per-piece angle filtering in `nesting-core::solver`; hatched defect overlay & rotation snap clamp in `web/`.
- **Proof in this plan**: Phase 02 builds static obstacle pre-seeding (`locked_placements`) and per-piece `OrientationConstraint` directly in `nesting-core::solver` and verifies both together in `crates/nesting-core/tests/extension_seam_test.rs` with zero speculative plugin scaffolding.

## Phases

| Phase | Name | Effort | Status |
|-------|------|--------|--------|
| 1 | [Workspace Bootstrap, Domain Contracts & Exact IEEE-754 Checker](./phase-01-workspace-and-exact-checker.md) | 4h | Pending |
| 2 | [High-Performance Anytime Nesting Engine & Offline CLI](./phase-02-anytime-solver-and-offline-cli.md) | 7h | Pending |
| 3 | [Local Streaming Backend Server (Axum HTTP + SSE)](./phase-03-streaming-backend-server.md) | 3.5h | Pending |
| 4 | [CAD Nesting Studio — Live Solver, Vector Checker & Interactive Editor](./phase-04-cad-nesting-studio-frontend.md) | 6.5h | Pending |
| 5 | [Batch Benchmark Runner UI & 1,000-File Dataset Analytics](./phase-05-batch-benchmark-and-analytics.md) | 2.5h | Pending |
| 6 | [Responsible AI Drawer, Full-Corpus Verification & Submission Package](./phase-06-compliance-verification-and-delivery.md) | 2.5h | Pending |

## Acceptance Criteria

- `nesting-cli solve` & `nesting-server` emit 12-decimal `placements.json` within `< 118s` (hard cap `120s`) with `0` checker violations across all tested official `train/set_*.json` files and synthetic circle/concave suites.
- Zero network dependencies in `nesting-core` and `nesting-cli`; zero test-case fingerprinting or precomputed lookup tables.
- CAD Studio preserves CCW winding (`det(Rot) = +1`, zero mirroring) under `+Y`-up to SVG transform, highlights all 4 violation classes with witness geometry, and supports human-in-the-loop lock + "Solve / Compact Remaining".
- Responsible AI Drawer, OSS license inventory, `README.md`, and Section B3/B5 benchmark stats satisfy Điều 10, 11, 12, 15, 22.

## Key Dependencies

- Verified local toolchain on Windows 11 (`pwsh`): `rustc 1.91.1`, `cargo 1.91.1`, `node v26.7.0`, `pnpm 10.33.2`, `git`.
- Phase ordering: `Phase 1 -> Phase 2 -> Phase 3 -> Phase 4 -> Phase 5 -> Phase 6` (`Phase 4` UI shell can scaffold once `Phase 1` JSON contracts freeze).

=== FILE: phase-01-workspace-and-exact-checker.md ===
---
phase: 1
title: "Workspace Bootstrap, Domain Contracts & Exact IEEE-754 Checker"
status: pending
priority: P1
effort: "4h"
dependencies: []
---

# Phase 1: Workspace Bootstrap, Domain Contracts & Exact IEEE-754 Checker

## Goal

Initialize the Rust/TypeScript monorepo, fetch the 1,000-file official training dataset, and implement a bit-accurate IEEE-754 Official Checker (`ε = 1e-6 mm`) in `nesting-core` and `nesting-cli check` that serves as the single mathematical source of truth for all downstream solving and UI validation.

## Requirements

- **Functional**:
  - Parse official `input.json` (`L, W` positive integers; `<= 30` piece types; `sum(quantity) <= 40`; simple CCW polygons `3..256` vertices with `area > 0` and allowed collinear vertices; circles with integer `radius >= 1`) and `placements.json` (`set_id`, `piece_id`, `vertices` or `center`), accepting empty `{"placements": []}` as valid (`n = 0`, `WA = L * W`).
  - Enforce **Complete-Set Integrity**: every distinct `set_id` present in `placements` must contain the exact `quantity` of every piece type in `input.pieces`; partial sets, extra pieces, unknown `piece_id`, or mismatched shape kind (`vertices` vs `center`) fail validation.
  - Enforce **Proper Rigid Transform Match (`det(Rot(θ)) = +1`, no reflection/scaling)**: given input vertices `P_1..P_m` and submitted `Q_1..Q_m` (identical count and order), compute vertex centroids `P_bar`, `Q_bar` and complex cross-covariance `C = sum(p_ix*q_ix + p_iy*q_iy)`, `S = sum(p_ix*q_iy - p_iy*q_ix)`, `R = hypot(C, S)`, `(cos θ, sin θ) = (C / R, S / R)` (with `R == 0` fallback `(1, 0)`), `T = Q_bar - Rot(θ) * P_bar`, and `Q_hat_i = T + Rot(θ) * P_i`. Reject if `max_i ||Q_i - Q_hat_i||_2 > 1e-6 mm`. Run all subsequent checks on `Q_hat` (and exact input `radius` at submitted `center` for circles).
  - Enforce **Sheet Containment**: every piece inside `[-1e-6, L + 1e-6] x [-1e-6, W + 1e-6]` (`Q_hat` vertices for polygons; `[cx - r, cx + r] x [cy - r, cy + r]` for circles). Boundary contact is valid.
  - Enforce **Exact Cutting Gap (`g = 1 mm`)**: exact Euclidean distance between every pair of placed solid shapes (polygon–polygon, polygon–circle, circle–circle, including concave hollows and full interior containment) must be `>= 1.0 - 1e-6 mm`. Circles are evaluated analytically, never approximated as polygons.
  - Emit structured `CheckReport` containing `is_valid`, `complete_sets` (`n`), `piece_set_area_mm2` (`A_set`), `waste_area_mm2` (`WA`), `utilization_pct`, `min_clearance_mm`, `max_rigid_error_mm`, and `violations` (including closest 2D witness coordinates `[x, y]` for clearance and boundary errors).
- **Non-Functional**:
  - `nesting-core` and `nesting-cli` must link **zero** networking crates.
  - Reject `NaN` / `±Infinity` coordinates at deserialization/validation boundary.
  - Preserve original input vertex array `P_1..P_m` unchanged (never strip collinear vertices from canonical input specs).

## Architecture & Data Flow

```text
input.json + placements.json
   │
   ▼
nesting-core::model (serde finite-f64 parse + schema bounds check)
   │
   ▼
nesting-core::checker::validate()
   ├─► 1. Complete-set inventory table (group by set_id -> exact quantity match per piece_id)
   ├─► 2. Proper Rigid-Fit Kabsch recovery (P_i, Q_i -> θ, T, Q_hat_i; assert max_err <= 1e-6)
   ├─► 3. Sheet containment on Q_hat / (center, radius) within [-1e-6, L+1e-6] x [-1e-6, W+1e-6]
   └─► 4. AABB broad-phase (margin 1.0 mm) -> Exact narrow-phase solid distance + witness points:
          • Circle-Circle: max(0, ||c1 - c2||_2 - (r1 + r2))
          • Poly-Circle:   0 if center_in_poly(c, Q_hat) else max(0, min_edge_pt_dist(Q_hat, c) - r)
          • Poly-Poly:     0 if edge_hit || pt_in_poly(A0, B) || pt_in_poly(B0, A) else min_seg_seg_dist
   │
   ▼
CheckReport (JSON / CLI exit code 0 or 1)
```

## Files to Create / Modify

- Create: `.gitignore`
- Create: `Cargo.toml`
- Create: `scripts/fetch-dataset.ps1`
- Create: `crates/nesting-core/Cargo.toml`
- Create: `crates/nesting-core/src/lib.rs`
- Create: `crates/nesting-core/src/model.rs`
- Create: `crates/nesting-core/src/geom.rs`
- Create: `crates/nesting-core/src/checker.rs`
- Create: `crates/nesting-core/tests/checker_adversarial_test.rs`
- Create: `crates/nesting-cli/Cargo.toml`
- Create: `crates/nesting-cli/src/main.rs`
- Create: `crates/nesting-server/Cargo.toml`
- Create: `crates/nesting-server/src/main.rs`

## Tasks & Steps

- [ ] Create root `.gitignore` excluding `/target/`, `/web/node_modules/`, `/web/dist/`, `/data/ITHackathon/`, and `/reports/*.csv`, `/reports/*.json`.
- [ ] Create workspace `Cargo.toml` (`resolver = "2"`, members `["crates/nesting-core", "crates/nesting-cli", "crates/nesting-server"]`) with `[profile.release]` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`). Scaffold minimal `crates/nesting-server` binary stub so `cargo check --workspace` succeeds from Phase 1 onward.
- [ ] Write `scripts/fetch-dataset.ps1` to idempotently clone `https://github.com/miqua2308/ITHackathon.git` (`--depth 1`) into `data/ITHackathon` and assert `train/set_000000.json` through `train/set_000999.json` (`1000` files) exist and parse cleanly.
- [ ] Implement `crates/nesting-core/src/model.rs`:
  - `NestingInput { L: u32, W: u32, pieces: Vec<PieceSpec> }` (using `#[serde(rename = "L")]` / `#[serde(rename = "W")]`).
  - `PieceSpec` supporting untagged/field-dispatched polygon (`vertices: Vec<[f64; 2]>`) or circle (`radius: u32`), preserving immutable `vertices` order and count.
  - `PlacementOutput { placements: Vec<PlacedPiece> }` with `Fixed12` custom serialization formatting every output coordinate to `12` decimal places (`{:.12}`) and normalizing `-0.0` to `0.000000000000`.
  - `CheckReport` and tagged `CheckViolation` enum (`InvalidInput`, `UnknownPiece`, `IncompleteSet`, `RigidFitError`, `OutOfBounds`, `ClearanceViolation` with `piece_a`, `piece_b`, `distance_mm`, `witness_a`, `witness_b`).
- [ ] Implement `crates/nesting-core/src/geom.rs` in IEEE-754 `f64`:
  - `shoelace_signed_area`, consecutive-vertex distinctness check, non-self-intersecting simple polygon check (proper segment crossing + non-adjacent vertex-on-edge overlap rejection while permitting `180°` collinear consecutive edges!).
  - `point_in_polygon_inclusive` (exact on-segment check + winding number so boundary points and concave pockets with horizontal ray-vertex hits never misclassify).
  - Exact `pt_seg_dist_with_witness`, `seg_seg_dist_with_witness`, `poly_poly_dist_with_witness`, `poly_circle_dist_with_witness`, and `circle_circle_dist_with_witness` (handling circle-inside-polygon, polygon-inside-circle, and polygon-inside-concave-hollow vs polygon-inside-solid-interior accurately!).
  - `fit_proper_rigid_transform(p: &[[f64; 2]], q: &[[f64; 2]]) -> RigidFitResult` using vertex centroids and `(C, S)` cross-covariance (`det = +1` strictly).
- [ ] Implement `crates/nesting-core/src/checker.rs` (`validate` and `validate_json_str`) enforcing `EPS = 1e-6`, reconstructing `Q_hat`, computing `A_set` (polygon shoelace + `π * r²` in `f64`), `WA = (L * W) as f64 - (n as f64) * A_set`, and returning all detected violations.
- [ ] Implement `crates/nesting-cli/src/main.rs` with `clap` subcommand `check --input <PATH> --output <PATH> [--json]` plus `validate-dataset --dataset-dir data/ITHackathon/train` to verify every single official training file parses and passes input-invariant checks.
- [ ] Write `crates/nesting-core/tests/checker_adversarial_test.rs` covering:
  1. Empty `{"placements": []}` -> valid, `n = 0`, `WA = L * W`.
  2. Chiral asymmetric `L`-polygon reflected across X or Y axis -> rejected with `RigidFitError` (`max_err >> 1e-6`).
  3. Uniformly scaled (`1.0001x`) or vertex-reordered/collinear-stripped polygon -> rejected.
  4. Piece touching `x = 0`, `x = L`, `y = 0`, `y = W` within `5e-7 mm` -> accepted; piece protruding `2e-6 mm` -> rejected with `OutOfBounds`.
  5. Two pieces separated by `1.000000 mm` and `0.9999995 mm` -> accepted; separated by `0.999998 mm` -> rejected with `ClearanceViolation`.
  6. Small piece nested inside a deep **exterior** concave `U`-pocket at `>= 1.0 mm` wall clearance -> accepted; small piece nested inside a **solid** polygon interior or circle interior -> rejected (`distance_mm == 0.0`).
  7. True circle vs diagonal polygon corner at `0.999995 mm` vs `1.000005 mm` (proving no polygon-approximation error on circles).
  8. Complete set `set_id = 1` + partial `set_id = 2` missing 1 piece -> rejected (`IncompleteSet`, `n = 0`).

## Verification

- Fetch and verify all 1,000 official training files:
  ```powershell
  pwsh -NoProfile -File scripts/fetch-dataset.ps1
  ```
  Expected: `Verified 1000 training files in data/ITHackathon/train (set_000000.json .. set_000999.json).`
- Run core + adversarial checker unit tests and dataset schema check:
  ```powershell
  cargo test -p nesting-core -- --nocapture
  cargo run --release -p nesting-cli -- validate-dataset --dataset-dir data/ITHackathon/train
  ```
  Expected: all tests pass (`0 failed`), and `Validated 1000/1000 dataset inputs: 0 schema errors`.
- Verify zero networking crates in `nesting-core` and `nesting-cli`:
  ```powershell
  cargo tree -p nesting-core -p nesting-cli
  ```
  Expected: tree contains zero occurrences of `reqwest`, `hyper`, `ureq`, `mio`, `tokio`, or `socket2`.

## Risk Assessment & Rollback

- **Load-bearing assumption 1**: Official training files (`train/set_*.json`) may contain `180°` collinear consecutive vertices along straight trouser seams.
  - *Break signal*: `validate-dataset` rejects valid official training files during non-self-intersection check.
  - *Pre-decided response*: Distinguish adjacent-edge shared endpoints (allowed at `180°` collinear continuation; rejected only at `0°` fold-back overlap) from non-adjacent segment intersections; test immediately against all 1,000 `train/set_*.json` files in Phase 1 before writing solver code.
- **Load-bearing assumption 2**: `point_in_polygon` horizontal ray-casting can misclassify concave hollows when a ray hits a polygon vertex tangentially.
  - *Break signal*: Concave `U`-pocket adversarial test falsely reports interior overlap (`dist = 0`).
  - *Pre-decided response*: Use standard half-open upward/downward edge crossing rule (`(y_i > py) != (y_j > py)`) preceded by exact `pt_seg_dist == 0.0` boundary check.
- **Rollback**: Revert workspace files or reset `crates/nesting-core` without side effects (`data/ITHackathon` is isolated and gitignored).

=== FILE: phase-02-anytime-solver-and-offline-cli.md ===
---
phase: 2
title: "High-Performance Anytime Nesting Engine & Offline CLI"
status: pending
priority: P1
effort: "7h"
dependencies: [1]
---

# Phase 2: High-Performance Anytime Nesting Engine & Offline CLI

## Goal

Deliver a complete, competition-shippable standalone solver (`nesting-core::solver` + `nesting-cli solve` & `nesting-cli bench`) that maximizes integer `n` complete sets under configurable runtime budgets (`<= 115s` default, `< 120s` hard ceiling), supports human-in-the-loop locked pieces, and guarantees 100% Official Checker validity on every emitted output.

## Requirements

- **Functional**:
  - Maximize integer `n` complete sets (`WA = L * W - n * A_set`) with zero partial sets ever emitted.
  - Compute theoretical upper bound `n_ub = floor((L * W) as f64 / A_set)` and terminate immediately upon reaching `best_n == n_ub` to win execution-time tie-breakers (`|ΔWA| < 0.01 mm²`).
  - Use internal safety margins `g_safe = 1.005 mm` and sheet inset `δ_sheet = 0.002 mm`, emit placements directly from canonical `(piece_id, θ_f64, tx_f64, ty_f64)` applied to immutable `PieceSpec.vertices` (guaranteeing `det = +1` and exact vertex count/order), serialize coordinates to `12` decimal places, and pass every candidate through post-JSON-roundtrip `checker::validate_json_str` before promotion.
  - Support `locked_placements: &[LockedPlacement]` ("Solve / Compact Remaining"): pre-insert locked shapes into the collision index, complete any partially locked `set_id`s first, and pack additional complete sets in remaining sheet space.
  - Support streaming `ProgressSink` callbacks (`elapsed_ms`, `iterations`, `target_sets`, `best_complete_sets`, `waste_area_mm2`, `utilization_pct`, `best_output`) and cooperative cancellation (`&AtomicBool`) + hard wall-clock deadline watchdog.
  - Expose `nesting-cli solve --input <IN> --output <OUT> [--time-limit-secs 115] [--seed 20261220] [--threads N]` and `nesting-cli bench --dataset-dir <DIR> [--limit N] [--time-limit-secs T] --report-out <JSON> [--csv-out <CSV>]`.
- **Non-Functional**:
  - Deterministic execution for a given `--seed` and thread count; zero filename/hash/dimension test-case fingerprinting; zero network I/O.
  - Fast initial greedy solution committed within `< 300 ms` on `L = 6000, W = 1500`, followed by continuous anytime improvement up to time budget.

## Architecture & Data Flow

```text
NestingInput + SolveConfig(budget, seed, threads) + LockedPlacements
   │
   ▼
preprocess::prepare_pieces()
   ├─► Circles: single orientation [0.0 rad], exact (center, radius)
   ├─► Polygons: rotating-calipers min-width principal axes + cardinal {0°,90°,180°,270°} + 45° steps
   ├─► 180° complementary garment-pair evaluation + OrientationConstraint seam filter
   └─► Conservative dilated u64 row-bitmasks (pitch Δ = 2.0 mm coarse / 1.0 mm fine, margin g_safe = 1.005 mm)
   │
   ▼
search::solve_anytime()  [deadline = start + min(budget, 118.0s), cancel_flag: &AtomicBool]
   ├─► Step 0: Pre-seed LockedPlacements into SpatialIndex + BitmaskGrid; complete partial locked sets
   ├─► Step 1: Fast Greedy Complete-Set Baseline (< 300 ms) -> JSON-roundtrip checker gate -> best_output
   ├─► Step 2: Target k = best_n + 1 (while k <= n_ub && !deadline && !cancelled):
   │     • Pool all k * sum(quantity) pieces across sets 1..=k
   │     • Parallel rayon workers explore deterministic seeded orderings & orientations (LAHC / Ruin-&-Recreate)
   │     • Placement kernel: u64 bitmask pocket scan -> continuous binary-search slide_left_bottom_exact()
   │       against exact SpatialIndex (dist >= 1.005 mm, inset >= 0.002 mm)
   │     • If strip span X_max <= 1.12 * L: run leftmost-gravity + micro-angle (±1°..±5°) squeeze compaction
   │     • When X_max <= L - 0.002: JSON-roundtrip checker::validate_json_str() -> promote best_output,
   │       notify ProgressSink, increment k = best_n + 1 (early break if best_n == n_ub)
   └─► Fallback safety net: if best_n == 0, emit verified {"placements": []}
```

## Files to Create / Modify

- Modify: `crates/nesting-core/Cargo.toml` (add `rayon`, `rand`)
- Modify: `crates/nesting-core/src/lib.rs`
- Modify: `crates/nesting-core/src/model.rs` (add `LockedPlacement`, `OrientationConstraint`, `SolveConfig`, `SolveProgress`, `SolveOutcome`)
- Create: `crates/nesting-core/src/solver/mod.rs`
- Create: `crates/nesting-core/src/solver/preprocess.rs`
- Create: `crates/nesting-core/src/solver/spatial.rs`
- Create: `crates/nesting-core/src/solver/search.rs`
- Create: `crates/nesting-core/tests/solver_correctness_test.rs`
- Create: `crates/nesting-core/tests/extension_seam_test.rs`
- Modify: `crates/nesting-cli/src/main.rs` (implement `solve` and `bench` subcommands)

## Tasks & Steps

- [ ] Implement `crates/nesting-core/src/solver/preprocess.rs`:
  - Compute piece area, centroid, bounding circle, convex hull, and rotating-calipers minimum-height principal orientation `θ_min_w` so angled garment panels align flat along `L` or `W`.
  - Build candidate orientation bank per piece filtered through `OrientationConstraint` (`Free` default: `{0°, 90°, 180°, 270°, θ_min_w, θ_min_w + 180°, θ_min_w + 90°, θ_min_w + 270°}` deduplicated modulo `2π`; `[0.0]` for circles; explicit allowed angles/ranges when constrained).
  - Rasterize each `(piece_idx, orient_idx)` into a conservative dilated `u64` bitmask template (`g_safe / 2` + grid diagonal padding) so bitwise `AND == 0` guarantees a fast coarse candidate slot without missing valid free pockets larger than grid pitch.
- [ ] Implement `crates/nesting-core/src/solver/spatial.rs`:
  - `SpatialIndex`: 2D uniform cell grid (`cell_size = 64.0 mm`) indexing placed shapes (`PlacedShape` holding `Q_hat` vertices + edge AABBs for polygons, or `(center, radius)` for circles) for sub-microsecond exact clearance queries (`has_clearance_ge(candidate, 1.005)` and `within_sheet_inset(candidate, L, W, 0.002)`).
  - `BitmaskGrid`: `u64`-packed occupancy rows covering `[0, L_strip] x [0, W]`, finding leftmost feasible `(x_grid, y_grid)` pockets (including concave cavities behind already placed pieces!).
  - `slide_left_bottom_exact`: given a coarse feasible `(x0, y0)`, run 10-step binary-search coordinate descent (`-X`, then `-Y`/`+Y` toward sheet wall, then `-X` again) directly against `SpatialIndex` so pieces nest tightly at `~1.005 mm` exact Euclidean gap.
- [ ] Implement `crates/nesting-core/src/solver/search.rs` and `mod.rs`:
  - Pre-load `locked_placements` into a base `SpatialIndex` + `BitmaskGrid`; verify locked pieces satisfy sheet bounds and pairwise gap, and identify missing pieces needed to complete any partially locked `set_id`s (returning `SolveStatus::IncompleteLockedSet` if locked partial sets cannot be completed).
  - Implement Fast Greedy Complete-Set Baseline packing one set at a time (descending area) in `< 300 ms` so `best_output` is immediately populated.
  - Implement Pooled Target-`k` Anytime Search (`k = best_n + 1 ..= n_ub`) across a caller-supplied or local `rayon::ThreadPool`: workers mutate piece permutation weights & orientation choices via deterministic seeded Ruin-and-Recreate / Late-Acceptance perturbations, running `squeeze_compact_strip` (leftmost-gravity re-sliding + `±1°, ±2°, ±5°` continuous micro-rotations) whenever strip length `X_max <= 1.12 * L`.
  - Enforce **Mandatory Output Gate**: serialize candidate `PlacementOutput` to 12-decimal JSON string and call `checker::validate_json_str(input, &json)` before updating `best_output` or invoking `ProgressSink::on_progress`.
  - Enforce hard deadline check (`Instant::now() >= deadline || cancel_flag.load(Ordering::Relaxed)`) inside every piece-placement iteration, clamping maximum CLI/API budget to `118.0s`.
- [ ] Extend `crates/nesting-cli/src/main.rs`:
  - `solve`: reads `--input`, runs `solver::solve`, writes verified 12-decimal JSON atomically via temp file + rename to `--output`, prints summary (`n`, `WA`, `utilization %`, `min_gap_mm`, `elapsed_ms`) to `stderr`.
  - `bench`: iterates sorted `set_*.json` in `--dataset-dir` (up to `--limit`), runs `solver::solve` + independent `checker::validate_json_str` audit on every output, fails non-zero if **any** output is invalid or exceeds `120s`, and writes aggregate + per-file stats to `--report-out` JSON and optional `--csv-out` CSV.
- [ ] Write `crates/nesting-core/tests/solver_correctness_test.rs` (testing polygons + circles mixed sets, huge unplaceable piece `r > W` -> `{"placements": []}` in `< 5 ms`, tight `n == n_ub` early exit, locked-piece completion, and immediate cancellation returning valid best-so-far).
- [ ] Write `crates/nesting-core/tests/extension_seam_test.rs` proving the Final Round seam: pre-seed an interior polygonal obstacle ("fabric defect") via static obstacle insertion + restrict pieces to `0° / 180° ± 2°` via `OrientationConstraint`, solve, and assert `checker::validate` passes with `>= 1.0 mm` distance from the defect polygon and all recovered angles within grain tolerance.

## Verification

- Run all solver and Final Round extension-seam unit/integration tests:
  ```powershell
  cargo test -p nesting-core --release -- --nocapture
  ```
  Expected: `solver_correctness_test` and `extension_seam_test` pass (`0 failed`).
- Run single-file CLI solve + independent CLI check round-trip on `set_000000.json`:
  ```powershell
  New-Item -ItemType Directory -Force reports | Out-Null
  cargo run --release -p nesting-cli -- solve --input data/ITHackathon/train/set_000000.json --output reports/smoke_000000.json --time-limit-secs 5
  cargo run --release -p nesting-cli -- check --input data/ITHackathon/train/set_000000.json --output reports/smoke_000000.json --json
  ```
  Expected: `check` exits with code `0`, `is_valid: true`, `complete_sets >= 1`, `min_clearance_mm >= 1.0`.
- Run 25-file batch smoke benchmark verifying zero invalid layouts and budget compliance:
  ```powershell
  cargo run --release -p nesting-cli -- bench --dataset-dir data/ITHackathon/train --limit 25 --time-limit-secs 2 --report-out reports/smoke-bench-25.json --csv-out reports/smoke-bench-25.csv
  ```
  Expected: `25/25 valid (0 invalid, 0 timeouts)`, `reports/smoke-bench-25.json` created with positive complete sets and mean elapsed `<= 2100 ms`.

## Risk Assessment & Rollback

- **Load-bearing assumption 1**: Conservative bitmask pitch (`Δ = 2.0 mm` coarse) plus continuous `slide_left_bottom_exact` achieves competitive garment marker density (`~70–82%` utilization on trouser contours) within `5s–30s`.
  - *Break signal*: 25-file smoke benchmark shows mean utilization `< 62%` or multiple `n = 1` regressions where `n_ub >= 3`.
  - *Pre-decided response*: Switch bitmask pitch automatically to `Δ = 1.0 mm` when `W <= 2000` (`1500` rows = only `24` `u64` words along `W` or `94` `u64` words along `L = 6000`, still `< 1.2 KB` per template!) and prioritize interleaved `0° + 180°` complementary trouser-leg ordering in worker 0.
- **Load-bearing assumption 2**: Multi-threaded `rayon` workers checking deadline between whole-sheet decodes might overshoot budget by `> 2s` on `40`-piece sets if `k` is large (`k >= 15`).
  - *Break signal*: Any `bench` run exceeds `time_limit_secs + 0.5s`.
  - *Pre-decided response*: Check `Instant::now() >= deadline` inside the inner per-piece loop of `decode_layout` and inside `squeeze_compact_strip`, guaranteeing abort latency `< 5 ms`.
- **Rollback**: If a metaheuristic perturbation introduces regressions, `Step 1` Fast Greedy Baseline + post-JSON-roundtrip `checker::validate_json_str` remains intact as a guaranteed-valid floor while `search.rs` heuristics are tuned.

=== FILE: phase-03-streaming-backend-server.md ===
---
phase: 3
title: "Local Streaming Backend Server (Axum HTTP + SSE)"
status: pending
priority: P1
effort: "3.5h"
dependencies: [1, 2]
---

# Phase 3: Local Streaming Backend Server (Axum HTTP + SSE)

## Goal

Expose `nesting-core` over a loopback-bound `axum` HTTP + Server-Sent Events (SSE) server (`127.0.0.1:3000`) providing instant exact checking, dataset browsing, cancellable live-streaming solve jobs, and cancellable batch benchmark jobs without starving async I/O.

## Requirements

- **Functional**:
  - `GET /api/health`: returns server version, logical CPU cores, solver worker count, and detected training file count in `data/ITHackathon/train`.
  - `GET /api/datasets` & `GET /api/datasets/{id}`: lists available official training files (with lightweight cached header stats: `L, W, piece_types, total_pieces_per_set`) and returns full `NestingInput` JSON for valid `{id}` matching `^set_\d{6}\.json$`.
  - `POST /api/check`: accepts `{ input: NestingInput, output: PlacementOutput }` and returns `CheckReport` JSON in `< 15 ms`.
  - `POST /api/solve/jobs`: accepts `{ input, time_limit_secs, seed?, locked_placements? }`, cancels any stale running job, spawns solver on dedicated `rayon::ThreadPool` via `tokio::task::spawn_blocking`, and returns `{ job_id }`.
  - `GET /api/solve/jobs/{id}/events`: SSE stream emitting initial snapshot + live `progress` events (throttled to immediate emit on `best_complete_sets` increase + `200 ms` heartbeat for iteration/elapsed telemetry) + terminal `completed` / `stopped` / `error` event.
  - `POST /api/solve/jobs/{id}/stop`: sets job `AtomicBool` cancellation flag and returns `{ job_id, status: "stopping" }`.
  - `POST /api/benchmark/jobs`, `GET /api/benchmark/jobs/{id}/events`, `POST /api/benchmark/jobs/{id}/stop`: runs batch evaluation across requested dataset slice (`limit`, `offset` or stratified stride, `per_file_time_limit_secs`), streaming per-file completion rows and final summary stats.
  - Serve static frontend production bundle from `web/dist` when present so a single binary command can run the entire studio during live demo.
- **Non-Functional**:
  - Bind strictly to `127.0.0.1:3000` (configurable via `NESTING_PORT`, defaulting to `3000`); cap JSON request body size at `10 MB`; dedicate `(num_cpus - 1).max(1)` threads to `rayon` so `tokio` SSE flushing and `/stop` endpoints respond in `< 20 ms` under 100% solver load.
  - Enforce strict path-traversal protection (`^set_\d{6}\.json$` regex/character check + `canonicalize` prefix assertion).

## Architecture & Data Flow

```text
Browser CAD Studio (127.0.0.1:5173 dev / 127.0.0.1:3000 prod)
   │
   ├─► POST /api/check ───────────────────────────► nesting_core::checker::validate() ──► CheckReport
   ├─► GET  /api/datasets/{id} ──► allowlist guard ► data/ITHackathon/train/set_XXXXXX.json
   ├─► POST /api/solve/jobs ─────► cancel prior job ─► spawn_blocking(dedicated Rayon pool)
   │                                                      │  ProgressSink -> broadcast::Sender
   ├─► GET  /api/solve/jobs/{id}/events (SSE) ◄───────────┘  (snapshot + live best_output + completed)
   └─► POST /api/solve/jobs/{id}/stop ───────────► AtomicBool::store(true) (< 20 ms stop latency)
```

## Files to Create / Modify

- Modify: `crates/nesting-server/Cargo.toml` (pin `axum = "0.8"`, `tokio = { version = "1", features = ["rt-multi-thread", "macros", "sync", "time", "fs", "signal"] }`, `tokio-stream = { version = "0.1", features = ["sync"] }`, `tower-http = { version = "0.6", features = ["cors", "fs", "limit"] }`, `uuid = { version = "1", features = ["v4", "serde"] }`, `serde`, `serde_json`, `rayon`)
- Modify: `crates/nesting-server/src/main.rs`
- Create: `crates/nesting-server/src/state.rs`
- Create: `crates/nesting-server/src/routes/mod.rs`
- Create: `crates/nesting-server/src/routes/datasets.rs`
- Create: `crates/nesting-server/src/routes/check.rs`
- Create: `crates/nesting-server/src/routes/solve.rs`
- Create: `crates/nesting-server/src/routes/benchmark.rs`
- Create: `crates/nesting-server/tests/api_integration_test.rs`

## Tasks & Steps

- [ ] Implement `crates/nesting-server/src/state.rs`:
  - `AppState` holding `dataset_dir: PathBuf`, dedicated `solver_pool: Arc<rayon::ThreadPool>` (`(num_cpus - 1).max(1)` threads), `active_job_cancel: Arc<Mutex<Option<Arc<AtomicBool>>>>` (guaranteeing at most one heavy CPU solve or benchmark runs at once), and bounded in-memory `jobs: Arc<RwLock<HashMap<Uuid, JobRecord>>>` (retaining last 32 jobs with latest snapshot + `broadcast::Sender` so late SSE subscribers never miss fast `< 50 ms` completions!).
- [ ] Implement `crates/nesting-server/src/routes/datasets.rs`:
  - `GET /api/health` and `GET /api/datasets` (lazy-cached metadata index over `data/ITHackathon/train`, returning empty array gracefully with `dataset_available: false` if directory is absent).
  - `GET /api/datasets/{id}` validating `id` is exact ASCII `set_XXXXXX.json` (`14` chars, digits at `4..10`) and `canonical_file.starts_with(&canonical_train_dir)` before returning `NestingInput`.
- [ ] Implement `crates/nesting-server/src/routes/check.rs` (`POST /api/check`) returning HTTP `200` with `CheckReport` (or HTTP `400` on malformed JSON / NaN / oversized arrays).
- [ ] Implement `crates/nesting-server/src/routes/solve.rs`:
  - `POST /api/solve/jobs`: validates `time_limit_secs` clamped to `1.0..=118.0`, cancels any prior running job, creates `JobRecord` with initial snapshot, runs `solver_pool.install(|| solver::solve(...))` inside `tokio::task::spawn_blocking`, stores latest `SolveProgress` snapshot, and broadcasts SSE events.
  - `GET /api/solve/jobs/{id}/events`: immediately yields current job snapshot event (solving the race condition where solver finishes before browser `EventSource` connects!), then streams `BroadcastStream` updates until terminal state (`completed` / `stopped` / `error`).
  - `POST /api/solve/jobs/{id}/stop`: flips `cancel_flag` to `true`.
- [ ] Implement `crates/nesting-server/src/routes/benchmark.rs`:
  - `POST /api/benchmark/jobs`, `GET /api/benchmark/jobs/{id}/events`, `POST /api/benchmark/jobs/{id}/stop` reusing the same single-active-CPU-job mutex and snapshot-first SSE pattern, emitting `file_done` events (`file_id`, `complete_sets`, `theoretical_ub`, `utilization_pct`, `waste_area_mm2`, `min_clearance_mm`, `elapsed_ms`, `is_valid`) and final `summary` event.
- [ ] Wire router in `crates/nesting-server/src/main.rs` with `DefaultBodyLimit::max(10 * 1024 * 1024)`, loopback CORS (`http://localhost:5173`, `http://127.0.0.1:5173`), optional `ServeDir::new("web/dist")` fallback, and clean `ctrl_c` graceful shutdown cancelling any active solver thread.
- [ ] Write `crates/nesting-server/tests/api_integration_test.rs` exercising `/api/health`, `/api/datasets/..%2FCargo.toml` rejection (`400`/`404`), `/api/check`, `/api/solve/jobs` -> SSE stream receiving `completed` with valid `CheckReport`, and `/api/solve/jobs/{id}/stop` cancelling a `30s` job in `< 250 ms` while returning a valid complete-set layout.

## Verification

- Run server API integration test suite (in-process router / ephemeral loopback port, leaving zero background processes behind):
  ```powershell
  cargo test -p nesting-server --release -- --nocapture
  ```
  Expected: all integration tests pass (`health`, path-traversal block, `check`, SSE snapshot/completion race-free delivery, and `< 250 ms` `/stop` cancellation with valid complete-set result).
- Build workspace release binaries:
  ```powershell
  cargo build --workspace --release
  ```
  Expected: `target/release/nesting-cli.exe` and `target/release/nesting-server.exe` compile with `0` errors.

## Risk Assessment & Rollback

- **Load-bearing assumption 1**: Fast solves (e.g., reaching `n == n_ub` in `25 ms`) could complete between `POST /api/solve/jobs` response and the browser opening `new EventSource('/api/solve/jobs/{id}/events')`.
  - *Break signal*: Frontend spinner hangs forever on fast inputs because `broadcast::Sender` already sent `completed` before `subscribe()`.
  - *Pre-decided response*: Built directly into `JobRecord`: store `latest_progress` + `terminal_result` under `RwLock` and emit the stored snapshot as the **first** SSE message upon connection; if already terminal, close stream cleanly right after emitting `completed`.
- **Load-bearing assumption 2**: Stale `nesting-server.exe` left running on port `3000` blocks subsequent runs.
  - *Break signal*: `AddrInUse` error on `127.0.0.1:3000`.
  - *Pre-decided response*: Integration tests bind `127.0.0.1:0` (OS-assigned ephemeral port), while `nesting-server` logs the exact owning port diagnostic on bind error and `scripts/start-studio.ps1` (Phase 6) inspects `Get-NetTCPConnection -LocalPort 3000` before startup.
- **Rollback**: `nesting-server` is a thin transport adapter over `nesting-core`; reverting any route change leaves `nesting-core` and `nesting-cli` untouched.

=== FILE: phase-04-cad-nesting-studio-frontend.md ===
---
phase: 4
title: "CAD Nesting Studio — Live Solver, Vector Checker & Interactive Editor"
status: pending
priority: P1
effort: "6.5h"
dependencies: [1, 3]
---

# Phase 4: CAD Nesting Studio — Live Solver, Vector Checker & Interactive Editor

## Goal

Build the React + TypeScript + Vite + Tailwind CSS **CAD Nesting Studio** (`web/`) delivering live SSE auto-solving (`5s / 30s / 115s`), real-time SVG vector checker visualization (`ε = 1e-6 mm`), and a reflection-proof `+Y`-up interactive CAD editor with drag, continuous `0°..360°` rotation, piece/set locking, and human-in-the-loop "Solve / Compact Remaining".

## Requirements

- **Functional**:
  - **Coordinate & Winding Fidelity (`+Y`-up math <-> SVG `+Y`-down)**:
    - Store all placed pieces in canonical math state: `{ uid, set_id, piece_id, tx, ty, theta_rad, locked }` relative to immutable `NestingInput` piece definitions (`vertices` or `radius`). Reconstruct output vertices strictly via `Q_i = [tx + cos(θ)*Px - sin(θ)*Py, ty + sin(θ)*Px + cos(θ)*Py]` (`det = +1` always — mirroring/reflection is structurally impossible!).
    - Render sheet `[0, L] x [0, W]` and piece geometry inside an SVG world group `<g transform="translate(0, W) scale(1, -1)">` so `(0, 0)` is bottom-left, `+x` right, `+y` up, and `+θ` rotates CCW visually on screen; render upright piece IDs, lock badges, and measurement pills in a synchronized unflipped HUD overlay at `(x_math, W - y_math)`.
  - **Real-Time Auto-Solver Panel**:
    - Load any official training set (`set_000000..set_000999`) or drag-and-drop custom `input.json` + `placements.json`.
    - Preset runtime budgets (`Fast 5s`, `Balanced 30s`, `Max 115s`) + custom `1..118s` input, live SSE telemetry (`n` complete sets vs `n_ub`, `WA` mm², `Utilization %`, `Min Clearance mm`, `Elapsed s`), instant `Stop` button, and 12-decimal `Export placements.json`.
  - **Built-in Exact IEEE-754 Vector Checker Overlay**:
    - Run instant client-side TypeScript exact checker (`exactChecker.ts`, mirroring `nesting-core::checker` `ε = 1e-6 mm`, Kabsch `det = +1`, true circles, concave containment) at 60fps during interactive drag/rotate, backed by authoritative `POST /api/check` verification on import, drop, solver completion, and export.
    - Highlight all 4 violation types directly on the SVG canvas: (1) red pulsing outline on out-of-bounds pieces, (2) magenta warning halo on rigid-fit errors from imported external JSON, (3) amber incomplete-set banner & missing-piece chips in the Set Matrix, and (4) glowing red witness caliper segment + distance pill (`0.684 mm < 1.000 mm`) connecting `witness_a` and `witness_b` for every `< 1 mm` clearance violation.
  - **Interactive Semi-Automatic CAD Editor**:
    - Wheel zoom-to-cursor, middle-click / Space+drag pan, fit-to-sheet reset, subtle `100 mm` / `500 mm` ruler grid.
    - Drag-and-drop piece translation (with optional Shift-key snap to sheet boundaries `[0.002, L-0.002] x [0.002, W-0.002]`), continuous `0°..360°` circular rotation handle + numeric degree input (`0°..360°`) + quick `+90° / 180°` buttons, Undo (`Ctrl+Z`), lock/unlock individual piece or entire `set_id`, `"Add Complete Set"` staging helper, and **"Solve / Compact Remaining"** sending locked pieces to `POST /api/solve/jobs`.
- **Non-Functional**:
  - Smooth 60fps canvas interaction up to `250` placed pieces (using AABB broad-phase in `exactChecker.ts` so full re-check takes `< 2 ms`).
  - Industrial dark-slate CAD aesthetic with distinct colorblind-safe HSL palette per `set_id` and crisp monospace numeric readouts (`tabular-nums`).

## Architecture & Data Flow

```text
Input JSON / Official Dataset ──► useStudioStore (NestingInput + CanonicalPlacement[] + Provenance)
                                     │
         ┌───────────────────────────┼────────────────────────────────────────┐
         ▼                           ▼                                        ▼
  Interactive SVG Canvas      Client Exact Checker (60fps)           Axum SSE Backend (:3000)
  • screenToMath(px, py)      • Kabsch det=+1 on external JSON       • POST /api/solve/jobs
    updates (tx, ty, θ)       • Sheet bounds + 1mm exact witness       (with locked_placements)
  • Lock piece / Lock set     • Complete-set inventory matrix        • SSE best_output -> Kabsch
                              • Verified by POST /api/check on drop    recover (tx,ty,θ) -> Store
```

## Files to Create / Modify

- Create: `web/package.json`
- Create: `web/tsconfig.json`
- Create: `web/vite.config.ts`
- Create: `web/index.html`
- Create: `web/src/index.css`
- Create: `web/src/types/nesting.ts`
- Create: `web/src/geometry/transform.ts`
- Create: `web/src/geometry/exactChecker.ts`
- Create: `web/src/geometry/__tests__/exactChecker.parity.test.ts`
- Create: `web/src/api/client.ts`
- Create: `web/src/state/useStudioStore.ts`
- Create: `web/src/components/SolverToolbar.tsx`
- Create: `web/src/components/CanvasStage.tsx`
- Create: `web/src/components/InspectorSidebar.tsx`
- Create: `web/src/App.tsx`
- Create: `web/src/main.tsx`

## Tasks & Steps

- [ ] Scaffold `web/` using `pnpm` with `react`, `react-dom`, `typescript`, `vite`, `@vitejs/plugin-react`, `tailwindcss`, `@tailwindcss/vite`, `lucide-react`, and `vitest`. Configure `web/vite.config.ts` on deterministic port `5173` (`strictPort: true`) proxying `/api` to `http://127.0.0.1:3000`.
- [ ] Implement `web/src/types/nesting.ts` and `web/src/geometry/transform.ts`:
  - `recoverCanonicalTransform(pieceSpec, placedPiece)`: uses the exact Kabsch complex cross-covariance `(C, S)` to recover `(tx, ty, theta_rad)` and `rigidErrorMm` when importing external or solver `placements.json` (preserving raw external vertices if `rigidErrorMm > 1e-6` so the canvas still highlights rigid-fit violations on corrupted external files!).
  - `reconstructPlacement(pieceSpec, canonical)` and `exportPlacementsJson(placements)` formatting every coordinate with `.toFixed(12)` (normalizing `-0.000000000000`).
  - `screenToMath(clientX, clientY, svgRect, viewBox, W)` and `computeDragRotationRad(centerMath, pointerMath)` ensuring CCW drag increases `theta_rad` in `[0, 2π)` without inversion.
- [ ] Implement `web/src/geometry/exactChecker.ts` mirroring every check of `nesting-core::checker` (`EPS = 1e-6`, complete-set check, Kabsch `det = +1` check, `Q_hat` sheet containment, analytical circle-circle / polygon-circle / polygon-polygon solid distances + `[x, y]` witness points).
- [ ] Write `web/src/geometry/__tests__/exactChecker.parity.test.ts` testing chiral `L`-shape rotation/drag round-trip (proving zero mirroring under `+Y`-up <-> SVG transform), reflected external JSON rejection, `< 1 mm` circle-polygon and concave-pocket witness coordinates, and partial-set detection.
- [ ] Implement `web/src/api/client.ts` and `web/src/state/useStudioStore.ts` managing navigation tabs (`Studio` | `Benchmark & Analytics`), Compliance Drawer toggle, active SSE `EventSource` cleanup on unmount/re-run, undo history (`max 50` snapshots), piece/set locking, and layout provenance (`"Auto-Solver"` | `"Human-in-the-Loop Override"` | `"Imported JSON"`).
- [ ] Implement `web/src/components/CanvasStage.tsx`:
  - Sheet boundary `[0, L] x [0, W]` with `mm` rulers, zoom/pan viewport state, `<g transform="translate(0, W) scale(1, -1)">` piece polygons & true `<circle>` elements colored by `set_id`, lock pattern indicator, selection bounding ring + continuous `0°..360°` rotation handle, and upright HUD overlay rendering piece labels + glowing red witness caliper lines for `< 1 mm` violations.
- [ ] Implement `web/src/components/SolverToolbar.tsx` and `web/src/components/InspectorSidebar.tsx`:
  - Toolbar: Dataset dropdown + search (`set_000000..set_000999`), Import `input.json`/`placements.json`, budget selector (`Fast 5s`, `Balanced 30s`, `Max 115s`), `Auto-Solve`, `Solve / Compact Remaining` (enabled whenever `>= 1` piece/set is locked), `Stop`, `Export placements.json`, and live metric cards (`Complete Sets n`, `Waste Area WA`, `Utilization %`, `Min Gap mm`, `Checker PASS/FAIL`).
  - Sidebar: Selected piece precise inputs (`X mm`, `Y mm`, `Angle 0°..360°`, `+90°`, `180°`, `Lock Piece`, `Lock Entire Set #k`), Complete-Set Inventory table, and clickable Violation Inspector that pans/zooms the SVG viewport directly to any selected violation witness!

## Verification

- Install frontend dependencies, run TypeScript typecheck, Vitest parity tests, and production bundle build:
  ```powershell
  pnpm --dir web install
  pnpm --dir web exec tsc --noEmit
  pnpm --dir web test -- --run
  pnpm --dir web build
  ```
  Expected: `tsc` exits `0`, all Vitest geometry/checker/transform tests pass (`0 failed`), and `web/dist/` builds cleanly.

## Risk Assessment & Rollback

- **Load-bearing assumption 1**: Browser mouse-drag rotation in SVG with `scale(1, -1)` can easily invert delta angle sign if computed in raw screen `dy` instead of converted math coordinates.
  - *Break signal*: Dragging the rotation handle counter-clockwise on screen rotates the piece clockwise or jumps at `±π`.
  - *Pre-decided response*: Compute pointer angle exclusively in math space after `screenToMath()` (`Math.atan2(pMath.y - center.y, pMath.x - center.x)` normalized to `[0, 2π)`), verified by deterministic unit test in `exactChecker.parity.test.ts`.
- **Load-bearing assumption 2**: Authoritative Rust `POST /api/check` and client `exactChecker.ts` could disagree at `1.0 - 1e-6 mm` boundary due to missing `Q_hat` reconstruction on the client.
  - *Break signal*: Canvas shows `PASS` while `Export placements.json` / `POST /api/check` reports `FAIL`.
  - *Pre-decided response*: Both client `exactChecker.ts` and Rust `checker.rs` compute `Q_hat` identically in IEEE-754 double precision (`number` === `f64`), AND export button runs/displays authoritative `POST /api/check` status whenever backend is connected.
- **Rollback**: If continuous SVG drag performance degrades on extreme vertex counts (`40 * 10 = 400` pieces), throttle `exactChecker.ts` during active pointer-move to `requestAnimationFrame` (`16 ms`) while running unconditionally on `pointerup`.

=== FILE: phase-05-batch-benchmark-and-analytics.md ===
---
phase: 5
title: "Batch Benchmark Runner UI & 1,000-File Dataset Analytics"
status: pending
priority: P2
effort: "2.5h"
dependencies: [3, 4]
---

# Phase 5: Batch Benchmark Runner UI & 1,000-File Dataset Analytics

## Goal

Add the **Batch Benchmark Runner & Dataset Analytics** workspace tab to `web/`, enabling live evaluation and visual analysis across the 1,000 official training files (`train/set_000000.json`..`set_000999.json`) with one-click drill-down into the CAD Studio and exportable CSV/JSON reports.

## Requirements

- **Functional**:
  - **Dataset Corpus Overview**: display summary distributions across the 1,000 official training files (`GET /api/datasets` enriched with `L, W, piece_types, total_pieces_per_set, set_area_mm2, theoretical_max_sets`), visualizing piece-per-set distribution (`9..40`) and theoretical capacity `n_ub` histogram via pure lightweight SVG charts (zero heavy chart-library bloat).
  - **Interactive Batch Benchmark Runner**:
    - Preset evaluation scopes: `Quick Smoke (20 files)`, `Stratified Sample (100 files — every 10th file set_000000..set_000990)`, `Full Corpus (1,000 files)`, or custom range + configurable per-file time budget (`1s`, `3s`, `5s`, `15s`, `30s`).
    - Stream live progress via `/api/benchmark/jobs/{id}/events` SSE: progress bar, ETA, **Zero-Violation Safety Counter (`Valid: K / K | Invalid: 0`)**, aggregate total `n` placed vs total `n_ub`, mean/median/p90 utilization %, mean/max runtime ms, and `Stop Batch` control.
    - Pure-SVG Utilization Histogram (`0–100%` bins) & Piece-Count vs Utilization Scatter Plot updating live as files complete.
    - Sortable results table (sort by lowest utilization, highest `n_ub - n` gap, piece count, or runtime) with **"Open in CAD Studio"** action that loads that exact `set_XXXXXX.json` and its solved layout directly into the CAD editor for visual inspection or human-in-the-loop refinement.
    - One-click `Export CSV` and `Export Summary JSON` for `01 - Hồ sơ đăng ký` Section B5.
- **Non-Functional**:
  - Rendering 1,000 benchmark rows must remain responsive (`< 16 ms` sort/filter, clean tabular layout, zero memory leak across repeated runs).

## Architecture & Data Flow

```text
GET /api/datasets (cached 1,000-file corpus index: piece counts, A_set, n_ub)
   │
   ▼
BenchmarkPanel.tsx
   ├─► Corpus Analytics Cards & SVG Histograms (instant on load)
   ├─► POST /api/benchmark/jobs { mode: "first"|"stratified", limit, time_limit_secs }
   ├─► GET  /api/benchmark/jobs/{id}/events (SSE) ──► appends FileBenchRow + updates KPIs/charts
   ├─► Click "Open in CAD Studio" ──► GET /api/datasets/{id} + load solved placements into Studio tab
   └─► Export CSV / JSON (client Blob download)
```

## Files to Create / Modify

- Modify: `crates/nesting-server/src/routes/datasets.rs` (include cached `set_area_mm2` and `theoretical_ub` in `GET /api/datasets` summary items)
- Modify: `crates/nesting-server/src/routes/benchmark.rs` (support `stride` parameter for stratified 100-file sampling across `000000..000999` and optionally cache last solved `PlacementOutput` per row in active benchmark job for instant `"Open in CAD Studio"` drill-down via `GET /api/benchmark/jobs/{id}/results/{file_id}`)
- Modify: `web/src/types/nesting.ts`
- Modify: `web/src/api/client.ts`
- Create: `web/src/components/BenchmarkPanel.tsx`
- Modify: `web/src/App.tsx` (mount `BenchmarkPanel` under `Benchmark & Analytics` navigation tab)

## Tasks & Steps

- [ ] Enrich `GET /api/datasets` in `crates/nesting-server/src/routes/datasets.rs` to compute and cache `{ id, L, W, piece_type_count, total_pieces_per_set, max_vertices, has_circles, set_area_mm2, theoretical_ub }` once on first request (`1,000` tiny JSON files parse in `< 120 ms` total in Rust release mode).
- [ ] Extend `crates/nesting-server/src/routes/benchmark.rs` with `stride: usize` (`stride = 10, limit = 100` covers `set_000000, set_000010, ..., set_000990` evenly across the whole dataset!) and `GET /api/benchmark/jobs/{id}/results/{file_id}` returning the solved `PlacementOutput` for instant studio inspection.
- [ ] Build `web/src/components/BenchmarkPanel.tsx`:
  - Corpus Analytics header showing 1,000-file summary metrics (`Piece Types min..max`, `Pieces/Set min..max`, `Vertices min..max`, `Mean Theoretical n_ub`) and SVG distribution bars.
  - Batch Runner controls (`Quick 20`, `Stratified 100`, `Full 1000`, time-per-file selector, `Start Benchmark`, `Stop`, `Export CSV`, `Export JSON`).
  - Live KPI strip (`Files Completed`, `Checker Pass Rate 100%`, `Mean Utilization %`, `Median Utilization %`, `Total Complete Sets Placed`, `Mean Solve Time ms`) + SVG Utilization Histogram & Scatter Plot.
  - Sortable table with click-to-open in CAD Studio (`onOpenInStudio(fileId, placements)`).
- [ ] Connect tab switching and `onOpenInStudio` handler in `web/src/App.tsx` and add component render/stats aggregation tests.

## Verification

- Run backend + frontend tests and production build:
  ```powershell
  cargo test -p nesting-server --release
  pnpm --dir web exec tsc --noEmit
  pnpm --dir web test -- --run
  pnpm --dir web build
  ```
  Expected: all Rust and Vitest suites pass (`0` errors), and `web/dist` bundles cleanly.

## Risk Assessment & Rollback

- **Load-bearing assumption 1**: Storing `PlacementOutput` in memory for all `1,000` benchmark files simultaneously could consume excessive RAM? Let's size it: `1,000` files × `~120` placed pieces × `~40` vertices × `16 bytes` ≈ `76 MB` total in Rust — completely safe on modern machines, and keeping only the latest benchmark job in `AppState` bounds memory strictly `< 90 MB`.
  - *Break signal*: Memory exceeds `250 MB` on repeated benchmark runs.
  - *Pre-decided response*: Evict previous benchmark job payloads whenever a new benchmark job starts (`AppState` keeps at most `1` retained benchmark result map).
- **Rollback**: Benchmark tab is modularly isolated in `BenchmarkPanel.tsx` and `/api/benchmark/*`; any issue can fall back to `nesting-cli bench` JSON upload without affecting the core CAD Studio or solver.

=== FILE: phase-06-compliance-verification-and-delivery.md ===
---
phase: 6
title: "Responsible AI Drawer, Full-Corpus Verification & Submission Package"
status: pending
priority: P1
effort: "2.5h"
dependencies: [2, 4, 5]
---

# Phase 6: Responsible AI Drawer, Full-Corpus Verification & Submission Package

## Goal

Complete the 10-point **Responsible AI & Compliance** rubric surface (Điều 10, 11, 15, 22), execute full end-to-end verification and official dataset benchmarking, and produce polished competition deliverables (`README.md`, `THIRD_PARTY_LICENSES.md`, `scripts/start-studio.ps1`, and Section B3/B5 registration metrics).

## Requirements

- **Functional**:
  - **Automated OSS License Inventory (Điều 22)**: script `scripts/generate-licenses.ps1` extracts exact dependency names, versions, licenses, and authors/repositories from `cargo metadata --format-version 1` and `pnpm --dir web licenses list --json`, generating `web/src/generated/oss-licenses.json` and `THIRD_PARTY_LICENSES.md`.
  - **Responsible AI & Compliance Drawer in Web Studio (`ComplianceDrawer.tsx`)**:
    - *Điều 10.3 — Algorithmic Transparency & Human-in-the-Loop Oversight*: displays active layout provenance badge (`Auto-Solver` vs `Human-Edited Hybrid` vs `Imported`), active deterministic PRNG seed, safety margins (`g_safe = 1.005 mm`, `δ_sheet = 0.002 mm`, checker `ε = 1e-6 mm`), live exact-checker audit receipt, and chronological human-override log (piece locks, manual moves/rotations, manual stop overrides).
    - *Điều 11 — Privacy, Zero-PII & Data Minimization*: documents and verifies local-only geometric processing (`127.0.0.1` loopback, zero external network calls, zero cookies/analytics/telemetry, strict `Content-Security-Policy` enforced in `web/index.html` and `nesting-server` response headers).
    - *Điều 22 — Third-Party Open-Source Attribution*: searchable in-app license table over `oss-licenses.json` verifying permissive MIT/Apache-2.0/BSD/ISC compliance.
  - **Deterministic One-Command Demo Launcher (`scripts/start-studio.ps1`)**: checks `127.0.0.1:3000` (and `5173` in `--Dev` mode) via `Get-NetTCPConnection`, cleanly stops only stale owned `nesting-server` processes or reports port owner, builds `web/dist` + release binaries, serves the unified studio at `http://127.0.0.1:3000`, and cleans up child processes on exit.
  - **Submission Documentation (Điều 12 & Hồ sơ 01)**:
    - `README.md`: architecture diagram, mathematical correctness & anti-cheat guarantees, quickstart commands (`solve`, `check`, `bench`, Web Studio), Final Round extension architecture (Điều 9), Responsible AI & OSS summary.
    - `docs/registration-b3-b5-metrics.md`: ready-to-paste technical architecture narrative (Section B3) and verified benchmark table on the official `ITHackathon` training dataset (Section B5).
- **Non-Functional**:
  - 100% pass rate (`0` invalid outputs, `0` timeouts) across the stratified 100-file and full 1,000-file offline benchmark audits.

## Architecture & Data Flow

```text
cargo metadata + pnpm licenses ──► scripts/generate-licenses.ps1
                                      ├─► THIRD_PARTY_LICENSES.md
                                      └─► web/src/generated/oss-licenses.json ──► ComplianceDrawer.tsx

nesting-cli bench (official train/set_000000..000999)
   └─► reports/prelim-benchmark-summary.json ──► docs/registration-b3-b5-metrics.md + README.md
```

## Files to Create / Modify

- Create: `scripts/generate-licenses.ps1`
- Create: `scripts/start-studio.ps1`
- Create: `web/src/generated/oss-licenses.json`
- Create: `web/src/components/ComplianceDrawer.tsx`
- Modify: `web/index.html` (add strict `Content-Security-Policy` meta tag: `default-src 'self'; connect-src 'self' http://127.0.0.1:3000; style-src 'self' 'unsafe-inline'; img-src 'self' data:`)
- Modify: `crates/nesting-server/src/main.rs` (attach `Content-Security-Policy` and `X-Content-Type-Options: nosniff` headers on static responses)
- Modify: `web/src/App.tsx` (wire header provenance badge + `Responsible AI & Compliance` drawer trigger)
- Create: `THIRD_PARTY_LICENSES.md`
- Create: `docs/registration-b3-b5-metrics.md`
- Create: `README.md`

## Tasks & Steps

- [ ] Write and execute `scripts/generate-licenses.ps1` producing `THIRD_PARTY_LICENSES.md` and `web/src/generated/oss-licenses.json`; verify zero GPL/AGPL copyleft conflicts or undocumented packages.
- [ ] Implement `web/src/components/ComplianceDrawer.tsx` surfacing the three competition compliance pillars (Điều 10.3 Transparency & Human Oversight log, Điều 11 Zero-PII & Local-Only CSP verification, Điều 22 Searchable OSS Attribution) and wire the persistent Provenance + Checker Status pill in `web/src/App.tsx`.
- [ ] Add strict local `Content-Security-Policy` headers in `web/index.html` and `crates/nesting-server/src/main.rs` guaranteeing zero accidental external network requests from the browser UI.
- [ ] Write `scripts/start-studio.ps1` implementing process/port hygiene on Windows (`Get-NetTCPConnection -LocalPort 3000 -ErrorAction SilentlyContinue`, `try / finally` process termination so no orphan `nesting-server.exe` remains after Ctrl+C).
- [ ] Run full offline benchmark verification across the official training dataset (`100`-file stratified benchmark at `3s`/file + full `1,000`-file sweep at `1s`/file via `nesting-cli bench`) and record exact verified numbers (100% checker pass rate, total `n`, mean/median/p90 utilization %, runtime stats) into `docs/registration-b3-b5-metrics.md` and `README.md`.
- [ ] Write comprehensive `README.md` covering prerequisites, 1-command dataset fetch, CLI `solve`/`check`/`bench` usage, 1-command Web CAD Nesting Studio launch, IEEE-754 precision guarantees, Final Round (Điều 9) extension design, and Responsible AI / OSS compliance.

## Verification

- Generate and verify OSS license artifacts:
  ```powershell
  pwsh -NoProfile -File scripts/generate-licenses.ps1
  Test-Path THIRD_PARTY_LICENSES.md, web/src/generated/oss-licenses.json
  ```
  Expected: both `Test-Path` checks return `True` with non-empty Cargo + npm dependency inventories.
- Run full workspace test suite, anti-cheat zero-network dependency audit, and production frontend build:
  ```powershell
  cargo test --workspace --release
  pnpm --dir web exec tsc --noEmit
  pnpm --dir web test -- --run
  pnpm --dir web build
  cargo build --workspace --release
  ```
  Expected: every Rust test, TypeScript check, Vitest suite, Vite build, and Cargo release build exits `0`.
- Run official corpus benchmark audit proving `0` invalid layouts across all `1,000` training files:
  ```powershell
  cargo run --release -p nesting-cli -- bench --dataset-dir data/ITHackathon/train --limit 1000 --time-limit-secs 1 --report-out reports/full-1000-audit.json --csv-out reports/full-1000-audit.csv
  ```
  Expected: `1000/1000 valid (0 invalid, 0 timeouts)`, exiting `0`.
- Smoke-test unified single-server production studio delivery (`nesting-server` serving `web/dist` + `/api/health`) with clean teardown:
  ```powershell
  $proc = Start-Process -FilePath "target/release/nesting-server.exe" -PassThru -WindowStyle Hidden
  try {
    Start-Sleep -Seconds 2
    $health = Invoke-RestMethod -Uri "http://127.0.0.1:3000/api/health"
    $index = Invoke-WebRequest -Uri "http://127.0.0.1:3000/" -UseBasicParsing
    if ($health.status -ne "ok" -or $index.StatusCode -ne 200) { throw "Smoke check failed" }
    Write-Output "Studio smoke check PASSED: datasets=$($health.dataset_count)"
  } finally {
    if ($proc -and -not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
  }
  ```
  Expected: prints `Studio smoke check PASSED: datasets=1000` and leaves zero orphaned `nesting-server.exe` processes.

## Risk Assessment & Rollback

- **Load-bearing assumption 1**: Full `1,000`-file verification sweep at `1s`/file takes `~16–18 minutes` wall-clock time (`1000 * 1s`, faster when `n == n_ub` early-exits!).
  - *Break signal*: Tight deadline window leaves `< 20 minutes` for final doc update.
  - *Pre-decided response*: Run the `100`-file stratified benchmark (`~3–5 minutes` at `2–3s`/file) first to populate `docs/registration-b3-b5-metrics.md` immediately, then run the `1,000`-file `0.5s–1.0s` correctness sweep to lock in the `1000/1000` zero-violation proof.
- **Load-bearing assumption 2**: `pnpm licenses list --json` output shape varies slightly across `pnpm 10.x` minor versions.
  - *Break signal*: `scripts/generate-licenses.ps1` fails parsing grouped license keys.
  - *Pre-decided response*: Parse `web/package.json` + resolved `node_modules/*/package.json` as deterministic fallback inside `generate-licenses.ps1` so license extraction never blocks delivery.
- **Rollback**: Compliance Drawer and documentation files have zero coupling to `nesting-core` solver math; any UI polish revert leaves the verified `nesting-cli` and `/api/*` endpoints 100% operational.
