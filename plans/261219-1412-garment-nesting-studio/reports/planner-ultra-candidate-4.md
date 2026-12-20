# Anonymized Plan — Candidate C

=== FILE: plan.md ===
---
title: "IT Hackathon 2026 — 2D Garment Pattern Nesting CAD Studio & Native Rust Solver"
description: "Full-stack React/TypeScript CAD Nesting Studio, local Rust HTTP/SSE server, and zero-network Offline CLI for 2D irregular garment marker making under exact IEEE-754 (1e-6 mm) geometric verification."
status: pending
priority: P1
effort: 16.5h
branch: main
tags: [feature, backend, frontend, api, critical]
blockedBy: []
blocks: []
created: 2026-12-19
---

# IT Hackathon 2026 — 2D Garment Pattern Nesting Implementation Plan

## Overview

Full-stack CAD Nesting Studio (`web/`), local streaming server (`crates/nesting-server`), and standalone zero-network evaluator (`crates/nesting-cli`) sharing one deterministic computational-geometry engine (`crates/nesting-core`) to maximize complete garment sets `n` (`WA = L*W - n*A_set`) within the 120s hard timeout before the `2026-12-20 23:59 GMT+7` Preliminary Round deadline.

## Scope Challenge

- **Existing code**: Empty workspace (`F:\Nam\UIT\IU Hackathon 2026`); `rustc 1.91.1`, `cargo 1.91.1`, `node v26.7.0`, `pnpm 10.33.2` verified.
- **Requested scope**: Rust core solver + local HTTP/SSE backend + zero-network Offline CLI + React/TS/Vite/Tailwind CAD Studio (Auto-Solver presets, Exact `1e-6 mm` Vector Checker SVG overlays, Semi-Auto `+Y`-up CAD Editor with drag/rotate/lock/compact, 1000-file Batch Benchmark & Analytics, Responsible AI & Compliance Drawer, `README.md` & B3/B5 stats).
- **Complexity**: 3 Rust crates + 1 Vite SPA across 6 vertical-slice phases; justified so a 100% valid offline competition binary ships in Phase 2 (`7h`) and a live Web Studio ships in Phase 3 (`10h`), with zero unrequested bloat (no auth, cloud DB, Docker, or plugin registries).
- **Selected mode**: `HOLD SCOPE` (100% requested scope delivered).

## Extension Trace (Final Round Inheritance — Điều 9)

- **Credible Final Round Variant**: Fabric defect/forbidden zones on the `L x W` sheet + per-piece warp grainline angle restrictions (`0°/180° ± Δθ`).
- **Stable Contracts**: Output schema (`{set_id, piece_id, vertices | center}`), `SO(2)` rigid-fit `Q_hat`, narrowphase solid-distance primitives, `SpatialSheet` static-obstacle index, SSE progress protocol, and `+Y`-up `mathToSvg` projection.
- **Changing Pieces**: `#[serde(default)]` optional `defects` / `grainline` fields in `nesting-core::model`, defect/angle assertions in `checker`, seeding defects into `SpatialSheet` + filtering `OrientationCache::candidate_angles(&PieceDef)`, and SVG hatched defect rendering in `web/`.
- **Proof Without Speculative Bloat**: Phase 2 builds `SpatialObstacle { margin_mm }` (used now by locked HITL pieces) and per-piece `candidate_angles(&PieceDef)` (used now for circles vs polygons), verified by `cargo test -p nesting-core solver::tests::test_locked_obstacle_and_per_piece_angle_seam`.

## Phases

| Phase | Name | Effort | Dependencies | Status |
|-------|------|--------|--------------|--------|
| 1 | [Rust Workspace, Exact IEEE-754 Checker & Geometry Primitives](./phase-01-core-geometry-and-exact-checker.md) | 3h | None | Pending |
| 2 | [Anytime Multi-Set Nesting Solver & Zero-Network Offline CLI](./phase-02-anytime-solver-and-offline-cli.md) | 4h | Phase 1 | Pending |
| 3 | [Local Rust HTTP/SSE Server & Live Auto-Solver Web Studio](./phase-03-streaming-server-and-live-solver-studio.md) | 3h | Phase 2 | Pending |
| 4 | [Interactive Semi-Automatic CAD Editor & Visual Vector Checker](./phase-04-vector-checker-and-interactive-cad-editor.md) | 3h | Phase 3 | Pending |
| 5 | [Batch Benchmark Runner & 1000-File Dataset Analytics](./phase-05-batch-benchmark-and-dataset-analytics.md) | 2h | Phase 4 | Pending |
| 6 | [Responsible AI Drawer, OSS Compliance & Competition Packaging](./phase-06-responsible-ai-compliance-and-delivery.md) | 1.5h | Phase 4, 5 | Pending |

## Acceptance Criteria

- `nesting-cli` solves single & batch inputs offline (zero network crates in `cargo tree -p nesting-cli`), completes `< 115s` (`< 120s` hard limit), formats coordinates to 12 decimals, and achieves 100% Exact Checker (`ε = 1e-6 mm`) pass rate.
- Web CAD Studio streams live best complete-set layouts over SSE, highlights all 4 geometric violation classes on the `+Y`-up SVG canvas, supports `SO(2)`-exact drag/`0°..360°` rotation/lock/"Compact Remaining", benchmarks `train/set_000000..000999.json`, and exposes the Điều 10/11/15/22 Compliance Drawer.

## Key Dependencies

- Rust `1.91.1` (`serde`, `serde_json`, `rayon`, `clap`, `axum`, `tokio`, `tower-http`)
- Node `v26.7.0` / `pnpm 10.33.2` (React 19, TypeScript 5, Vite 6, Tailwind CSS 4, Vitest)
- Official training dataset `https://github.com/miqua2308/ITHackathon.git` cloned locally to `data/ITHackathon/`

=== FILE: phase-01-core-geometry-and-exact-checker.md ===
---
phase: 1
title: "Rust Workspace, Exact IEEE-754 Checker & Geometry Primitives"
status: pending
priority: P1
effort: "3h"
dependencies: []
---

# Phase 1: Rust Workspace, Exact IEEE-754 Checker & Geometry Primitives

## Goal

Initialize the Rust Cargo workspace, clone and validate the 1000 official training files, and implement the mathematically exact IEEE-754 (`ε = 1e-6 mm`) competition checker, 12-decimal serialization, and solid-geometry distance primitives in `crates/nesting-core` with `nesting-cli check`.

## Requirements

- **Functional**:
  - Parse official input JSON (`{"L": u64, "W": u64, "pieces": [...]}`) supporting both simple CCW polygons (`3..=256` vertices, concave and collinear vertices permitted, `area > 0`) and true circles (`radius >= 1` integer).
  - Serialize output JSON (`{"placements": [...]}`) emitting `{set_id, piece_id, vertices}` for polygons and `{set_id, piece_id, center}` for circles with coordinates formatted to 12 decimal places (`{:.12}` numeric JSON tokens, never quoted strings), including valid empty output `{"placements": []}` (`n = 0`, `WA = L * W`).
  - Implement `checker::validate_exact(&ProblemInput, &SolutionOutput) -> CheckReport` enforcing:
    1. Complete-set integrity: every distinct `set_id` present in `placements` contains the exact `quantity` of every input `piece_id` (no missing/partial/excess pieces, no unknown `piece_id`, no polygon/circle variant mismatch).
    2. Proper rigid transform match (`SO(2)`, `det(Rot(θ)) = +1`, reflection/flip strictly rejected): compute centroids `P_bar`, `Q_bar` and complex cross-covariance `C = sum(p_x * q_x + p_y * q_y)`, `S = sum(p_x * q_y - p_y * q_x)`, `R = hypot(C, S)`, `cos_t = C / R`, `sin_t = S / R`, `T = Q_bar - Rot(θ) * P_bar`, `Q_hat_i = T + Rot(θ) * P_i`; reject if `R <= 1e-15` or `max_i ||Q_i - Q_hat_i||_2 > 1e-6 mm`. Run all subsequent checks on `Q_hat` (and exact input `radius` at submitted `center` for circles).
    3. Sheet containment: every piece strictly inside `[-1e-6, L + 1e-6] x [-1e-6, W + 1e-6]` (sheet boundary contact allowed; `1 mm` gap does not apply to sheet edges).
    4. Pairwise cutting gap `g = 1.0 mm`: exact solid-to-solid Euclidean distance `>= 1.0 - 1e-6 mm` across all placed piece pairs (polygon-polygon including concave interior containment, polygon-circle using true circle geometry without polygon approximation, circle-circle), returning exact closest witness points `(witness_a, witness_b)` for UI visualization.
  - Expose `nesting-cli check <input.json> <placements.json> [--json]`.
- **Non-Functional & Anti-Cheat**:
  - `crates/nesting-core` and `crates/nesting-cli` MUST have zero network/socket crates in `Cargo.toml`.
  - `ProblemInput` stores only `{ length, width, pieces }` with no filename, path, or hash lookup tables.
  - Checked arithmetic on piece totals (`<= 30` types, `sum(quantity) <= 40`, max placements cap `200_000`) to prevent OOM/overflow on malformed inputs.

## Architecture & Data Flow

```text
input.json ──► serde_json ──► ProblemInput::validate() (CCW area, simple-polygon non-self-intersection, bounds)
                                      │
placements.json ──► SolutionOutput ───┴──► checker::validate_exact()
                                              ├── 1. Set inventory check per distinct set_id
                                              ├── 2. SO(2) Kabsch/complex cross-covariance -> Q_hat (det = +1)
                                              ├── 3. Sheet AABB check on Q_hat / (center ± radius) with ε = 1e-6
                                              └── 4. Sort-and-Sweep (min_x) broadphase + Exact Solid Distance narrowphase
                                                     ├── circle_circle: max(0, hypot(dc) - (r1 + r2))
                                                     ├── poly_circle:   0 if center in solid(poly), else max(0, dist(center, ∂poly) - r)
                                                     └── poly_poly:     0 if seg_intersect or winding_in_poly, else min vertex-to-segment dist
                                              ▼
                                         CheckReport { valid, complete_sets, waste_area, utilization_pct, violations }
```

- **Why `poly_circle` solid distance is 100% exact even if a tiny polygon lies strictly inside a huge circle**: If `center` is inside `solid(poly)`, distance is `0`. If `center` is outside `solid(poly)`, every ray from `center` to any point in `solid(poly)` crosses `∂poly` (Jordan Curve Theorem), so `min_{p in solid(poly)} ||p - center||_2 == min_{e in ∂poly} dist_point_seg(center, e)`, making `max(0.0, dist(center, ∂poly) - r)` exact for all disjoint, touching, overlapping, and nested cases.

## Files to Create / Modify

- Create: `.gitignore` — Ignore `/target`, `/web/node_modules`, `/web/dist`, `/data/ITHackathon`, `*.log`.
- Create: `Cargo.toml` — Workspace root declaring `crates/nesting-core`, `crates/nesting-cli`, `crates/nesting-server` and shared release profile (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`).
- Create: `crates/nesting-core/Cargo.toml` — Pure compute dependencies only (`serde`, `serde_json`, `rayon`, `thiserror`).
- Create: `crates/nesting-core/src/lib.rs` — Public module exports (`model`, `geometry`, `checker`).
- Create: `crates/nesting-core/src/model.rs` — `ProblemInput`, `PieceDef`, `PieceShape`, `SolutionOutput`, `Placement`, `PlacedGeometry`, `CheckReport`, `Violation`, and 12-decimal numeric serializer/rounder `round_12`.
- Create: `crates/nesting-core/src/geometry/mod.rs` — 2D vector ops, `Aabb`, Shoelace signed area, segment-segment intersection & exact distance with witness points, Dan Sunday winding-number point-in-polygon, and solid-to-solid `poly_poly` / `poly_circle` / `circle_circle` distances.
- Create: `crates/nesting-core/src/geometry/rigid.rs` — `fit_proper_rigid_2d(orig: &[[f64; 2]], placed: &[[f64; 2]]) -> Result<RigidFit2D, RigidError>` computing `SO(2)` `(cos_theta, sin_theta, tx, ty, q_hat, max_residual_mm)` and `apply_rigid_2d`.
- Create: `crates/nesting-core/src/checker.rs` — `validate_exact`, complete-set grouping, sheet containment, and Sort-and-Sweep (`aabb.min_x`) exact `1.0 - 1e-6 mm` clearance verifier.
- Create: `crates/nesting-core/tests/fixtures/concave_and_circle.json` — Offline committed fixture containing concave garment contours, collinear edge vertices, and a circle piece.
- Create: `crates/nesting-core/tests/checker_tests.rs` — Adversarial IEEE-754 boundary test suite.
- Create: `crates/nesting-cli/Cargo.toml` — Offline CLI dependencies (`nesting-core`, `clap`, `serde_json`, `anyhow`).
- Create: `crates/nesting-cli/src/main.rs` — CLI entry point implementing `check` subcommand (with `solve` and `bench` stubs wired in Phase 2).
- Create: `crates/nesting-server/Cargo.toml` & `crates/nesting-server/src/main.rs` — Minimal compiling workspace binary stub (expanded in Phase 3).

## Tasks & Steps

- [ ] Initialize `.gitignore` and workspace `Cargo.toml` with `resolver = "2"` and release optimization flags (`lto = "thin"`, `opt-level = 3`).
- [ ] Clone the official training dataset into `data/ITHackathon` (`git clone --depth 1 https://github.com/miqua2308/ITHackathon.git data/ITHackathon`) and verify `train/set_000000.json`..`train/set_000999.json` exist.
- [ ] Implement `crates/nesting-core/src/model.rs` with strict custom validation: reject pieces that specify both or neither of `vertices` and `radius`; enforce `L >= 1`, `W >= 1`, `1 <= pieces.len() <= 30`, `sum(quantity) <= 40`, polygon `3 <= vertices.len() <= 256`, distinct consecutive vertices, CCW signed area `> 0`, non-self-intersecting edges, and circle `radius >= 1`.
- [ ] Implement 12-decimal JSON serialization helper (`serde_json::Value` / `RawValue` numeric formatting `{:.12}`) plus `round_coords_12(&mut SolutionOutput)` so in-memory verification always matches serialized output bit-for-bit.
- [ ] Implement `crates/nesting-core/src/geometry/rigid.rs` using vertex centroids and complex cross-covariance (`det = +1` strictly) returning reconstructed `q_hat` and `max_residual_mm`.
- [ ] Implement `crates/nesting-core/src/geometry/mod.rs` with exact point-to-segment projection (clamped `t in [0, 1]`), proper + endpoint segment intersection, half-open upward/downward winding-number point-in-polygon (immune to horizontal ray-through-vertex degeneracy), and exact solid distance functions returning `(distance_mm, witness_a, witness_b)`.
- [ ] Implement `crates/nesting-core/src/checker.rs` with `EPS = 1e-6`, `MIN_GAP = 1.0`, set completeness map per `set_id`, sheet bounds `[-EPS, L + EPS] x [-EPS, W + EPS]`, and `min_x`-sorted sweep (`if b.aabb.min_x > a.aabb.max_x + 1.01 { break; }`) calling exact solid narrowphase.
- [ ] Write `crates/nesting-core/tests/checker_tests.rs` covering: (1) empty `placements: []` valid with `n = 0`, (2) exact `1.000000 mm` gap valid vs `0.999998 mm` invalid, (3) reflected/mirrored asymmetric and symmetric polygons rejected (`det = -1` fails index-matched `SO(2)` residual), (4) collinear-vertex polygon rigid fit, (5) small piece completely inside concave pocket (>1mm away = valid; inside solid interior = invalid), (6) polygon-circle & circle-circle exact curved radial clearance (proving diagonal gap where AABB overlaps still passes if Euclidean radial gap `>= 1.0 mm`), (7) incomplete `set_id` rejected, (8) parsing all 1000 `data/ITHackathon/train/*.json` files cleanly (skipped gracefully only if `data/ITHackathon` is absent).
- [ ] Wire `nesting-cli check <input.json> <placements.json> [--json]` in `crates/nesting-cli/src/main.rs` returning exit code `0` on valid layout and `1` on any violation.

## Verification

```powershell
# 1. Verify workspace compiles cleanly with zero warnings
cargo check --workspace --all-targets

# 2. Run unit and adversarial IEEE-754 checker tests (including 1000-file dataset schema parse test)
cargo test -p nesting-core -- --nocapture

# 3. Verify CLI checker accepts empty valid placement JSON (UTF-8 without BOM)
New-Item -ItemType Directory -Force -Path target/tmp | Out-Null
[System.IO.File]::WriteAllText("$PWD/target/tmp/empty.json", '{"placements":[]}')
cargo run --release -p nesting-cli -- check crates/nesting-core/tests/fixtures/concave_and_circle.json target/tmp/empty.json --json
```

- **Expected Output**:
  - `cargo test -p nesting-core` passes 100% of adversarial checker tests and parses all `1000` files in `data/ITHackathon/train/` with `0` failures.
  - `nesting-cli check` exits with code `0` and prints JSON containing `"valid": true`, `"complete_sets": 0`.

## Risk Assessment & Rollback

- **Load-Bearing Assumption 1**: `https://github.com/miqua2308/ITHackathon.git` is reachable during initial setup.
  - *Break Signal*: `git clone` fails or `data/ITHackathon/train` contains `< 1000` `.json` files.
  - *Pre-Decided Response*: Continue without blocking using committed `crates/nesting-core/tests/fixtures/` for offline unit/integration tests while allowing local folder upload/path override in CLI & Server.
- **Load-Bearing Assumption 2**: Official training files satisfy simple CCW polygon invariants without micro self-intersections (`< 1e-9 mm`).
  - *Break Signal*: Any of the 1000 official `train/*.json` files fails `ProblemInput::validate()`.
  - *Pre-Decided Response*: Inspect the exact failing `set_XXXXXX.json` file in `cargo test` output and align non-strict endpoint-touching tolerance to `1e-9` without relaxing `checker::EPS = 1e-6`.
- **Rollback**: Remove `crates/`, `Cargo.toml`, `Cargo.lock`, and `target/` (`git clean -fd` once initialized) — workspace has zero external side effects.

=== FILE: phase-02-anytime-solver-and-offline-cli.md ===
---
phase: 2
title: "Anytime Multi-Set Nesting Solver & Zero-Network Offline CLI"
status: pending
priority: P1
effort: "4h"
dependencies: [1]
---

# Phase 2: Anytime Multi-Set Nesting Solver & Zero-Network Offline CLI

## Goal

Build the high-performance anytime multi-set 2D irregular nesting engine in `crates/nesting-core::solver` and complete `nesting-cli solve` and `nesting-cli bench` so a 100% competition-compliant, zero-network solver binary ships end-to-end early.

## Requirements

- **Functional**:
  - Maximize integer complete sets `n` (`WA = L * W - n * A_set`) with zero partial sets ever emitted.
  - Enforce internal safety clearance `g_safe = 1.005 mm` and sheet inset `δ_sheet = 0.002 mm`, preserve original `P_1..P_m` vertex count/order via `Q_i = T + Rot(θ) P_i` (`det = +1`), round output coordinates to 12 decimal places, and pass every candidate solution through `checker::validate_exact` before accepting it as `best_solution`.
  - Respect configurable time budget (default `112s`, hard ceiling `115s` under the `120s` competition timeout) and `Arc<AtomicBool>` cancellation token with `< 50 ms` stop latency, streaming `SolverProgress` callbacks whenever `best_sets` improves.
  - **Fast Tie-Break Early Stop**: Immediately terminate search as soon as `best_sets == theoretical_max_sets` (`floor((L * W) / A_set)`), minimizing execution time for tied-`WA` ranking.
  - **Human-in-the-Loop & Final Round Seam**: Expose `solve_with_locked(&ProblemInput, &[Placement], &SolverConfig, progress_cb) -> Result<SolveOutcome, SolveError>` keeping locked pieces fixed as static `SpatialObstacle` entries, completing any partial locked sets first, and packing additional complete sets into remaining sheet space.
  - Complete `nesting-cli solve <input.json> -o <placements.json> [--time-limit-secs 112] [--seed 538448928]` and `nesting-cli bench <dataset_dir> -o <report.json> [--csv <summary.csv>] [--time-limit-secs 5] [--limit N] [--stride K]`.
- **Non-Functional & Anti-Cheat**:
  - Zero network dependencies in `nesting-core` and `nesting-cli` (verified mechanically via `cargo tree -p nesting-cli`).
  - Zero input fingerprinting: solver operates strictly on `&ProblemInput` geometry with deterministic fixed seed (`0x2026_1220`).

## Architecture & Data Flow

```text
ProblemInput (+ optional locked Placements)
   │
   ├─► Precompute (< 15 ms):
   │     ├── Exact A_set & theoretical_max_sets = floor((L * W) / A_set)  [if 0 => emit {"placements": []} immediately]
   │     ├── Clean collinear-stripped polygon copy for ear-clipping + Hertel-Mehlhorn convex decomposition
   │     │   (Immutable original P_1..P_m retained separately for exact SO(2) output synthesis!)
   │     ├── Regular-16-gon safety inflation (inradius = g_safe / 2 = 0.5025 mm) on convex parts
   │     └── OrientationCache::candidate_angles(&PieceDef):
   │           ├── Circle: [0.0]
   │           └── Polygon: Rotating-calipers min-height angle θ_0 + {0°, 90°, 180°, 270°} ∪ raw {0°, 90°, 180°, 270°} ∪ 30° steps
   │
   ├─► Stage 1 — Fast Parallel Deterministic Baselines (< 0.5 s, rayon):
   │     ├── Pass A: Sequential complete-set advancing (Set 1 -> verify -> Set 2 -> verify ...)
   │     ├── Pass B: Multi-set interleaved 0°/180° head-to-toe strip packing (interlocks large trouser legs across sets!)
   │     └── Pass C: Periodic k-set strip tiling fallback when theoretical_max_sets > 40 (prevents O(M^2) blowup on tiny pieces)
   │     ──► On every improvement: round_coords_12 -> checker::validate_exact -> commit best & invoke progress_cb
   │     ──► If best_sets == theoretical_max_sets: STOP IMMEDIATELY (tie-breaker speed win!)
   │
   └─► Stage 2 — Anytime LNS + Continuous Coordinate Compaction (until deadline or cancel):
         ├── Target n_target = best_sets + 1 complete sets in horizontal strip [δ_sheet, ∞) x [δ_sheet, W - δ_sheet]
         ├── Placement Engine per piece:
         │     ├── Analytical horizontal ray-slide BLF across skyline & obstacle y-probes
         │     └── Convex-part Minkowski NFP (A'_u ⊕ -B'_v) vertices & intersections (unlocks deep concave pockets!)
         ├── Continuous Coordinate Squeeze: slide placed pieces left/down (& ±3° fine angle nudge) against exact g_safe = 1.005 mm
         └── When strip_max_x <= L - δ_sheet: round_coords_12 -> checker::validate_exact -> best_sets = n_target -> n_target += 1
```

## Files to Create / Modify

- Create: `crates/nesting-core/src/geometry/decompose.rs` — Collinear-safe ear-clipping triangulator, Hertel-Mehlhorn convex polygon merger, rotating-calipers principal axis angle `θ_0`, and circumscribed 16-gon safety offset (`inradius = g_safe / 2`).
- Create: `crates/nesting-core/src/geometry/minkowski.rs` — Linear-time $O(|A| + |B|)$ convex Minkowski sum $A \oplus (-B)$ and candidate pocket anchor extraction within Inner-Fit Rectangle (IFR).
- Create: `crates/nesting-core/src/solver/mod.rs` — `SolverConfig`, `SolverProgress`, `SolveOutcome`, anytime orchestration loop, deadline/cancellation guards, and `solve` / `solve_with_locked` entry points.
- Create: `crates/nesting-core/src/solver/spatial.rs` — `SpatialObstacle` (carrying `margin_mm` + exact geometry reference), `SpatialSheet`, analytical horizontal `min_feasible_x` ray-cast, and exact `g_safe` clearance predicate.
- Create: `crates/nesting-core/src/solver/placer.rs` — Sequential set packer, multi-set interleaved `0°/180°` strip packer, periodic $k$-set tile repeater (for `n_max > 40`), and LNS permutation/orientation mutator.
- Create: `crates/nesting-core/src/solver/compact.rs` — Continuous coordinate-descent left/down squeeze & micro-rotation refinement using exact Euclidean clearance `>= 1.003 mm`.
- Modify: `crates/nesting-core/src/lib.rs` — Export `solver` module.
- Modify: `crates/nesting-cli/src/main.rs` — Implement `solve` (writing UTF-8 without BOM via `-o`) and `bench` (parallel/sequential dataset runner writing JSON & CSV summary with 100% post-solve checker verification).
- Create: `crates/nesting-core/tests/solver_tests.rs` — Unit & stress tests covering concave pocket packing, mixed circle/polygon sets, rotated `23.7°` pieces, `n = 0` oversized piece graceful empty output, `n > 100` tiny-piece periodic tiling speed, cancellation latency, and `test_locked_obstacle_and_per_piece_angle_seam`.

## Tasks & Steps

- [ ] Implement `decompose.rs`: strip interior `180°` collinear vertices on a working copy (leaving `PieceDef` original vertices untouched!), triangulate via ear-clipping with fallback guard, merge adjacent triangles into convex parts via Hertel-Mehlhorn, and compute rotating-calipers minimum-width angle `θ_0`.
- [ ] Implement `minkowski.rs`: merge sorted CCW edge vectors of convex part $A'_u$ and negated convex part $-B'_v$ in $O(|A'_u| + |B'_v|)$ time to produce exact convex NFP polygons, and extract IFR-clamped NFP vertices & segment intersections for concave pocket insertion.
- [ ] Implement `spatial.rs` with `SpatialObstacle { margin_mm, aabb, convex_parts, exact_geom }` and `OrientationCache::candidate_angles(&PieceDef)` so static locked/forbidden obstacles and per-piece angle domains flow through one clean boundary (satisfying HITL lock and the Final Round Extension Trace without plugin bloat).
- [ ] Implement `placer.rs` and `compact.rs`:
  - Stage 1 parallel baseline strategies (sequential complete-set advancing + interleaved multi-set `0°/180°` packing + `n_max > 40` periodic strip tiling).
  - Stage 2 `rayon` LNS perturbation + continuous coordinate compaction targeting `n_target = best_sets + 1` until `Instant::now() >= deadline` or `cancel_flag.load(Ordering::Relaxed)` or `best_sets == theoretical_max_sets`.
- [ ] Gate every candidate `SolutionOutput` inside `solver/mod.rs` through `round_coords_12` followed immediately by `checker::validate_exact`; never overwrite `best_solution` if `report.valid == false`.
- [ ] Implement `solve_with_locked`: pre-validate locked placements via `checker` (allowing partial sets initially), insert them as fixed `SpatialObstacle` entries, place missing pieces to complete those partial `set_id`s first, then pack new complete sets.
- [ ] Implement `nesting-cli solve` and `nesting-cli bench` in `crates/nesting-cli/src/main.rs`, ensuring UTF-8 file output (`BufWriter<File>`), strict `< 115s` clamp, and non-zero exit if any benchmarked file fails `validate_exact`.
- [ ] Write `crates/nesting-core/tests/solver_tests.rs` including `solver::tests::test_locked_obstacle_and_per_piece_angle_seam` and synthetic stress cases (`circles_only`, `rotated_23deg`, `impossible_oversized_n0`, `tiny_pieces_high_n`).

## Verification

```powershell
# 1. Prove zero-network anti-cheat compliance on nesting-cli dependency tree
$tree = cargo tree -p nesting-cli
if ($tree -match "reqwest|hyper|tokio|axum|ureq|curl| tungstenite") { throw "Forbidden network crate found!" }

# 2. Run all solver unit, stress, and Extension Trace seam tests
cargo test -p nesting-core --release -- --nocapture

# 3. End-to-end single-file solve + exact check on official training file set_000000.json (5s budget)
cargo build --release -p nesting-cli
./target/release/nesting-cli.exe solve data/ITHackathon/train/set_000000.json -o target/tmp/out_000000.json --time-limit-secs 5
./target/release/nesting-cli.exe check data/ITHackathon/train/set_000000.json target/tmp/out_000000.json --json

# 4. Run 20-file stratified benchmark smoke test (stride 50 across set_000000..set_000950, 2s/file)
./target/release/nesting-cli.exe bench data/ITHackathon/train -o target/tmp/bench_smoke.json --csv target/tmp/bench_smoke.csv --limit 20 --stride 50 --time-limit-secs 2
```

- **Expected Output**:
  - `cargo tree -p nesting-cli` contains zero HTTP/async-socket crates.
  - All `solver_tests` (including `test_locked_obstacle_and_per_piece_angle_seam`) pass.
  - `set_000000.json` solves in `<= 5.2s` with `complete_sets >= 1` and `nesting-cli check` exits `0` (`"valid": true`, `"max_rigid_error_mm"` `< 1e-10`, `"min_clearance_mm"` `>= 1.0`).
  - `bench_smoke.json` reports `20/20` valid outputs (`100%` pass rate, `0` timeouts, `0` geometric violations).

## Risk Assessment & Rollback

- **Load-Bearing Assumption 1**: `16-gon` safety inflation (`g_safe = 1.005 mm`, corner overhead `~0.0098 mm`) does not block an extra complete set on tight sheets.
  - *Break Signal*: `bench_smoke.json` shows frequent strip lengths in `[6000.0, 6015.0] mm` failing to squeeze into `L = 6000`.
  - *Pre-Decided Response*: `compact.rs` evaluates exact Euclidean narrowphase distance (`>= 1.002 mm`) directly on original polygons/circles during coordinate squeeze, reclaiming all 16-gon corner slack.
- **Load-Bearing Assumption 2**: Evaluation inputs may include arbitrarily rotated pieces or tiny pieces with `n_max > 100`.
  - *Break Signal*: `rotated_23deg` or `tiny_pieces_high_n` test in `solver_tests.rs` exceeds `5s` or drops utilization by `> 10%`.
  - *Pre-Decided Response*: Rotating-calipers `θ_0` alignment and periodic `k`-set strip tiling (built in `placer.rs`) handle both cases automatically; tune tile switching threshold `TILE_N_MAX_THRESHOLD = 40`.
- **Rollback**: `git checkout -- crates/nesting-core/src/lib.rs crates/nesting-cli/src/main.rs` and remove `crates/nesting-core/src/solver/`, `decompose.rs`, `minkowski.rs`, returning cleanly to Phase 1 checker state.

=== FILE: phase-03-streaming-server-and-live-solver-studio.md ===
---
phase: 3
title: "Local Rust HTTP/SSE Server & Live Auto-Solver Web Studio"
status: pending
priority: P1
effort: "3h"
dependencies: [2]
---

# Phase 3: Local Rust HTTP/SSE Server & Live Auto-Solver Web Studio

## Goal

Implement `crates/nesting-server` (local Rust Axum HTTP + SSE server on deterministic port `127.0.0.1:3001`) and scaffold the `web/` React + TypeScript + Vite + Tailwind CAD Studio delivering live Auto-Solver progress streaming, `+Y`-up Math-to-SVG visualization, and `placements.json` export.

## Requirements

- **Functional**:
  - Local HTTP + SSE API in `crates/nesting-server` bound to `127.0.0.1:3001` (`PORT` env override):
    - `GET /api/health` — Server readiness & local dataset count.
    - `POST /api/check` — Run authoritative `nesting_core::checker::validate_exact`.
    - `POST /api/solve` — Start background `rayon` solver job (`time_budget_ms` clamped to `1000..=115_000`), automatically cancelling any stale running solve job so CPU cores are never oversubscribed; returns `{ job_id }`.
    - `GET /api/jobs/{job_id}/events` — SSE stream (`progress`, `completed`, `error`) emitting live best valid complete-set layouts (`best_sets`, `theoretical_max_sets`, `waste_area`, `utilization_pct`, `elapsed_ms`, `iterations`, `min_clearance_mm`, `placements`).
    - `POST /api/jobs/{job_id}/stop` — Trigger `cancel_flag` to halt solver early while preserving the best verified layout.
    - `GET /api/datasets` & `GET /api/datasets/file/{filename}` — Browse and load official `data/ITHackathon/train/*.json` files securely.
  - Web Studio (`web/` — React 19 + TypeScript + Vite + Tailwind CSS):
    - Problem Loader: drag-and-drop custom `input.json`, load built-in demo sample (including polygons + circles), or select any official `train/set_XXXXXX.json` file.
    - `+Y`-up Math-to-SVG Sheet Canvas: map `(x_math, y_math) -> (x_math, W - y_math)` without `<g scale(1,-1)>` text inversion and without ever mirroring CCW polygon winding; render millimeter rulers (`0..L`, `0..W`), color-coded sets/pieces, true `<circle>` elements, and right-side-up labels.
    - Real-Time Auto-Solver Control Panel: runtime presets (**Fast 5s**, **Balanced 30s**, **Max 115s**) + custom budget input (`1..115s`), **Start Solve**, **Stop Early**, live KPI cards (`n / n_max` sets, `WA mm²`, `Utilization %`, `Elapsed Time`), live utilization timeline chart, and **Export `placements.json`** (12-decimal formatted).
- **Non-Functional & Security**:
  - Strict filename validation `^[A-Za-z0-9_-]+\.json$` + `canonicalize().starts_with(&dataset_root)` against path traversal.
  - Axum request body cap `10 MB` (`DefaultBodyLimit::max(10 * 1024 * 1024)`).
  - Deterministic port discipline: `127.0.0.1:3001` (server) and `127.0.0.1:5173` (Vite dev proxy `/api -> http://127.0.0.1:3001`); zero outbound internet calls.

## Architecture & Data Flow

```text
React CAD Studio (127.0.0.1:5173, canonical state in +Y-up Math coords)
   │
   ├─► POST /api/solve { problem, time_budget_ms: 5000 | 30000 | 115000 }
   │         │
   │         ▼
   │   JobManager (cancels prior active job via Arc<AtomicBool>, spawns tokio::task::spawn_blocking)
   │         │
   │         ▼
   │   nesting_core::solver::solve(..., progress_cb) ──► tokio::sync::broadcast::Sender<SolverEvent>
   │                                                           │
   └─◄ GET /api/jobs/{job_id}/events (EventSource SSE) ◄───────┘
         │
         ▼
   Updates canonical Placement[] ──► mathToSvg(x, y, W) = [x, W - y] ──► Live <svg viewBox="0 0 L W">
```

## Files to Create / Modify

- Modify: `crates/nesting-server/Cargo.toml` — Add `nesting-core`, `axum`, `tokio` (`rt-multi-thread`, `macros`, `sync`, `signal`), `tower-http` (`cors`, `fs`, `limit`), `serde`, `serde_json`, `uuid`.
- Create: `crates/nesting-server/src/state.rs` — `AppState`, `JobManager` (active job registry, cancellation token lifecycle, ring-buffered latest snapshot so late SSE subscribers immediately receive current best layout).
- Create: `crates/nesting-server/src/routes.rs` — `/api/health`, `/api/check`, `/api/solve`, `/api/jobs/{id}/events`, `/api/jobs/{id}/stop`, `/api/datasets`, `/api/datasets/file/{filename}`.
- Modify: `crates/nesting-server/src/main.rs` — Deterministic `127.0.0.1:3001` listener, graceful `ctrl_c` shutdown cancelling active jobs, optional static file fallback to `web/dist`.
- Create: `web/package.json`, `web/tsconfig.json`, `web/vite.config.ts`, `web/index.html` — React + TS + Vite + Tailwind CSS + Vitest setup with `/api` proxy to `http://127.0.0.1:3001`.
- Create: `web/src/types/nesting.ts` — Exact TypeScript mirror types for `ProblemInput`, `PieceDef`, `SolutionOutput`, `Placement`, `CheckReport`, `Violation`, `SolverProgressEvent`.
- Create: `web/src/geometry/transform.ts` — `mathToSvg`, `svgToMath`, polygon SVG `points` builder, `formatNumber12`, and `exportPlacementsJson` (emitting 12-decimal numeric tokens).
- Create: `web/src/samples/demoProblems.ts` — Built-in offline sample garment problems (including concave trousers + circle markers).
- Create: `web/src/api/client.ts` — Typed REST + `EventSource` SSE client with clean disconnect/abort cleanup.
- Create: `web/src/components/CadCanvas.tsx` — `+Y`-up Math-to-SVG sheet renderer with millimeter rulers, color-by-set palette, and zoom/pan viewport state.
- Create: `web/src/components/SolverPanel.tsx` — `5s / 30s / 115s` budget controls, Start/Stop buttons, live KPI metrics (`n`, `WA`, `%`, `ms`), progress sparkline, and JSON import/export actions.
- Create: `web/src/components/DatasetSidebar.tsx` — File upload, built-in sample selector, and searchable `train/set_000000..000999.json` picker.
- Create: `web/src/App.tsx` & `web/src/main.tsx` — Top-level Studio shell integrating Problem Loader, SVG Canvas, and Live Auto-Solver Panel.
- Create: `web/src/geometry/__tests__/transform.test.ts` — Unit tests proving `mathToSvg` / `svgToMath` roundtrip exactness and zero CCW reflection.

## Tasks & Steps

- [ ] Implement `crates/nesting-server/src/state.rs` with `JobManager`: store `cancel_flag: Arc<AtomicBool>` and `latest_event: Arc<RwLock<Option<SolverEvent>>>` so reconnecting or fast-completing SSE clients never miss the `completed` event.
- [ ] Implement `crates/nesting-server/src/routes.rs` with path-traversal protection on `/api/datasets/file/{filename}`, `10 MB` body limit, and `115_000 ms` hard budget clamp.
- [ ] Write an integration test in `crates/nesting-server` (using `tower::ServiceExt::oneshot`) verifying `/api/health`, `/api/solve` -> SSE completion, `/api/check`, and `400 Bad Request` on `../` traversal attempts.
- [ ] Scaffold `web/` using `pnpm`, configure Tailwind CSS and Vite `/api` proxy (`127.0.0.1:5173` -> `127.0.0.1:3001`), and configure Vitest.
- [ ] Implement `web/src/geometry/transform.ts` ensuring all React state remains strictly in `+Y`-up math coordinates and `exportPlacementsJson` writes unquoted 12-decimal numbers matching `nesting-core` output format.
- [ ] Build `DatasetSidebar.tsx`, `CadCanvas.tsx`, `SolverPanel.tsx`, and `App.tsx` supporting live SSE layout streaming, Stop Early, and `placements.json` download.
- [ ] Add `transform.test.ts` verifying coordinate projection and 12-decimal JSON serialization fidelity.

## Verification

```powershell
# 1. Run backend server unit & HTTP/SSE integration tests (no lingering daemon needed)
cargo test -p nesting-server -- --nocapture

# 2. Install frontend dependencies, typecheck, run Vitest, and verify production bundle build
pnpm --dir web install
pnpm --dir web exec tsc --noEmit
pnpm --dir web test --run
pnpm --dir web build

# 3. Live smoke check: start nesting-server on deterministic port 3001, query /api/health, and stop PID cleanly
$existing = Get-NetTCPConnection -LocalPort 3001 -ErrorAction SilentlyContinue
if ($existing) { Stop-Process -Id $existing.OwningProcess -Force }
$srv = Start-Process -FilePath "./target/debug/nesting-server.exe" -PassThru -NoNewWindow
try {
  Start-Sleep -Seconds 1
  $health = Invoke-RestMethod -Uri "http://127.0.0.1:3001/api/health"
  if ($health.status -ne "ok") { throw "Health check failed" }
} finally {
  if ($srv -and !$srv.HasExited) { Stop-Process -Id $srv.Id -Force }
}
```

- **Expected Output**:
  - `cargo test -p nesting-server` passes all REST, SSE, cancellation, and path-traversal security tests.
  - `tsc --noEmit`, `pnpm --dir web test --run`, and `pnpm --dir web build` exit `0` with zero errors.
  - `/api/health` responds `{"status":"ok", ...}` and `$srv` terminates cleanly leaving zero orphaned processes on port `3001`.

## Risk Assessment & Rollback

- **Load-Bearing Assumption 1**: Fast solves (`< 30 ms` when `best_sets == theoretical_max_sets` or `n = 0`) could finish before the browser opens `EventSource('/api/jobs/{id}/events')`.
  - *Break Signal*: UI stays in `"Solving..."` spinner on instant-exit test cases.
  - *Pre-Decided Response*: Solved structurally in `state.rs` by replaying `latest_event` + terminal `completed` frame immediately upon SSE subscription even if the background task has already exited.
- **Load-Bearing Assumption 2**: Port `3001` or `5173` may already be occupied on the Windows dev machine.
  - *Break Signal*: `AddrInUse` error on startup.
  - *Pre-Decided Response*: Inspect owner via `Get-NetTCPConnection -LocalPort 3001` / `netstat -ano`, terminate stale owned server process rather than drifting across random ports.
- **Rollback**: Remove `web/` and revert `crates/nesting-server/` to stub; `nesting-core` and `nesting-cli` remain 100% intact.

=== FILE: phase-04-vector-checker-and-interactive-cad-editor.md ===
---
phase: 4
title: "Interactive Semi-Automatic CAD Editor & Visual Vector Checker"
status: pending
priority: P1
effort: "3h"
dependencies: [3]
---

# Phase 4: Interactive Semi-Automatic CAD Editor & Visual Vector Checker

## Goal

Deliver the Built-in Exact IEEE-754 (`ε = 1e-6 mm`) Vector Checker with direct SVG violation overlays and the Interactive Semi-Automatic CAD Editor (zoom/pan, drag-and-drop translation, continuous `0°..360°` proper `SO(2)` rotation, piece/set locking, and `"Solve / Compact Remaining"` human-in-the-loop override).

## Requirements

- **Functional**:
  - **Built-in Exact IEEE-754 Vector Checker & Visual SVG Overlays**:
    - Implement client-side double-precision IEEE-754 (`Number` = `binary64`) `validateExactClient(problem, solution)` mirroring `nesting-core::checker` for `< 2 ms` 60fps interactive drag feedback, paired with authoritative `POST /api/check` verification on import/solve/export.
    - Render all 4 competition violation classes directly on the SVG canvas + clickable Inspector list:
      1. **Out-of-Bounds**: glowing red sheet border segment + offending vertex/circle highlight outside `[-1e-6, L + 1e-6] x [-1e-6, W + 1e-6]`.
      2. **Rigid-Fit / Reflection Error**: magenta dashed ghost overlay of reconstructed `Q_hat` vs distorted/mirrored `Q` when `||Q_i - Q_hat_i||_2 > 1e-6 mm`.
      3. **Missing / Excess Set Pieces**: amber set-inventory alert badge + per-`set_id` piece checklist showing missing/extra counts.
      4. **`< 1 mm` Clearance / Overlap Violations**: red halo on both colliding pieces + crisp witness callout line `(witness_a -> witness_b)` labeled with exact `d = 0.xxx mm < 1.000 mm` and click-to-zoom-to-violation.
  - **Interactive Semi-Automatic CAD Editor**:
    - Smooth cursor-centered wheel zoom, pan (middle-drag or Space+drag), Fit-to-Sheet, and Zoom-to-Violation controls.
    - Pose-backed editing (`{ tx, ty, theta_rad }` derived from `SO(2)` fit against immutable `original_vertices`) so dragging or continuously rotating `0°..360°` (via SVG rotation handle or numeric degree input) NEVER accumulates floating-point drift, scaling, or reflection (`rigid_error == 0`).
    - Piece & Set operations: Select Piece / Select Entire Set, Lock Piece / Lock Set (`locked: boolean`), Add Complete Set to staging area, Delete Entire Set, and 50-step Undo/Redo history (`Ctrl+Z` / `Ctrl+Y`).
    - **Human-in-the-Loop Override ("Solve / Compact Remaining")**: `POST /api/compact` endpoint in `crates/nesting-server` invoking `nesting_core::solver::solve_with_locked` over SSE while keeping all user-locked pieces immovable at their exact coordinates.
- **Non-Functional**:
  - Cross-language parity test suite verifying client-side `validateExactClient` produces identical `valid` verdicts and matching `min_clearance_mm` / `max_rigid_error_mm` (within `1e-9 mm`) to Rust `nesting-core::checker` across all adversarial edge cases.

## Architecture & Data Flow

```text
Imported / Solved Placement[]
   │
   ├─► Raw Imported JSON ──► validateExactClient() + POST /api/check (catches external rigid-fit / reflection errors!)
   │
   └─► Interactive Pose Extraction: fitProperRigid2D(orig_P, Q) -> EditorItem { set_id, piece_id, tx, ty, theta_rad, locked }
         │
         ├── Pointer Drag (Δx_svg, Δy_svg) ──► tx += Δx_svg, ty -= Δy_svg ──┐
         ├── Rotation Handle / 0°..360° Input ──► theta_rad (CCW math) ─────┼─► Synthesize Q_i = T + Rot(theta_rad) * orig_P
         │                                                                  │   ──► 60fps validateExactClient() -> SVG Overlays
         └── "Solve / Compact Remaining" Button
               │
               ▼
         POST /api/compact { problem, locked_placements, time_budget_ms }
               │
               ▼
         SSE /api/jobs/{id}/events ──► Merges locked obstacles + newly packed complete sets on SVG Canvas
```

## Files to Create / Modify

- Modify: `crates/nesting-server/src/routes.rs` — Add `POST /api/compact` accepting `{ problem, locked_placements, time_budget_ms, seed }` and streaming `solve_with_locked` updates via `JobManager` SSE.
- Create: `web/src/geometry/checker.ts` — Exact IEEE-754 TypeScript implementation of `SO(2)` complex cross-covariance rigid fit, sheet containment, Sort-and-Sweep broadphase, and solid `poly_poly` / `poly_circle` / `circle_circle` distances with witness points.
- Create: `web/src/geometry/pose.ts` — `EditorPose` decomposition & drift-free `SO(2)` vertex synthesis `applyRigidPose(pieceDef, pose)`, plus Undo/Redo state reducer.
- Create: `web/src/components/CheckerInspector.tsx` — Live validity status header, violation filter tabs (Bounds, Rigid-Fit, Set Completeness, `< 1 mm` Gap), per-`set_id` completeness matrix, and click-to-focus violation list.
- Modify: `web/src/components/CadCanvas.tsx` — Add interactive wheel zoom/pan, selection bounding box + CCW rotation handle, drag translation in math coords, lock padlock badges, and SVG `<g class="violations-layer">` rendering out-of-bounds edges, magenta `Q_hat` rigid ghosts, and `< 1 mm` red witness callouts.
- Create: `web/src/components/CadToolbar.tsx` — Select/Pan mode toggle, numeric `X / Y / Angle (0°..360°)` inspector inputs, Lock Piece / Lock Set / Unlock All, Add/Remove Complete Set, Undo/Redo, and **"Solve / Compact Remaining"** trigger.
- Modify: `web/src/api/client.ts` & `web/src/App.tsx` — Wire `startCompactJob`, `CheckerInspector`, and `CadToolbar` into the Studio workspace.
- Create: `web/src/geometry/__tests__/checker.test.ts` — Golden parity tests matching Rust `checker_tests.rs` (`1.000000 mm` pass, `0.999998 mm` fail, reflection fail, concave pocket containment, polygon-circle diagonal curved gap, incomplete set).

## Tasks & Steps

- [ ] Add `POST /api/compact` to `crates/nesting-server/src/routes.rs` and add a Rust integration test proving locked pieces remain at identical coordinates (`<= 1e-12 mm` delta) after server compaction completes.
- [ ] Implement `web/src/geometry/checker.ts` with exact `SO(2)` cross-covariance, Dan Sunday winding number, solid `poly_circle` / `poly_poly` distances, and `min_x` Sort-and-Sweep broadphase.
- [ ] Write `web/src/geometry/__tests__/checker.test.ts` asserting 100% verdict & numeric parity across all 7 adversarial geometry scenarios from Phase 1.
- [ ] Implement `web/src/geometry/pose.ts` so every drag and continuous `0°..360°` rotation updates `(tx, ty, theta_rad)` and recomputes `vertices` directly from `PieceDef` original vertices, keeping raw unedited vertices intact on initial JSON import so corrupted external `placements.json` files display rigid-fit errors accurately.
- [ ] Enhance `CadCanvas.tsx` with zoom/pan transforms, pointer drag/rotate handlers, locked piece visual styling, and SVG violation overlays (witness segments, distance callout pills, click-to-zoom viewport animation).
- [ ] Build `CadToolbar.tsx` and `CheckerInspector.tsx`, and wire `"Solve / Compact Remaining"` + authoritative `POST /api/check` pre-export gate in `App.tsx`.

## Verification

```powershell
# 1. Verify /api/compact endpoint and locked-piece invariance test
cargo test -p nesting-server -- --nocapture

# 2. Run client-side IEEE-754 Vector Checker parity tests & TypeScript check
pnpm --dir web exec tsc --noEmit
pnpm --dir web test --run

# 3. Verify production frontend build succeeds cleanly
pnpm --dir web build
```

- **Expected Output**:
  - `cargo test -p nesting-server` passes `/api/compact` locked-piece invariance and invalid-locked-overlap error handling tests.
  - `checker.test.ts` passes all adversarial IEEE-754 `1e-6 mm` boundary, reflection, circle-polygon, and concave-hollow tests.
  - `pnpm --dir web build` succeeds with zero TypeScript or bundler warnings/errors.

## Risk Assessment & Rollback

- **Load-Bearing Assumption 1**: Client-side TypeScript `validateExactClient` runs fast enough (`< 16 ms`) for 60fps live dragging on dense layouts (`~250` pieces).
  - *Break Signal*: Dragging lags when `n >= 8` sets (`> 200` pieces) are on the sheet.
  - *Pre-Decided Response*: `min_x` Sort-and-Sweep broadphase restricts narrowphase checks only to `|Δx| <= piece_width + 1.01 mm` neighbors (`~6–12` pairs instead of `30,000`); if frame time ever exceeds `12 ms`, evaluate only pairs involving the actively dragged piece during `pointermove` and run full-sheet sweep on `pointerup`.
- **Load-Bearing Assumption 2**: User locks two overlapping pieces and clicks `"Solve / Compact Remaining"`.
  - *Break Signal*: Solver cannot produce a valid layout because locked obstacles themselves violate `1.0 mm` clearance.
  - *Pre-Decided Response*: `solve_with_locked` runs `checker` on `locked_placements` up front (ignoring incomplete-set count initially) and returns an explicit `LockedPlacementsInvalid(CheckReport)` error surfaced directly in `CheckerInspector` so the user unlocks or separates the colliding pair.
- **Rollback**: Revert `POST /api/compact` in `routes.rs` and new editor/checker files in `web/src/`; Phase 3 Auto-Solver Studio continues functioning cleanly.

=== FILE: phase-05-batch-benchmark-and-dataset-analytics.md ===
---
phase: 5
title: "Batch Benchmark Runner & 1000-File Dataset Analytics"
status: pending
priority: P1
effort: "2h"
dependencies: [4]
---

# Phase 5: Batch Benchmark Runner & 1000-File Dataset Analytics

## Goal

Implement the 1000-file Dataset Analytics engine and interactive SSE Batch Benchmark Runner across `data/ITHackathon/train/set_000000.json`..`set_000999.json` in `crates/nesting-server` and `web/`, enabling live corpus evaluation, per-file inspection in the CAD Studio, and CSV/JSON benchmark export for `01 - Hồ sơ đăng ký`.

## Requirements

- **Functional**:
  - **Dataset Corpus Analytics (`GET /api/datasets/analytics`)**:
    - Parallel `rayon` scan of all available `train/set_*.json` files (`1000` files scanned in `< 200 ms`, cached in `AppState`), computing:
      - Total files, sheet dimension breakdown (`L x W`), piece-types-per-set distribution (`min/median/max` + histogram buckets), total-pieces-per-set distribution (`9..40`), vertex-count-per-polygon distribution (`4..96`), circle count, single-set area `A_set` (`mm²`) distribution, and theoretical upper bound `n_max = floor(L*W / A_set)` distribution.
  - **Interactive Batch Benchmark Runner**:
    - `POST /api/benchmark/start` (`{ limit, offset, stride, per_file_budget_ms }`), `GET /api/benchmark/{bench_id}/events` (SSE streaming `file_done` and final `summary`), and `POST /api/benchmark/{bench_id}/stop`.
    - Every benchmarked file runs `nesting_core::solver::solve` followed immediately by `nesting_core::checker::validate_exact`, recording `{ filename, piece_types, total_pieces_per_set, theoretical_max_sets, achieved_sets, waste_area_mm2, utilization_pct, elapsed_ms, min_clearance_mm, valid }`.
    - Web UI **Benchmark & Analytics Tab**:
      - Visual SVG distribution charts (histograms for Pieces/Set, Vertices/Piece, `n_max`, and Benchmark Utilization `%` / Runtime `ms`).
      - Quick presets (**Smoke 20 Stratified**, **Sample 100 Stratified**, **Full 1000 Corpus**) + per-file time budget selector (`0.5s`, `1s`, `2s`, `5s`, `15s`), live progress bar, Stop Batch button, aggregate KPI cards (`Valid Pass Rate %`, `Total Complete Sets`, `Mean / Median Utilization %`, `Mean Waste Area`, `P50 / P95 Solve Time ms`), sortable results table with **"Open in CAD Studio"** click action (loads both `input.json` and the benchmarked `placements` directly onto the SVG canvas!), and **Export CSV / JSON** buttons.
- **Non-Functional**:
  - Benchmark coordinator shares the global heavy-compute lock in `JobManager` so a batch run and a single-file 115s solve never contend simultaneously for `rayon` threads.

## Architecture & Data Flow

```text
data/ITHackathon/train/set_000000..000999.json
   │
   ├─► GET /api/datasets/analytics ──► rayon::par_iter (< 200 ms, cached OnceLock) ──► DatasetAnalyticsSummary
   │                                                                                        │
   └─► POST /api/benchmark/start { limit, offset, stride, per_file_budget_ms }              ▼
         │                                                                        Analytics Histograms UI
         ▼
   BenchmarkRunner (checks cancel_flag between & inside files)
     for each file: solver::solve() -> checker::validate_exact() -> emit SSE `file_done`
     on finish/stop: compute mean/median/p95 KPIs -> emit SSE `summary`
         │
         ▼
   BenchmarkView.tsx (live KPI table, utilization histogram, "Open in CAD Studio", Export CSV/JSON)
```

## Files to Create / Modify

- Create: `crates/nesting-server/src/benchmark.rs` — `DatasetAnalyticsSummary` parallel `rayon` scanner + `BenchmarkJob` runner streaming `BenchmarkEvent` frames and retaining per-file `SolutionOutput` snapshots for click-to-inspect in CAD Studio.
- Modify: `crates/nesting-server/src/state.rs` & `crates/nesting-server/src/routes.rs` — Register `/api/datasets/analytics`, `/api/benchmark/start`, `/api/benchmark/{bench_id}/events`, `/api/benchmark/{bench_id}/stop`, and `/api/benchmark/{bench_id}/result/{filename}` (to open a benchmarked placement in the CAD editor).
- Modify: `web/src/types/nesting.ts` & `web/src/api/client.ts` — Add `DatasetAnalyticsSummary`, `BenchmarkFileRow`, `BenchmarkSummary`, REST fetchers, and SSE benchmark stream client.
- Create: `web/src/components/AnalyticsCharts.tsx` — Lightweight zero-dependency SVG histogram & distribution cards for dataset complexity and benchmark utilization/runtime.
- Create: `web/src/components/BenchmarkWorkspace.tsx` — Corpus analytics overview, batch controls (Smoke 20 / Stratified 100 / Full 1000), live SSE progress & KPI summary, sortable per-file table with `"Open in CAD Studio"`, and CSV/JSON exporter.
- Modify: `web/src/App.tsx` — Add top navigation switcher (`CAD Nesting Studio` | `Batch Benchmark & 1000-File Analytics`) preserving active layout state across tab switches.

## Tasks & Steps

- [ ] Implement `DatasetAnalyticsSummary::compute(dataset_dir)` in `crates/nesting-server/src/benchmark.rs` using `rayon::par_iter` with graceful empty-state response (`available: false`) if `data/ITHackathon/train` is missing.
- [ ] Implement `BenchmarkJob` SSE streaming in `benchmark.rs` & `routes.rs` enforcing `validate_exact` on every solved file, computing P50/P95 runtime and mean/median utilization, and storing per-file placements in memory (`<= 1000` solutions `~15 MB` RAM) for instant `"Open in CAD Studio"` loading.
- [ ] Add backend tests in `crates/nesting-server` testing `/api/datasets/analytics` and a 3-file mini batch benchmark SSE lifecycle + stop signal.
- [ ] Build `AnalyticsCharts.tsx` and `BenchmarkWorkspace.tsx` in `web/src/components/` with pure SVG histograms (zero bloated charting libraries), CSV/JSON download helpers, and `"Open in CAD Studio"` callback loading `{ problem, placements }` into the CAD canvas.
- [ ] Integrate the workspace view switcher in `web/src/App.tsx` and verify TypeScript & Vitest suites pass.

## Verification

```powershell
# 1. Run backend analytics & batch benchmark SSE integration tests
cargo test -p nesting-server -- --nocapture

# 2. Typecheck, test, and build Web Studio with Benchmark & Analytics workspace
pnpm --dir web exec tsc --noEmit
pnpm --dir web test --run
pnpm --dir web build

# 3. Live verification of 1000-file analytics speed (< 1s) against local server
$existing = Get-NetTCPConnection -LocalPort 3001 -ErrorAction SilentlyContinue
if ($existing) { Stop-Process -Id $existing.OwningProcess -Force }
$srv = Start-Process -FilePath "./target/debug/nesting-server.exe" -PassThru -NoNewWindow
try {
  Start-Sleep -Seconds 1
  $analytics = Invoke-RestMethod -Uri "http://127.0.0.1:3001/api/datasets/analytics"
  Write-Output "Files analyzed: $($analytics.total_files)"
  if ($analytics.available -and $analytics.total_files -ne 1000) { throw "Expected 1000 training files!" }
} finally {
  if ($srv -and !$srv.HasExited) { Stop-Process -Id $srv.Id -Force }
}
```

- **Expected Output**:
  - `cargo test -p nesting-server` passes analytics & batch SSE tests.
  - `/api/datasets/analytics` analyzes all `1000` official training files (`set_000000.json`..`set_000999.json`) and returns exact piece/vertex/`A_set` histograms.
  - Frontend build succeeds cleanly with zero errors.

## Risk Assessment & Rollback

- **Load-Bearing Assumption 1**: Retaining `1000` `SolutionOutput` objects in server RAM for `"Open in CAD Studio"` fits comfortably in memory.
  - *Break Signal*: Memory usage grows abnormally if stress tests contain tens of thousands of circles per file.
  - *Pre-Decided Response*: Cap retained in-memory placement snapshots to the most recent benchmark run (`overwrite on new run`) and skip caching raw vertices only for synthetic files exceeding `5,000` placements (normal garment layouts have `30..300` placements = `< 20 KB` each, `< 20 MB` total for all 1000 files).
- **Rollback**: Remove `benchmark.rs`, `AnalyticsCharts.tsx`, and `BenchmarkWorkspace.tsx`, reverting `routes.rs` and `App.tsx` to Phase 4 state.

=== FILE: phase-06-responsible-ai-compliance-and-delivery.md ===
---
phase: 6
title: "Responsible AI Drawer, OSS Compliance & Competition Packaging"
status: pending
priority: P1
effort: "1.5h"
dependencies: [4, 5]
---

# Phase 6: Responsible AI Drawer, OSS Compliance & Competition Packaging

## Goal

Complete the Responsible AI & Compliance Drawer (satisfying Điều 10, 11, 15, 22 — Tie-breaker #3), unify single-binary production static serving (`nesting-server` serving `web/dist`), generate preliminary benchmark statistics for `01 - Hồ sơ đăng ký` (Section B3/B5), and write the submission-ready `README.md`.

## Requirements

- **Functional**:
  - **Responsible AI & Compliance Drawer (`ComplianceDrawer.tsx` + `GET /api/compliance`)**:
    - **AI Transparency & Provenance (Điều 10.3)**: Explicit visual labeling distinguishing *AI Metaheuristic Auto-Solver* placements, *Human-in-the-Loop Manual/Locked* overrides, and *Deterministic IEEE-754 Mathematical Checker* verdicts, plus live provenance metadata on exported/active solutions (`solver_mode`, `seed`, `locked_piece_count`, `safety_gap_mm: 1.005`, `checker_eps_mm: 1e-6`, `verified_min_clearance_mm`, `verified_max_rigid_error_mm`).
    - **Human-in-the-Loop Oversight & Fallback (Điều 10.3)**: Interactive checklist & live state indicator confirming operator powers (Stop Solver Anytime, Lock/Move/Rotate Pieces, Compact Remaining, Revert/Undo, Safe Empty `{"placements": []}` Fallback).
    - **Zero-PII & Data Minimization (Điều 11)**: Auditable privacy disclosure confirming zero personal data collection, zero cookies/analytics/telemetry, zero external API calls, and 100% local `127.0.0.1` geometric coordinate processing.
    - **Anti-Cheat Integrity Attestation**: Displays verified `nesting-cli` zero-network dependency status and zero test-case filename/hash fingerprinting architecture.
    - **Third-Party OSS License Inventory (Điều 22)**: Complete, machine-extracted attribution table of all Rust crates (`Cargo.lock` via `cargo metadata`) and frontend packages (`web/package.json`) with exact versions, permissive licenses (`MIT`, `Apache-2.0`, `BSD`, `ISC`), and official training dataset attribution (`miqua2308/ITHackathon`).
  - **Single-Command Demo Packaging & Competition Deliverables (Điều 12 & Hồ sơ 01)**:
    - Configure `nesting-server` to serve `web/dist` automatically at `http://127.0.0.1:3001/` so judges can run the entire full-stack CAD Studio from one native release binary (`cargo run --release -p nesting-server`), alongside a clean Windows PowerShell launcher `scripts/start-studio.ps1` that checks for stale port `3001` processes cleanly.
    - Generate `docs/oss-licenses.json` (embedded into `nesting-server` via `include_str!`) and run a reproducible stratified benchmark (`100` files across `set_000000..set_000990` via `nesting-cli bench`) recording verified metrics into `docs/benchmark-summary.md` ready to paste directly into Section B3 & B5 of `01 - Hồ sơ đăng ký`.
    - Author root `README.md` covering architecture, mathematical guarantees, Final Round extension seam (Điều 9), offline CLI usage, Web CAD Studio setup/demo guide, benchmark summary, and Responsible AI / OSS license compliance.

## Architecture & Data Flow

```text
scripts/generate-licenses.ps1 (cargo metadata + pnpm licenses)
   │
   ▼
docs/oss-licenses.json ──(include_str!)──► crates/nesting-server (/api/compliance + static web/dist fallback)
                                                  │
                                                  ▼
                                      ComplianceDrawer.tsx (Điều 10, 11, 15, 22)
                                       ├── AI Transparency & Solution Provenance Badge
                                       ├── HITL Override Status (Locked / Manual / Auto counts)
                                       ├── Zero-PII & Zero-Network Anti-Cheat Proof
                                       └── Searchable Rust + NPM + Dataset License Table
```

## Files to Create / Modify

- Create: `scripts/generate-licenses.ps1` — Deterministic PowerShell script extracting Rust workspace direct/transitive crate licenses (`cargo metadata --format-version 1`) and `web` package licenses into `docs/oss-licenses.json`, failing if any GPL/AGPL copyleft or unknown license contaminates the build.
- Create: `docs/oss-licenses.json` — Machine-generated OSS license inventory.
- Modify: `crates/nesting-server/src/routes.rs` & `crates/nesting-server/src/main.rs` — Add `GET /api/compliance` serving embedded `oss-licenses.json` + solver safety constants, and verify SPA static serving of `web/dist` at `/`.
- Create: `web/src/components/ComplianceDrawer.tsx` — Slide-over Responsible AI & Compliance Drawer covering Điều 10.3, 11, 15, 22 with searchable OSS license table and live solution provenance card.
- Modify: `web/src/App.tsx` — Add persistent header AI-Transparency status pill & `"Responsible AI & Compliance"` drawer trigger button.
- Create: `scripts/start-studio.ps1` — Deterministic build & launch script (verifies `web/dist`, checks port `3001` cleanly, runs `nesting-server --release`).
- Create: `docs/benchmark-summary.md` — Verified 100-file stratified benchmark results (100% pass rate, utilization %, `WA`, runtime P50/P95) formatted for `01 - Hồ sơ đăng ký` Sections B3 & B5.
- Create: `README.md` — Complete competition documentation (Setup, Offline CLI, Web CAD Studio Demo Script, Exact IEEE-754 Math & Anytime Solver Architecture, Điều 9 Final Round Extension Seam, and Điều 10/11/22 Compliance Summary).

## Tasks & Steps

- [ ] Write and run `scripts/generate-licenses.ps1` to generate `docs/oss-licenses.json` and assert 100% permissive OSS license compliance (MIT / Apache-2.0 / BSD / ISC / Unicode-3.0).
- [ ] Implement `GET /api/compliance` in `crates/nesting-server/src/routes.rs` and configure `ServeDir::new("web/dist")` fallback in `main.rs` so `http://127.0.0.1:3001/` serves the full production Web Studio.
- [ ] Build `web/src/components/ComplianceDrawer.tsx` and wire the header AI-Transparency provenance badge (`AI Auto-Solved` vs `Human-Assisted (K Locked)` vs `Manual Edited`, always paired with `IEEE-754 Verified`) in `web/src/App.tsx`.
- [ ] Build release binaries (`pnpm --dir web build` and `cargo build --release --workspace`) and run a 100-file stratified benchmark (`stride = 10` across `set_000000..set_000990`, `--time-limit-secs 2`) via `nesting-cli bench`, saving verified metrics into `docs/benchmark-summary.md`.
- [ ] Create `scripts/start-studio.ps1` and comprehensive `README.md` verifying every command, link, and file path against the live workspace.

## Verification

```powershell
# 1. Regenerate & audit OSS license manifest (fails on missing or copyleft licenses)
pwsh -NoProfile -File scripts/generate-licenses.ps1

# 2. Full workspace release build & complete test suite (Rust + Frontend)
pnpm --dir web exec tsc --noEmit
pnpm --dir web test --run
pnpm --dir web build
cargo test --workspace --release
cargo build --workspace --release

# 3. Run 100-file stratified official dataset benchmark & assert 100% Exact Checker pass rate
./target/release/nesting-cli.exe bench data/ITHackathon/train -o target/tmp/bench_100.json --csv target/tmp/bench_100.csv --limit 100 --stride 10 --time-limit-secs 2
$report = Get-Content target/tmp/bench_100.json | ConvertFrom-Json
if ($report.invalid_files -ne 0) { throw "Checker failure detected in benchmark!" }
Write-Output "100-file benchmark valid: $($report.valid_files)/$($report.total_files), mean util: $($report.mean_utilization_pct)%"

# 4. Verify single-binary production Studio serves both SPA HTML (/) and /api/compliance cleanly on port 3001
$existing = Get-NetTCPConnection -LocalPort 3001 -ErrorAction SilentlyContinue
if ($existing) { Stop-Process -Id $existing.OwningProcess -Force }
$srv = Start-Process -FilePath "./target/release/nesting-server.exe" -PassThru -NoNewWindow
try {
  Start-Sleep -Seconds 1
  $html = Invoke-WebRequest -Uri "http://127.0.0.1:3001/" -UseBasicParsing
  $comp = Invoke-RestMethod -Uri "http://127.0.0.1:3001/api/compliance"
  if ($html.StatusCode -ne 200 -or $comp.rust_crates.Count -lt 1) { throw "Production Studio smoke check failed!" }
} finally {
  if ($srv -and !$srv.HasExited) { Stop-Process -Id $srv.Id -Force }
}
```

- **Expected Output**:
  - `generate-licenses.ps1` exits `0` and writes `docs/oss-licenses.json` with zero non-permissive dependencies.
  - All Rust workspace tests (`nesting-core`, `nesting-server`) and Web Vitest tests pass in `--release` mode.
  - `bench_100.json` achieves `100/100` valid complete-set outputs (`0` invalid, `0` timeouts) with summary metrics recorded in `docs/benchmark-summary.md`.
  - `nesting-server.exe` serves both the production CAD Studio UI (`HTTP 200`) and `/api/compliance` on `127.0.0.1:3001`, then shuts down cleanly with zero leftover background processes.

## Risk Assessment & Rollback

- **Load-Bearing Assumption 1**: `nesting-server.exe` resolves `web/dist` whether launched from workspace root or `scripts/start-studio.ps1`.
  - *Break Signal*: Launching binary from `target/release` working directory returns `404` on `/`.
  - *Pre-Decided Response*: Resolve `WEB_DIST_DIR` env var first, falling back to `./web/dist` then executable-relative `../../web/dist`, logging the resolved static path clearly at startup.
- **Load-Bearing Assumption 2**: Transitive dependency introduces an unexpected non-permissive license before submission.
  - *Break Signal*: `scripts/generate-licenses.ps1` exits non-zero naming a non-MIT/Apache/BSD/ISC crate or npm package.
  - *Pre-Decided Response*: Replace or feature-trim the offending dependency immediately before finalizing `Cargo.lock` / `pnpm-lock.yaml`.
- **Rollback**: Remove `ComplianceDrawer.tsx`, `scripts/`, `docs/`, and `README.md`, reverting `nesting-server` static fallback while preserving all solver, CLI, CAD editor, and benchmark functionality.
