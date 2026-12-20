# Anonymized Plan — Candidate B

=== FILE: plan.md ===
---
title: "IT Hackathon 2026 — CAD Nesting Studio & Rust Garment Marker Engine"
description: "Vertical-slice implementation plan for a high-performance Rust 2D irregular garment nesting engine, zero-network offline CLI, local SSE streaming backend, and React/TypeScript interactive CAD Nesting Studio."
status: pending
priority: P1
effort: 18h
branch: main
tags: [feature, rust, react, cad, optimization, geometry, critical]
blockedBy: []
blocks: []
created: 2026-12-19
---

# CAD Nesting Studio & Rust Garment Marker Engine

## Overview

Full-stack Web CAD Nesting Studio paired with a pure-Rust native geometry/optimization engine (`nesting-core`), a zero-network standalone evaluation CLI (`nesting-cli`), and a local loopback HTTP/SSE server (`nesting-server`). Ordered vertical-slice-first to guarantee a 100% compliant, checker-verified Preliminary Round submission ahead of `2026-12-20 23:59 GMT+7` while delivering 100% of the requested studio, benchmark, and Responsible AI scope.

## Scope Challenge

- **Existing code**: Empty workspace (`F:\Nam\UIT\IU Hackathon 2026`); verified toolchain (`rustc 1.91.1`, `cargo 1.91.1`, `node v26.7.0`, `pnpm 10.33.2`, Windows 11 `pwsh`).
- **Requested scope**: Rust core solver + offline CLI (single & 1000-file batch), local Rust HTTP/SSE server, React + TypeScript + Vite + Tailwind CAD Nesting Studio (live `5s/30s/115s` auto-solver, exact IEEE-754 `ε = 1e-6 mm` visual checker, `+Y`-up interactive drag/`0°..360°` rotate/lock + `"Solve / Compact Remaining"`, 1000-file `miqua2308/ITHackathon` benchmark analytics, Điều 10/11/15/22 compliance drawer, `README.md`).
- **Complexity**: 3 Rust crates (`nesting-core`, `nesting-cli`, `nesting-server`) + 1 Vite React frontend (`web/`) across 6 vertical-slice phases; justified by strict zero-network CLI isolation vs live HTTP/SSE studio streaming while sharing one IEEE-754 geometry core.
- **Selected mode**: `HOLD SCOPE` (100% requested scope delivered; zero unrequested auth, cloud DB, Docker, or billing bloat).

## Acceptance Criteria

- **Exact Checker Parity**: `nesting-core::checker` enforces complete-set multiplicity, $SO(2)$ Procrustes rigid-fit $\hat{Q}$ ($\det(\text{Rot}) = +1$, $\|Q_i - \hat{Q}_i\|_2 \le 10^{-6}\text{ mm}$), sheet bounds $[-\varepsilon, L+\varepsilon] \times [-\varepsilon, W+\varepsilon]$, and exact Euclidean gap $\ge 1.0 - 10^{-6}\text{ mm}$ across polygons (including concave hollows/collinear edges) and true circles.
- **Solver & Anti-Cheat**: Zero network dependencies in `nesting-core`/`nesting-cli`, zero input fingerprinting, safety margins (`g_safe = 1.005 mm`, `δ_sheet = 0.005 mm`), 12-decimal coordinate output, mandatory final exact-checker gate, and hard stop `< 120s`.
- **Interactive CAD & Live Streaming**: SSE progress streaming (`n`, `WA`, utilization %, elapsed ms), `+Y`-up to SVG rendering without reflection/winding inversion, zero-drift `(tx, ty, theta)` pose editing, piece/set locking, and `"Solve / Compact Remaining"`.
- **Benchmark & Compliance**: Automated analytics/benchmarking across `train/set_000000.json`..`set_000999.json`, in-app Responsible AI & OSS license drawer (Điều 10, 11, 15, 22), and Section B3/B5-ready `README.md`.

## Extension Trace (Final Round — Điều 9 Inheritance)

- **Credible Final Round Variant**: Fabric defect/forbidden zones (`defect_zones`: arbitrary polygons/circles on the sheet) + fabric grainline orientation rules (`GrainlineRule`: restricted angles / tilt tolerance per piece).
- **Stable Contracts**: `PlacementOutput` JSON & 12-decimal serializer, $SO(2)$ Procrustes $\hat{Q}$ math, 1D capsule-scanline `forbidden_x_intervals` collision math, SSE `SolverProgressEvent` stream, and `coords.ts` math-to-SVG boundary conversion.
- **Pieces That Change**: `ProblemInput` & `PieceSpec` gain `#[serde(default)]` optional `defect_zones` / `grainline` fields; `checker.rs` adds `DefectZoneOverlap` & `GrainlineViolation`; `StripWorld` seeds defect shapes as static obstacles (`required_gap_mm = 0.0`) and filters `PiecePrototype` angle slices; `CadCanvas.tsx` renders hatched defect zones.
- **Concrete Proof Check**: `StripWorld` already accepts pre-seeded static `ObstacleItem { shape, required_gap_mm }` entries and per-piece angle slices `&[f64]` for HITL locked-piece compaction, proven by `respects_static_obstacles_and_restricted_rotation_angles` in Phase 2 without speculative plugin registries.

## Phases

| Phase | Name | Effort | Status |
|-------|------|--------|--------|
| 1 | [Workspace Bootstrap, Exact IEEE-754 Checker & Vertical CLI](./phase-01-core-checker-and-vertical-cli.md) | 3h | Pending |
| 2 | [High-Performance Exact-Clearance Hybrid Nesting Engine](./phase-02-hybrid-nesting-solver.md) | 4h | Pending |
| 3 | [Local HTTP/SSE Server & Live Auto-Solver Studio](./phase-03-streaming-server-and-live-studio.md) | 3.5h | Pending |
| 4 | [Interactive Semi-Automatic CAD Editor & HITL Override](./phase-04-interactive-cad-editor-hitl.md) | 3.5h | Pending |
| 5 | [1000-File Batch Benchmark Runner & Dataset Analytics](./phase-05-batch-benchmark-and-analytics.md) | 2.5h | Pending |
| 6 | [Responsible AI Drawer, OSS Attribution & Packaging](./phase-06-responsible-ai-compliance-and-packaging.md) | 1.5h | Pending |

## Key Dependencies

- **Phase DAG**: `Phase 1 -> Phase 2 -> Phase 3 -> Phase 4 -> Phase 5 -> Phase 6` (strict vertical slices; shippable CLI at Phase 1/2, shippable Web Studio at Phase 3).
- **Toolchain**: Rust `1.91.1` (`cargo`), Node `v26.7.0`, `pnpm 10.33.2`, Git, PowerShell `pwsh` on Windows 11.
- **Official Dataset**: `https://github.com/miqua2308/ITHackathon.git` (`1000` training files cloned into gitignored `data/ithackathon/`).

=== FILE: phase-01-core-checker-and-vertical-cli.md ===
---
phase: 1
title: "Workspace Bootstrap, Exact IEEE-754 Checker & Vertical CLI"
status: pending
priority: P1
effort: "3h"
dependencies: []
---

# Phase 1: Workspace Bootstrap, Exact IEEE-754 Checker & Vertical CLI

## Goal

Deliver a compiling, zero-network Rust workspace containing the complete IEEE-754 official competition checker (`ε = 1e-6 mm`), 12-decimal output serializer, fast baseline complete-set packer, and a standalone `nesting-cli` (`solve` and `verify`) producing 100% valid `placements.json` end-to-end.

## Requirements

- **Functional**:
  - Parse official input JSON (`L`, `W` positive integers; `<= 30` piece types; `sum(quantity) <= 40`; polygons `3..=256` CCW vertices with area `> 0`, optional concavity and collinear consecutive edges; circles with integer `radius >= 1`).
  - Serialize output JSON (`{"placements": [...]}`) with every coordinate formatted to `12` fixed decimal places (`>= 9` decimals, `-0.0` normalized to `0.000000000000`), supporting empty `{"placements": []}` (`n = 0`, `WA = L * W`).
  - Implement exact IEEE-754 vector verification (`ε = 1e-6 mm`):
    1. Complete-set validation: every distinct `set_id` present in `placements` contains the exact `quantity` of every declared piece type; zero unknown `piece_id`s or partial sets.
    2. Proper rigid transform reconstruction ($\det(\text{Rot}(\theta)) = +1$, reflections and scaling rejected): compute vertex centroids $\bar{P}, \bar{Q}$, complex cross-covariance $C = \sum (p_{ix} q_{ix} + p_{iy} q_{iy})$, $S = \sum (p_{ix} q_{iy} - p_{iy} q_{ix})$, $(\cos\theta, \sin\theta) = (C, S)/\text{hypot}(C, S)$, $\hat{Q}_i = \bar{Q} + \text{Rot}(\theta)(P_i - \bar{P})$, requiring $\|Q_i - \hat{Q}_i\|_2 \le 10^{-6}\text{ mm}$ for all $i$.
    3. Evaluate all boundary and pairwise clearance checks strictly on $\hat{Q}$ (and exact input `radius` at submitted `center` for circles).
    4. Sheet containment inside $[-\varepsilon, L + \varepsilon] \times [-\varepsilon, W + \varepsilon]$.
    5. Exact Euclidean minimum distance $\ge 1.0 - 10^{-6}\text{ mm}$ across all pairs (polygon-polygon including solid interior containment & concave pockets, polygon-circle using true disk geometry, circle-circle), emitting `closest_a` and `closest_b` coordinates for every violation.
  - Ship a baseline shelf bounding-box complete-set packer gated by `checker::validate_exact` (falling back to `{"placements": []}` if `n = 0`) and expose `nesting-cli solve` and `nesting-cli verify`.
- **Non-Functional**:
  - `nesting-core` and `nesting-cli` must have **zero network crates** in their dependency tree.
  - All floating-point calculations run in deterministic `f64` IEEE-754 arithmetic.

## Architecture & Data Flow

```text
Input JSON ──► model::ProblemInput::from_json() [schema + CCW/radius invariants]
                     │
                     ▼
        solver::solve_baseline(&input, budget) [g_safe = 1.005 mm, δ_sheet = 0.005 mm]
                     │
                     ▼
        precision::quantize_12dp(&candidate) ──► checker::validate_exact(&input, &quantized)
                                                         │
                                     ┌───────────────────┴───────────────────┐
                                   Valid                                  Invalid
                                     │                                       │
                                     ▼                                       ▼
                        Emit 12-decimal placements.json          Fallback {"placements": []}
```

## Files to Create / Modify

- Create: `.gitignore`
- Create: `Cargo.toml`
- Create: `crates/nesting-core/Cargo.toml`
- Create: `crates/nesting-core/src/lib.rs`
- Create: `crates/nesting-core/src/model.rs`
- Create: `crates/nesting-core/src/precision.rs`
- Create: `crates/nesting-core/src/geometry.rs`
- Create: `crates/nesting-core/src/checker.rs`
- Create: `crates/nesting-core/src/solver/mod.rs`
- Create: `crates/nesting-cli/Cargo.toml`
- Create: `crates/nesting-cli/src/main.rs`
- Create: `crates/nesting-server/Cargo.toml`
- Create: `crates/nesting-server/src/main.rs`
- Create: `data/samples/trouser_basic.json`
- Create: `data/samples/mixed_circles_concave.json`
- Create: `data/samples/oversized_impossible.json`

## Tasks & Steps

- [ ] Initialize `.gitignore` (excluding `/target`, `/web/node_modules`, `/web/dist`, `/data/ithackathon`, `/benchmarks/*.csv`) and root `Cargo.toml` workspace (`members = ["crates/nesting-core", "crates/nesting-cli", "crates/nesting-server"]`, `resolver = "2"`, `[profile.release]` with `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`).
- [ ] Define domain contracts in `crates/nesting-core/src/model.rs`: `ProblemInput`, `PieceSpec`, `PieceShape` (`Polygon { vertices: Vec<[f64; 2]> }` | `Circle { radius: f64 }`), `PlacementOutput`, `PlacedPiece`, `PlacementPose { tx: f64, ty: f64, theta_rad: f64 }`, `ValidationReport`, and `GeometricViolation` (carrying offending indices, `set_id`, `piece_id`, measured error/distance, and `closest_a`/`closest_b` 2D points).
- [ ] Add input structural validator in `model.rs`: enforce `L >= 1`, `W >= 1`, `1 <= pieces.len() <= 30`, `sum(quantity) <= 40`, polygon `3..=256` finite distinct consecutive vertices with positive signed shoelace area (CCW) and zero non-adjacent edge self-intersections, and circle integer `radius >= 1.0`.
- [ ] Implement `crates/nesting-core/src/precision.rs`: `EPS = 1e-6_f64`, `G_SAFE = 1.005_f64`, `SHEET_INSET = 0.005_f64`, `format_coord_12(v: f64)` normalizing `if v.abs() < 0.5e-13 { 0.0 } else { v }` to `{:.12}`, custom `serde` serializers for `[f64; 2]` and `Vec<[f64; 2]>`, and a round-trip helper that parses or quantizes emitted coordinates to exact 12-decimal `f64` values before running the final checker gate.
- [ ] Implement exact 2D computational geometry primitives in `crates/nesting-core/src/geometry.rs`:
  - `polygon_signed_area(&[[f64; 2]]) -> f64` (shoelace formula; `C1` circles use `std::f64::consts::PI * r * r` for `A_set`).
  - `closest_points_point_segment(p, a, b) -> ([f64; 2], f64)` and `closest_points_seg_seg(a0, a1, b0, b1) -> ([f64; 2], [f64; 2], f64)` handling exact orientation crossings (`dist = 0.0`, exact intersection point) and collinear overlaps.
  - `point_in_polygon_inclusive(p, vertices) -> PointContainment` checking `closest_points_point_segment(p, e0, e1).1 == 0.0` (`OnBoundary`) first, then Dan Sunday winding number (`Inside` if `wn != 0`, safe on horizontal and collinear edges).
- [ ] Implement `crates/nesting-core/src/checker.rs` matching the official IEEE-754 specification:
  - Validate empty placements (`is_valid = true`, `complete_sets = 0`, `waste_area_mm2 = (L * W) as f64`).
  - Group placements by `set_id`, verifying exact per-piece `quantity` for every present `set_id`.
  - Fit proper $SO(2)$ rigid transform `(cos_theta, sin_theta, tx, ty)` via vertex centroids and `(C, S)` cross-covariance; compute `q_hat` vertices; flag `RigidFitError` if any vertex exceeds `1e-6 mm` or `(C, S)` is zero.
  - Verify sheet bounds `[ -1e-6, L as f64 + 1e-6 ] x [ -1e-6, W as f64 + 1e-6 ]` on `q_hat` vertices and `center ± radius`.
  - Verify pairwise clearance `>= 1.0 - 1e-6 mm` using AABB broad-phase (`expand_by(1.0)`) + exact narrow-phase (`poly_poly`, `poly_circle`, `circle_circle`) returning exact `closest_a`, `closest_b`, and `distance_mm`.
- [ ] Implement baseline complete-set shelf packer in `crates/nesting-core/src/solver/mod.rs` using `G_SAFE = 1.005 mm` and `SHEET_INSET = 0.005 mm`: pack complete sets sequentially by decreasing piece AABB height into horizontal shelves, committing set `k` only after 12-decimal quantization passes `checker::validate_exact`.
- [ ] Build `crates/nesting-cli/src/main.rs` with `clap` subcommands:
  - `solve --input <PATH> --output <PATH> [--time-limit-secs 110]`
  - `verify --input <PATH> --placements <PATH> [--json]` (exits code `0` on valid, non-zero on geometric or set violation, printing `n`, `WA`, `utilization_pct`, and detailed violations).
- [ ] Add minimal compiling stub in `crates/nesting-server/src/main.rs` and create three deterministic sample fixtures in `data/samples/` (`trouser_basic.json`, `mixed_circles_concave.json`, `oversized_impossible.json`) plus comprehensive unit tests in `checker.rs` and `geometry.rs` covering reflection rejection (`det = -1`), scaling rejection, collinear edges, concave C-pocket valid nesting vs solid-wall containment failure, true circle-to-edge `< 1 mm` rejection, boundary touch (`x = 0`, `x = L`), and partial-set rejection.

## Verification

Run from `F:\Nam\UIT\IU Hackathon 2026` in `pwsh`:

```powershell
cargo test --workspace
cargo tree -p nesting-cli
cargo run --release -p nesting-cli -- solve --input data/samples/mixed_circles_concave.json --output target/sample_out.json --time-limit-secs 5
cargo run --release -p nesting-cli -- verify --input data/samples/mixed_circles_concave.json --placements target/sample_out.json
cargo run --release -p nesting-cli -- solve --input data/samples/oversized_impossible.json --output target/impossible_out.json --time-limit-secs 2
cargo run --release -p nesting-cli -- verify --input data/samples/oversized_impossible.json --placements target/impossible_out.json
```

Expected pass criteria:
- `cargo test --workspace` passes 100% of geometry, serialization, and adversarial checker tests (`0 failed`).
- `cargo tree -p nesting-cli` contains zero networking crates (`tokio`, `hyper`, `reqwest`, `mio`, `socket2` absent).
- `sample_out.json` contains 12-decimal coordinates and `verify` exits `0` reporting `VALID` with `n >= 1`.
- `impossible_out.json` equals `{"placements":[]}` and `verify` exits `0` reporting `VALID` with `n = 0, WA = L * W`.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *12-decimal coordinate rounding preserves $SO(2)$ Procrustes fit within `1e-6 mm`*: Truncation error is `<= 0.5e-12 mm` per coordinate (`<= 7.1e-13 mm` Euclidean), 6 orders of magnitude below `1e-6 mm`. *Observable break signal*: `RigidFitError` on extreme-aspect polygons during unit tests. *Response*: Quantize candidate coordinates to 12 decimals *prior* to running the final in-solver `checker::validate_exact` gate so any drift is caught before emission.
  2. *Input polygons may contain collinear consecutive vertices*: *Observable break signal*: Winding-number parity flip on horizontal collinear edges. *Response*: Check exact boundary segment distance `== 0.0` before strict asymmetrically-bounded upward/downward winding comparisons, tested explicitly with collinear fixtures.
- **Rollback**: Remove `crates/`, `data/samples/`, and `Cargo.toml` to restore clean workspace state, or `git checkout -- crates/ Cargo.toml` once initialized.

=== FILE: phase-02-hybrid-nesting-solver.md ===
---
phase: 2
title: "High-Performance Exact-Clearance Hybrid Nesting Engine"
status: pending
priority: P1
effort: "4h"
dependencies: [1]
---

# Phase 2: High-Performance Exact-Clearance Hybrid Nesting Engine

## Goal

Upgrade `nesting-core::solver` from shelf bounding-box packing to an industrial-grade, multi-core irregular nesting engine featuring rotating-calipers MABR alignment, exact 1D capsule-scanline concave pocket & circle placement, pooled multi-set interlocking, `rayon` parallel portfolio + LAHC search, bidirectional Jostle compaction, adaptive tie-breaker early exit, and the static-obstacle/angle-slice seam.

## Requirements

- **Functional**:
  - Pre-align arbitrary polygon orientations using Convex Hull + Rotating Calipers Minimum-Area Bounding Rectangle (MABR) angle $\theta_0$, generating precomputed `RotatedPiece` prototypes across $\{\theta_0 + 0^\circ, 90^\circ, 180^\circ, 270^\circ\}$, tapered garment seam offsets ($\theta_0 \pm \{3^\circ, 6^\circ, 10^\circ, 15^\circ\}$), and uniform grid angles (1 rotation for circles).
  - Implement exact 1D horizontal and vertical feasible-interval collision (`collision.rs`) with `g_safe = 1.005 mm` and `δ_sheet = 0.005 mm` using segment-capsule horizontal/vertical chord intersections + polygon scanline interior intervals—enabling smaller pieces and true circles to nest directly inside open concave pockets and left-holes without polygon-offset clipping artifacts.
  - Execute a 3-tier anytime optimization pipeline respecting `SolverConfig` (`time_limit`, `CancellationToken`, `ProgressCallback`, `SolverConstraints`):
    1. **Tier 1 (< 200 ms)**: Incremental complete-set Bottom-Left-Hole greedy pass yielding an immediate checker-verified baseline `n_best`.
    2. **Tier 2 (Parallel Portfolio)**: `rayon` multi-threaded evaluation across ordering heuristics (area, length, diameter, `0°/180°` head-to-toe pairing) and placement rules (Bottom-Left-Hole vs Gravity Contact-Snugness) on pooled `k_target = n_best + 1` complete sets.
    3. **Tier 3 (LAHC + Bidirectional Jostle Compaction)**: Mutate piece permutations/rotations and run right-to-left then left-to-right continuous Jostle slides + micro-angle nudges to compress strip length `X_max(k_target) <= L - δ_sheet`; upon success, reconstruct exact `T + Rot(θ) P` from original input vertices, verify via `checker::validate_exact`, stream `SolverProgressEvent`, increment `n_best`, and advance to `n_best + 1`.
  - Support `SolverConstraints` containing pre-seeded static `ObstacleItem { shape, required_gap_mm }` entries, locked partial/complete set placements, and optional per-piece allowed angle slices `&[f64]` (serving both Phase 4 HITL `"Solve / Compact Remaining"` and the Final Round Extension Trace).
  - Enforce early termination when `n_best == floor((L * W) / A_set)` (proven global upper bound) or on plateau convergence in auto-tiebreak mode, and guarantee exit `>= 2.0s` before hard `120s` OS limits.
- **Non-Functional**:
  - Deterministic execution given a fixed internal PRNG seed (`SplitMix64` / `XorShift64*`, zero external randomness required) and zero input fingerprinting.
  - Loop cancellation responsiveness `< 10 ms` upon `CancellationToken::cancel()` or deadline expiry.

## Architecture & Data Flow

```text
ProblemInput + SolverConstraints (locked obstacles, per-piece angle slices)
      │
      ▼
prototype::build_catalog() [Convex Hull + MABR θ_0 + Y-band indexed edges]
      │
      ├─► Tier 1: Incremental Complete-Set BL-Hole (<200ms) ──► validate_exact ──► ProgressEvent(n_0)
      │
      └─► Loop k_target = n_best + 1 (while n_best < n_upper && time_left):
            │
            ├─► Tier 2: rayon Portfolio over Pooled (k_target * P) pieces
            │             └─► collision::feasible_x_intervals() [capsule + scanline + static obstacles]
            │
            └─► Tier 3: LAHC Permutation + jostle::compact_bidirectional()
                          │
                  if X_max <= L - δ_sheet:
                          ▼
               Reconstruct Q = T + Rot(θ)P_orig ──► quantize_12dp ──► checker::validate_exact
                          │
                        Valid ──► Commit best_solution, emit ProgressEvent(k_target), k_target += 1
```

## Files to Create / Modify

- Create: `crates/nesting-core/src/collision.rs`
- Create: `crates/nesting-core/src/solver/prototype.rs`
- Create: `crates/nesting-core/src/solver/strip.rs`
- Create: `crates/nesting-core/src/solver/jostle.rs`
- Modify: `crates/nesting-core/src/geometry.rs` (add monotone-chain convex hull and rotating-calipers MABR angle)
- Modify: `crates/nesting-core/src/solver/mod.rs` (wire 3-tier solver, `CancellationToken`, `SolverProgressEvent`, `SolverConstraints`, `solve_with_constraints`)
- Modify: `crates/nesting-core/src/lib.rs` (export `collision` and solver APIs)
- Modify: `crates/nesting-cli/src/main.rs` (add `--threads`, `--early-stop / --full-budget`, and stderr progress summary)

## Tasks & Steps

- [ ] Add `convex_hull` and `minimum_area_bounding_angle` in `crates/nesting-core/src/geometry.rs` so input pieces at arbitrary initial rotations align their principal axes with the sheet `L` and `W` axes.
- [ ] Implement `crates/nesting-core/src/solver/prototype.rs`: build `RotatedPiece` structs caching centered/local rotated vertices, local AABB, $Y$-band bucketed edge segments, and exact transformation parameters `(tx, ty, theta_rad)` back to original input vertices `P`; allow callers to override candidate angles via `SolverConstraints` angle slices.
- [ ] Implement `crates/nesting-core/src/collision.rs`:
  - `forbidden_x_intervals_at_y(cand: &RotatedPiece, y: f64, obstacles: &[ObstacleItem], sheet_l: f64, sheet_w: f64)` computing exact 1D forbidden `[x_lo, x_hi]` intervals from edge-edge intersections, polygon horizontal interior scanlines, vertex-to-edge capsules (`radius = required_gap_mm`), and circle-to-edge/circle capsules (`radius = r + required_gap_mm`).
  - Symmetric `forbidden_y_intervals_at_x(...)` for exact vertical gravity settling (`slide_down` / `slide_up`).
  - Interval merge & leftmost/rightmost feasible gap finder returning exact collision-free coordinates inside `[δ_sheet, L - δ_sheet] x [δ_sheet, W - δ_sheet]`.
- [ ] Implement `crates/nesting-core/src/solver/strip.rs`:
  - `StripWorld` initialized with sheet `(L, W)` and any static `ObstacleItem`s from `SolverConstraints` (locked pieces with `required_gap_mm = G_SAFE`, or forbidden zones with `required_gap_mm = 0.0`).
  - Candidate `y`-sampling combining adaptive sheet grid levels + exact tangent `y`-levels against placed obstacle AABBs, selecting poses by configurable scoring weights (`min_x`, `contact_snugness`, `gravity_y`).
  - `complete_partial_locked_sets()` helper that places only the missing pieces of any `set_id` partially present in `SolverConstraints::locked_placements` before pooling new complete sets.
- [ ] Implement `crates/nesting-core/src/solver/jostle.rs`:
  - Multi-threaded `rayon` portfolio runner (configurable `Option<usize>` thread count so `nesting-server` can reserve 1 core for HTTP/SSE while `nesting-cli` uses all cores) polling `CancellationToken` and `deadline` every 16 inner iterations.
  - LAHC mutation loop over piece insertion order & rotation index + bidirectional Jostle compaction passes (right-wall pack toward `X_target`, then left-wall pack toward `0` with alternating `-Y`/`+Y` gravity slides and `±1°/±2°` local angle probes).
- [ ] Wire `solve_with_constraints` in `crates/nesting-core/src/solver/mod.rs`:
  - Compute `a_set` and `n_upper = ((L as f64 * W as f64) / a_set).floor() as usize`.
  - Guarantee every candidate upgrade passes 12-decimal quantization + `checker::validate_exact` before updating `best_solution` or firing `ProgressCallback`.
  - Implement early exit on `n_best >= n_upper` and optional plateau convergence (`no X_max gain > 0.5 mm` across patience window when `early_stop = true`) to win execution-time tie-breakers.
- [ ] Write unit and integration tests in `crates/nesting-core/`:
  - Concave C-pocket packing test proving a circle/small polygon packs *inside* a C-shaped piece's open pocket while preserving `>= 1.000 mm` exact clearance.
  - `0°/180°` interlocking test proving pooled 2-set packing fits `n = 2` on a tight sheet where sequential 1-by-1 bounding-box packing only fits `n = 1`.
  - Cancellation & deadline responsiveness test verifying `solve_with_constraints` stops within `< 50 ms` of a `200 ms` budget.
  - Extension-trace seam test `respects_static_obstacles_and_restricted_rotation_angles` seeding a forbidden central polygon (`required_gap_mm = 0.0`) and restricting piece rotations to `&[0.0, std::f64::consts::PI]`, asserting valid complete-set placement disjoint from the forbidden zone.

## Verification

Run from `F:\Nam\UIT\IU Hackathon 2026` in `pwsh`:

```powershell
cargo test --workspace --release
cargo run --release -p nesting-cli -- solve --input data/samples/trouser_basic.json --output target/trouser_out.json --time-limit-secs 5
cargo run --release -p nesting-cli -- verify --input data/samples/trouser_basic.json --placements target/trouser_out.json
```

Expected pass criteria:
- All unit and integration tests (including `respects_static_obstacles_and_restricted_rotation_angles`, concave pocket nesting, `0°/180°` interlocking, and deadline cancellation) pass with `0 failed`.
- `nesting-cli solve` completes well within `5.0s`, emits progress metrics (`n`, `WA`, `utilization %`, `elapsed_ms`), and `nesting-cli verify` exits `0` (`VALID`).

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *1D capsule-scanline feasible intervals stay sub-millisecond per piece placement on up to 96–256 vertex polygons*: With $Y$-band edge bucketing, only edges intersecting `[y_query - R, y_query + R]` are evaluated. *Observable break signal*: Single `k`-set construction exceeds `150 ms` on 40-piece sets with 96-vertex polygons. *Response*: Pre-filter obstacle AABBs by $Y$-band before calling `forbidden_x_intervals_at_y` and cap adaptive `y`-probes on `> 80`-vertex pieces while preserving exact edge checks.
  2. *Hard 120s competition timeout penalizes `120.001s` with `n = 0`*: *Observable break signal*: Thread pool join latency delays CLI exit near budget boundary. *Response*: Cap maximum internal deadline to `min(requested_budget, 115.0)` in CLI (`110.0s` default) and poll `Instant::now() >= deadline` inside every inner placement loop.
- **Rollback**: Revert `crates/nesting-core/src/solver/` to the Phase 1 shelf baseline (`solve_baseline`) while preserving `checker.rs` and `model.rs` contracts intact.

=== FILE: phase-03-streaming-server-and-live-studio.md ===
---
phase: 3
title: "Local HTTP/SSE Server & Live Auto-Solver Studio"
status: pending
priority: P1
effort: "3.5h"
dependencies: [1, 2]
---

# Phase 3: Local HTTP/SSE Server & Live Auto-Solver Studio

## Goal

Deliver a complete end-to-end Web CAD Nesting Studio connected to `nesting-server` over localhost HTTP + Server-Sent Events (SSE), supporting real-time Auto-Solver streaming across configurable runtime budgets (`Fast 5s`, `Balanced 30s`, `Max 115s`), live Stop & 12-decimal `placements.json` export, and visual IEEE-754 Vector Checker diagnostics directly on the `+Y`-up SVG canvas.

## Requirements

- **Functional**:
  - Implement `nesting-server` bound deterministically to `127.0.0.1:3000`:
    - `GET /api/health` returning server version, logical core count, and active job status.
    - `POST /api/validate` accepting `{ input, placements }` and returning exact `ValidationReport` from `nesting_core::checker::validate_exact` in `< 5 ms`.
    - `POST /api/solve` accepting `{ input, budget_secs, early_stop }` (auto-cancelling any prior active interactive solve job), spawning solver on a dedicated `(num_cpus - 1).max(1)` thread pool, and returning `{ job_id }`.
    - `GET /api/solve/{job_id}/events` streaming SSE events (`started`, `progress` with `n`, `waste_area_mm2`, `utilization_pct`, `elapsed_ms`, `placements`, `validation_report`, and terminal `completed` / `stopped` / `error`).
    - `POST /api/solve/{job_id}/stop` triggering `CancellationToken::cancel()` immediately while retaining the best valid complete-set layout found so far.
    - Static file fallback serving `web/dist` when present so production runs from a single command on `127.0.0.1:3000`.
  - Build `web/` (`React 19 + TypeScript + Vite + Tailwind CSS`) studio layout:
    - **Top Command Bar**: File loader (input `.json` + sample selector + import `placements.json`), runtime budget selector (`Fast 5s` / `Balanced 30s` / `Max 115s` + custom `1..115s`), `Solve`, `Stop`, `Export placements.json`, and top-level view switcher (`Studio` | `Batch Benchmark` | `Responsible AI & Compliance`).
    - **Center CAD Viewport (`CadCanvas.tsx`)**: Renders sheet `L x W` mm with `+Y`-up math to SVG coordinate projection (`y_svg = W - y_math`) without mirroring pieces or inverting CCW winding, mouse-wheel zoom-to-cursor, pan, grid rulers (`mm`), color-coded complete sets (`set_id`), true SVG `<circle>` elements for circles, and red IEEE-754 Vector Checker callouts (`OutOfBounds` halos, `RigidFitError` vertex markers, and `< 1 mm` `closest_a <-> closest_b` clearance violation dimension lines).
    - **Left Piece Catalog (`PiecePalette.tsx`)** & **Right Inspector (`SolverPanel.tsx` + `CheckerOverlay.tsx`)**: Displays `A_set`, theoretical `n_upper`, live streaming `n`, `WA` (`mm²`), `Utilization %`, elapsed timer, set-completeness checklist, and clickable violation list that pans/zooms the canvas to the offending geometry.
- **Non-Functional**:
  - Strictly loopback binding (`127.0.0.1`), `10 MB` JSON body limit, zero external CDN/font requests (works 100% offline).

## Architecture & Data Flow

```text
React Studio (web/)                                  Rust Backend (nesting-server @ 127.0.0.1:3000)
┌─────────────────────────────┐   POST /api/solve    ┌────────────────────────────────────────────┐
│ SolverPanel (5s/30s/115s)   │ ───────────────────► │ JobManager (cancels prior job, new token)  │
│ useLiveSolver (EventSource) │ ◄═══ SSE progress ══ │ rayon Pool (N-1 threads) -> nesting-core   │
│ CadCanvas (+Y math -> SVG)  │                      │   └─► ProgressCallback (verified layouts)  │
│ CheckerOverlay (ε = 1e-6)   │ ── POST /validate ─► │ checker::validate_exact (<1ms response)    │
└─────────────────────────────┘                      └────────────────────────────────────────────┘
```

## Files to Create / Modify

- Modify: `crates/nesting-server/Cargo.toml` (`axum`, `tokio`, `tower-http`, `serde`, `serde_json`, `uuid`, `tokio-stream`, `nesting-core`)
- Modify: `crates/nesting-server/src/main.rs`
- Create: `crates/nesting-server/src/state.rs`
- Create: `crates/nesting-server/src/routes.rs`
- Create: `web/package.json`
- Create: `web/tsconfig.json`
- Create: `web/vite.config.ts`
- Create: `web/index.html`
- Create: `web/src/index.css`
- Create: `web/src/main.tsx`
- Create: `web/src/App.tsx`
- Create: `web/src/types/nesting.ts`
- Create: `web/src/lib/coords.ts`
- Create: `web/src/lib/api.ts`
- Create: `web/src/lib/__tests__/coords.test.ts`
- Create: `web/src/hooks/useLiveSolver.ts`
- Create: `web/src/components/CadCanvas.tsx`
- Create: `web/src/components/SolverPanel.tsx`
- Create: `web/src/components/CheckerOverlay.tsx`
- Create: `web/src/components/PiecePalette.tsx`

## Tasks & Steps

- [ ] Implement `crates/nesting-server/src/state.rs`: `AppState` holding active interactive job mutex (`job_id`, `CancellationToken`, `broadcast::Sender<SolverEvent>`, latest snapshot so late SSE subscribers never miss fast `< 50 ms` completions) and dedicated `rayon::ThreadPool` sized to `(num_cpus - 1).max(1)`.
- [ ] Implement `crates/nesting-server/src/routes.rs` & `main.rs`:
  - Wire `/api/health`, `/api/samples` (serving `data/samples/*.json` for 1-click demo startup), `/api/validate`, `/api/solve`, `/api/solve/{job_id}/events` (SSE), and `/api/solve/{job_id}/stop`.
  - Add `tower_http::services::ServeDir::new("web/dist")` fallback + localhost CORS for Vite dev server `http://127.0.0.1:5173`.
  - Add integration tests in `crates/nesting-server/` exercising `/api/validate`, `/api/solve`, SSE completion stream, and `/stop` cancellation via `tower::ServiceExt::oneshot`.
- [ ] Scaffold `web/` using `pnpm` (`react`, `react-dom`, `lucide-react`, `tailwindcss`, `@tailwindcss/vite`, `typescript`, `vite`, `vitest`) with `server: { host: "127.0.0.1", port: 5173, strictPort: true, proxy: { "/api": "http://127.0.0.1:3000" } }` in `web/vite.config.ts`.
- [ ] Implement `web/src/types/nesting.ts` mirroring `ProblemInput`, `PlacementOutput`, `ValidationReport`, `GeometricViolation`, and `SolverProgressEvent`.
- [ ] Implement `web/src/lib/coords.ts` with pure, tested one-way projection helpers:
  - `mathToSvgPoint([x, y], sheetW): [number, number]` returning `[x, sheetW - y]`.
  - `svgToMathPoint([sx, sy], sheetW): [number, number]` returning `[sx, sheetW - sy]`.
  - `screenToMathPoint(clientX, clientY, svgElement, viewTransform, sheetW)` converting pointer coordinates directly into `+Y`-up math coordinates at the DOM boundary, plus `signedAreaMath(vertices)` unit tests proving math coordinates are never mutated or reflected by view rendering.
- [ ] Implement `web/src/hooks/useLiveSolver.ts` & `web/src/lib/api.ts`: manage `EventSource` lifecycle, live elapsed-time ticker, budget presets (`5s`, `30s`, `115s`), `Stop` action, and exact 12-decimal `placements.json` file download (`formatCoord12` matching Rust output).
- [ ] Build `CadCanvas.tsx`, `PiecePalette.tsx`, `SolverPanel.tsx`, `CheckerOverlay.tsx`, and `App.tsx` (including clean navigation slots for `BenchmarkView` and `ComplianceDrawer` wired in Phases 5–6).

## Verification

Run from `F:\Nam\UIT\IU Hackathon 2026` in `pwsh`:

```powershell
cargo test --workspace
pnpm --dir web install
pnpm --dir web test -- --run
pnpm --dir web build
```

Smoke-test the live server (checking port `3000` first, starting cleanly, verifying HTTP + solve + validate, and terminating cleanly so zero ghost processes remain):

```powershell
if (netstat -ano | Select-String "127.0.0.1:3000.*LISTENING") { throw "Port 3000 already in use" }
$srv = Start-Process -FilePath "target/debug/nesting-server.exe" -PassThru -NoNewWindow
try {
  Start-Sleep -Seconds 2
  $health = Invoke-RestMethod -Uri "http://127.0.0.1:3000/api/health"
  if ($health.status -ne "ok") { throw "Health check failed" }
  $indexHtml = Invoke-WebRequest -Uri "http://127.0.0.1:3000/" -UseBasicParsing
  if ($indexHtml.StatusCode -ne 200) { throw "Static UI serve failed" }
} finally {
  Stop-Process -Id $srv.Id -Force
}
```

Expected pass criteria:
- `cargo test --workspace`, `pnpm --dir web test -- --run`, and `pnpm --dir web build` all exit `0`.
- `http://127.0.0.1:3000/api/health` returns `status: "ok"`, `/` serves the compiled Studio HTML, and `$srv` terminates cleanly leaving port `3000` free.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *Fast Tier-1 solver jobs (`< 50 ms`) might finish before browser `EventSource` attaches to `/api/solve/{job_id}/events`*: *Observable break signal*: UI hangs in "Connecting..." on tiny inputs. *Response*: Cache the latest `SolverProgressEvent` + terminal event inside `JobEntry` in `state.rs` and immediately replay cached snapshot + terminal state upon SSE subscription.
  2. *SVG `+Y`-down rendering must never leak reflected coordinates into `PlacementOutput`*: *Observable break signal*: `RigidFitError` after UI import/export. *Response*: `PlacementOutput` stores strictly `+Y`-up math coordinates; `mathToSvgPoint` runs exclusively inside JSX `points` / `cx, cy` attribute rendering, verified by `coords.test.ts`.
- **Rollback**: Stop `nesting-server`, revert `crates/nesting-server/src/` and `web/` changes; `nesting-core` and `nesting-cli` remain completely unaffected.

=== FILE: phase-04-interactive-cad-editor-hitl.md ===
---
phase: 4
title: "Interactive Semi-Automatic CAD Editor & HITL Override"
status: pending
priority: P1
effort: "3.5h"
dependencies: [3]
---

# Phase 4: Interactive Semi-Automatic CAD Editor & HITL Override

## Goal

Enable full human-in-the-loop CAD marker editing—selection, drag-and-drop `+Y`-up translation, continuous `0°..360°` zero-drift rotation, undo/redo, complete-set insertion/deletion, piece & set locking, real-time `< 1 mm` / OOB visual validation, and `"Solve / Compact Remaining"` hybrid human-AI optimization.

## Requirements

- **Functional**:
  - **Canonical Zero-Drift Pose Parameterization**: Recover canonical `(tx, ty, theta_rad)` in $SO(2)$ (`theta_rad ∈ [0, 2π)`) from any solver/imported placement using Procrustes cross-covariance, and always reconstruct polygon vertices directly from immutable original `input.pieces` coordinates (`Q = T + Rot(θ) P_orig`) so thousands of interactive edits accumulate zero floating-point shape distortion and reflection is unrepresentable by construction.
  - **Interactive Canvas Manipulation (`CadCanvas.tsx`)**:
    - Click to select piece (highlighting piece + sibling pieces in the same `set_id`).
    - Drag-and-drop translation in `+Y`-up math space with optional magnetic edge/sheet-boundary snap (`δ_sheet = 0.005 mm`) and fine arrow-key nudging (`1 mm`, `Shift` = `10 mm`, `Alt` = `0.1 mm`).
    - Continuous `0°..360°` drag rotation handle orbiting piece centroid + exact numeric angle input (`0.00°..360.00°`) + quick `±90°` / `180°` buttons.
    - Undo / Redo stack (`Ctrl+Z` / `Ctrl+Y`, up to 50 snapshots) and provenance tagging per placement (`ai` | `human` | `hybrid`) for Điều 10.3 transparency.
  - **Set & Lock Management (`PiecePalette.tsx` & Canvas Toolbar)**:
    - Add a new complete set (`+ Add Set` placing a fresh complete set of pieces onto the sheet for manual arrangement) or delete an unlocked `set_id` (`- Remove Set`, preserving complete-set invariant).
    - Lock / unlock individual pieces or entire `set_id`s (visual padlock badge + distinct stroke pattern on SVG canvas; locked pieces ignore drag/rotate until unlocked).
  - **Real-Time Validation & `"Solve / Compact Remaining"`**:
    - Trigger throttled (`40 ms` during drag, immediate on `pointerup` / angle edit) `POST /api/validate` calls updating live `ValidationReport` & red violation vectors on the canvas.
    - Expose `POST /api/compact-remaining` on `nesting-server` accepting `{ input, locked_placements, budget_secs }`: seeds locked pieces as immovable obstacles in `SolverConstraints`, completes any partially-locked `set_id`s first, and packs maximum additional complete sets into remaining free space, streaming progress via SSE while guaranteeing every locked piece's pose remains bit-identical.
- **Non-Functional**:
  - `60 fps` smooth pointer tracking during drag/rotate on `40+` piece layouts (`<= 256` vertices per piece) by memoizing unselected piece SVG paths.

## Architecture & Data Flow

```text
Solver / Imported placements.json
      │
      ▼
rigid::recoverCanonicalPoses(input, placements) ──► StudioState { poses[(set_id, idx)], lockedSet, history }
      │
      ├─► Pointer Drag / 0°..360° Rotate (screenToMath)
      │     └─► Reconstruct Q = T + Rot(θ) P_orig (zero drift, det = +1 guaranteed)
      │           └─► Throttled POST /api/validate ──► Red SVG Violation Vectors (<1mm / OOB)
      │
      └─► Click "Solve / Compact Remaining"
            └─► POST /api/compact-remaining { input, locked_placements, budget_secs }
                  └─► nesting-core::solve_with_constraints (locked obstacles frozen) ══► SSE Stream
```

## Files to Create / Modify

- Create: `web/src/lib/rigid.ts`
- Create: `web/src/lib/__tests__/rigid.test.ts`
- Create: `web/src/hooks/useStudioState.ts`
- Modify: `crates/nesting-core/src/solver/mod.rs` (verify locked-placement exact coordinate pass-through in `solve_with_constraints` so locked vertices/centers stay untouched)
- Modify: `crates/nesting-server/src/routes.rs` (add `POST /api/compact-remaining` sharing SSE job infrastructure)
- Modify: `web/src/lib/api.ts` (add `startCompactRemaining`)
- Modify: `web/src/hooks/useLiveSolver.ts` (support both full `solve` and `compact-remaining` streaming modes while preserving locked pieces)
- Modify: `web/src/components/CadCanvas.tsx` (selection, drag translation, continuous `0°..360°` rotation handle, keyboard nudge, lock badges)
- Modify: `web/src/components/PiecePalette.tsx` (per-piece & per-set lock toggles, `+ Add Complete Set` / `- Remove Set`)
- Modify: `web/src/components/SolverPanel.tsx` (`Solve / Compact Remaining` trigger, Undo/Redo controls, export warning modal if manual edits currently have checker violations)
- Modify: `web/src/App.tsx` (wire `useStudioState` across canvas, palette, solver, and checker panels)

## Tasks & Steps

- [ ] Implement `web/src/lib/rigid.ts`:
  - `recoverPoseFromVertices(origVertices, placedVertices): PlacementPose` using exact $SO(2)$ Procrustes `(C, S)` math.
  - `applyPoseToVertices(origVertices, pose): [number, number][]` computing `T + Rot(theta) * P_orig` directly in `f64` IEEE-754.
  - Write Vitest unit tests in `rigid.test.ts` asserting that 10,000 sequential rotation + translation updates applied to `pose` keep Procrustes rigid-fit error `< 1e-11 mm` (`<< 1e-6 mm`) and never invert CCW winding.
- [ ] Implement `web/src/hooks/useStudioState.ts`: manage `EditablePlacement[]` (with `pose`, `locked: boolean`, `origin: "ai" | "human" | "hybrid"`), undo/redo ring buffer, `addCompleteSet()`, `removeSet(setId)`, `toggleLockPiece()`, `toggleLockSet()`, and debounced `/api/validate` synchronization.
- [ ] Add `POST /api/compact-remaining` in `crates/nesting-server/src/routes.rs` + Rust integration test verifying that locked pieces remain at their exact submitted coordinates while missing set pieces and additional complete sets are validly packed around them with `>= 1.0 - 1e-6 mm` clearance.
- [ ] Upgrade `CadCanvas.tsx` with pointer-capture drag translation, continuous `0°..360°` rotation gizmo (`atan2(y_math - cy_math, x_math - cx_math)` in `+Y`-up space), numeric angle editor, keyboard nudges, and `React.memo` piece rendering.
- [ ] Upgrade `PiecePalette.tsx` and `SolverPanel.tsx` with lock controls, `+ Add Complete Set`, `Solve / Compact Remaining`, and human-override safety confirmation if exporting a manually invalid layout.

## Verification

Run from `F:\Nam\UIT\IU Hackathon 2026` in `pwsh`:

```powershell
cargo test --workspace
pnpm --dir web test -- --run
pnpm --dir web build
```

Expected pass criteria:
- `rigid.test.ts` passes 10,000-step zero-drift rotation/translation precision check (`max_error < 1e-11 mm`) and CCW winding preservation check.
- `nesting-server` `compact_remaining` integration test passes: locked placements stay bit-identical, any partial locked set is completed, new complete sets are packed around locked obstacles, and `checker::validate_exact` returns `is_valid == true`.
- `pnpm --dir web build` succeeds with zero TypeScript or Vite bundling errors.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *User may lock two overlapping pieces (`< 1 mm` apart) and click `"Solve / Compact Remaining"`*: *Observable break signal*: `checker::validate_exact` rejects all candidate completions because the user's locked pieces themselves violate clearance. *Response*: Pre-validate `locked_placements` pairwise clearance & bounds at the start of `POST /api/compact-remaining`; if the locked seed itself is invalid, immediately return HTTP `422` with the exact `ValidationReport` highlighting the conflicting locked pieces on the canvas rather than spinning for 30s.
  2. *SVG pointer events during fast drag can leave piece polygon bounds*: *Observable break signal*: Dropped drag frames when cursor moves quickly. *Response*: Use `element.setPointerCapture(e.pointerId)` on the SVG viewport container so drag/rotate tracks smoothly even outside the viewport.
- **Rollback**: Revert `rigid.ts`, `useStudioState.ts`, and `/api/compact-remaining` additions; Phase 3 auto-solver and read-only checker canvas continue functioning intact.

=== FILE: phase-05-batch-benchmark-and-analytics.md ===
---
phase: 5
title: "1000-File Batch Benchmark Runner & Dataset Analytics"
status: pending
priority: P1
effort: "2.5h"
dependencies: [4]
---

# Phase 5: 1000-File Batch Benchmark Runner & Dataset Analytics

## Goal

Acquire the official 1000-file `miqua2308/ITHackathon` training dataset (`train/set_000000.json`..`set_000999.json`) and ship both a high-throughput offline `nesting-cli bench` runner and an interactive Web Studio `Batch Benchmark & Dataset Analytics` dashboard with live SSE progress, utilization distributions, 1-click jump-to-CAD inspection, and CSV/Markdown report export.

## Requirements

- **Functional**:
  - Provide deterministic PowerShell script `scripts/sync-dataset.ps1` cloning/verifying `https://github.com/miqua2308/ITHackathon.git` into gitignored `data/ithackathon/` (`train/set_000000.json`..`set_000999.json`).
  - Add `nesting-cli bench` subcommand:
    - Accepts `--dir data/ithackathon/train`, `--start 0 --count 1000` (or stratified `--stride` / range for rapid regression sweeps + full 1000-file mode), `--time-limit-secs <SECS>`, `--out-csv benchmarks/latest-results.csv`, `--out-json benchmarks/latest-summary.json`, and `--save-placements-dir` (optional).
    - Runs every file through `solve_with_constraints` + mandatory `checker::validate_exact`, recording per-file `file_name`, `L`, `W`, `piece_types`, `pieces_per_set`, `max_vertices`, `has_circles`, `a_set_mm2`, `n_upper`, `n_placed`, `waste_area_mm2`, `utilization_pct`, `elapsed_ms`, and `checker_valid`.
    - Computes aggregate statistics: total/mean/median/P10/P90 `utilization_pct`, mean/total `WA`, mean/max `elapsed_ms`, `100% checker_valid` pass rate, and Section B3/B5-formatted Markdown summary table.
  - Expose dataset & batch benchmark endpoints on `nesting-server`:
    - `GET /api/dataset/stats` scanning `data/ithackathon/train` (cached in memory after first scan) to return dataset-wide structural analytics across all 1000 files (`piece_types` histogram `6..16`, `pieces_per_set` histogram `9..40`, `max_vertices` histogram `4..96`, `a_set` & `n_upper` distributions) + gracefully reporting dataset setup instructions if not yet synced.
    - `POST /api/benchmark/start` (`{ start_idx, count, stride, per_file_budget_secs }`), `GET /api/benchmark/events` (SSE per-file live completion stream), `POST /api/benchmark/stop`, `GET /api/benchmark/latest`, and `GET /api/dataset/file/{name}` (strictly sanitized `set_XXXXXX.json` lookup so any benchmark row opens directly into the CAD Editor in 1 click).
  - Build `web/src/components/BenchmarkView.tsx`:
    - Dataset structural analytics cards & SVG distribution histograms over the 1000 official files.
    - Batch Runner controls (Quick Stratified Sample e.g. `50 files @ 1s`, Custom Slice, or Full `1000 files`), live progress bar, real-time running mean utilization / `WA` / checker pass rate (`100%`), sortable results table, **"Open in CAD Studio"** row action, and `Export CSV` / `Copy Hồ sơ B3/B5 Markdown` actions.
- **Non-Functional**:
  - Path traversal protection on `/api/dataset/file/{name}`: allow only exact regex `^set_\d{6}\.json$` resolved under canonicalized `data/ithackathon/train`.

## Architecture & Data Flow

```text
data/ithackathon/train/set_000000..000999.json
      │
      ├──► nesting-cli bench ──► checker::validate_exact (100% gate) ──► benchmarks/latest-{summary.json, results.csv}
      │
      └──► nesting-server (/api/dataset/stats, /api/benchmark/*)
                 │
                 ▼ (SSE live row stream + cached summary)
           BenchmarkView.tsx ──► Histograms + Sortable Table ──► [Open in CAD Studio] ──► CadCanvas.tsx
```

## Files to Create / Modify

- Create: `scripts/sync-dataset.ps1`
- Create: `crates/nesting-core/src/benchmark.rs` (shared dataset scanner + per-file benchmark metrics & aggregate statistics struct so CLI and Server stay DRY)
- Modify: `crates/nesting-core/src/lib.rs` (export `benchmark`)
- Modify: `crates/nesting-cli/src/main.rs` (add `bench` subcommand)
- Modify: `crates/nesting-server/src/state.rs` (add dataset cache + active benchmark job state)
- Modify: `crates/nesting-server/src/routes.rs` (add `/api/dataset/*` and `/api/benchmark/*` routes with strict filename validation)
- Modify: `web/src/types/nesting.ts` (add `DatasetOverview`, `BenchmarkRow`, `BenchmarkSummary`)
- Modify: `web/src/lib/api.ts` (add dataset & benchmark client helpers)
- Create: `web/src/components/BenchmarkView.tsx`
- Modify: `web/src/App.tsx` (mount `BenchmarkView` in the `Batch Benchmark` tab with `"Open in CAD Studio"` callback loading both `input` and latest `placements` into `useStudioState`)

## Tasks & Steps

- [ ] Write `scripts/sync-dataset.ps1` to clone `https://github.com/miqua2308/ITHackathon.git` (`--depth 1`) into `data/ithackathon` if absent and assert all `1000` files `train/set_000000.json`..`set_000999.json` exist.
- [ ] Implement `crates/nesting-core/src/benchmark.rs`:
  - `scan_dataset_directory(dir: &Path) -> Result<DatasetOverview>` computing structural min/max/mean/histograms (`piece_types`, `pieces_per_set`, `vertex_counts`, `a_set_mm2`, `n_upper`) across all JSON files in `< 300 ms` using `rayon`.
  - `evaluate_batch_slice(...)` running `solve_with_constraints` + `checker::validate_exact` per file, supporting cancellation, per-file callback for SSE/CLI progress, CSV writer, JSON summary writer, and Markdown summary formatter.
- [ ] Wire `nesting-cli bench` in `crates/nesting-cli/src/main.rs` and verify batch execution + exit non-zero if any file fails `checker::validate_exact`.
- [ ] Wire `/api/dataset/stats`, `/api/dataset/file/{name}` (enforcing strict `set_XXXXXX.json` validation + unit test rejecting `../Cargo.toml`), and `/api/benchmark/{start,events,stop,latest}` in `crates/nesting-server/src/routes.rs` (ensuring starting a batch cancels any active interactive solve and vice-versa so CPU budgets never contend).
- [ ] Build `web/src/components/BenchmarkView.tsx` with pure-SVG histograms (zero bloated chart dependencies), live SSE batch progress table, worst-`WA` filter, CSV/Markdown export, and 1-click `"Open in CAD Studio"` handoff.

## Verification

Run from `F:\Nam\UIT\IU Hackathon 2026` in `pwsh`:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/sync-dataset.ps1
cargo test --workspace --release
cargo run --release -p nesting-cli -- bench --dir data/ithackathon/train --start 0 --count 25 --time-limit-secs 1.0 --out-csv benchmarks/smoke-25.csv --out-json benchmarks/smoke-25.json
pnpm --dir web test -- --run
pnpm --dir web build
```

Expected pass criteria:
- `scripts/sync-dataset.ps1` verifies `1000` files in `data/ithackathon/train`.
- `nesting-cli bench` completes all `25` official training files with `checker_valid_count == 25` (`100%` exact IEEE-754 pass rate, zero timeouts, zero partial sets) and writes `benchmarks/smoke-25.csv` and `benchmarks/smoke-25.json`.
- Path-traversal unit test on `/api/dataset/file/..%2FCargo.toml` returns `400 Bad Request`, and `pnpm --dir web build` exits `0`.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *Official `miqua2308/ITHackathon` training files might contain unexpected float formatting or edge-case polygon contours (e.g. collinear vertices up to 96 vertices)*: *Observable break signal*: Any of the 1000 files fails `ProblemInput::from_json` during `scan_dataset_directory`. *Response*: `scan_dataset_directory` tests parsing all `1000` files immediately upon sync; any real-data contour nuance is reconciled in `geometry.rs` before Phase 6 full benchmarking.
  2. *Running 1000 files sequentially at 30s each would take 8.3 hours*: *Observable break signal*: Demo operator starts a 1000-file run with too large a per-file budget right before deadline. *Response*: Support fast per-file budgets (e.g. `0.25s..1.0s` solving all 1000 files in `4..16 minutes`, plus stratified `50`-file / `100`-file presets and instant `Stop` preserving partial CSV/JSON summaries).
- **Rollback**: Remove `benchmark.rs`, `BenchmarkView.tsx`, and `/api/benchmark/*` routes; core solver, CLI `solve`/`verify`, and interactive CAD Studio remain untouched.

=== FILE: phase-06-responsible-ai-compliance-and-packaging.md ===
---
phase: 6
title: "Responsible AI Drawer, OSS Attribution & Packaging"
status: pending
priority: P1
effort: "1.5h"
dependencies: [4, 5]
---

# Phase 6: Responsible AI Drawer, OSS Attribution & Packaging

## Goal

Complete the 10-point Responsible AI & Compliance rubric surface (Điều 10, 11, 15, 22 — Tie-breaker #3), generate deterministic third-party OSS license attribution from live Rust and Web manifests, execute the Preliminary Round benchmark receipt over `miqua2308/ITHackathon`, and finalize `README.md` for submission and Section B3/B5 of `01 - Hồ sơ đăng ký`.

## Requirements

- **Functional**:
  - Implement `scripts/generate-licenses.ps1` extracting exact package names, versions, SPDX licenses, and repository URLs from `cargo metadata --format-version 1 --no-deps=false` and `pnpm --dir web licenses list --json`, writing `web/src/generated/oss-licenses.json` and serving it via `GET /api/compliance/manifest` (satisfying Điều 22).
  - Build `web/src/components/ComplianceDrawer.tsx` wired into the studio top bar:
    1. **AI Transparency & Provenance (Điều 10.3)**: Displays live breakdown of current layout placements (`[AI Auto-Generated]`, `[Human-Edited]`, `[Hybrid Compacted]`), algorithmic disclosure (deterministic geometric heuristics + metaheuristic compaction, zero opaque generative fabrication, 100% gated by exact IEEE-754 `ε = 1e-6 mm` vector verification), and anti-cheat attestation (zero network calls during solving, zero test-case fingerprinting).
    2. **Human-in-the-Loop Oversight & Override Log (Điều 10.3)**: Shows timestamped session audit log of human interventions (`Stop`, manual piece drags/rotations, piece/set locks, `"Solve / Compact Remaining"` runs, and checker-gated exports) with 1-click JSON audit export.
    3. **Zero-PII & Data Minimization Attestation (Điều 11)**: Confirms loopback-only `127.0.0.1` execution, zero user accounts/cookies/analytics/telemetry, and strictly geometric (`L, W, vertices, radius`) in-memory processing.
    4. **Third-Party Open-Source Software Inventory (Điều 22)**: Searchable, filterable table of all Rust crates and npm/pnpm packages with exact versions and permissive SPDX licenses (`MIT`, `Apache-2.0`, `BSD-*`, `ISC`, `Unicode-3.0`), confirming zero GPL/proprietary license conflicts.
  - Run a full Preliminary Round benchmark pass across `data/ithackathon/train` (`set_000000.json`..`set_000999.json`), verifying `1000/1000` files pass `checker::validate_exact`, and save `benchmarks/preliminary-1000-summary.json`.
  - Author comprehensive root `README.md` containing:
    - Quick-start setup, one-command production Web Studio launch, and offline `nesting-cli` (`solve`, `verify`, `bench`) instructions on Windows/Linux/macOS.
    - System architecture & Exact IEEE-754 Geometry/Solver design overview (ready for Section B2/B3 of `01 - Hồ sơ đăng ký`).
    - Official `miqua2308/ITHackathon` Preliminary Round benchmark metrics table (ready for Section B3/B5).
    - Responsible AI & Compliance statement (Điều 10, 11, 22) + complete OSS License Inventory table.
    - Vòng Chung kết (Điều 9) inheritance & extensibility summary (`SolverConstraints` obstacle & rotation-slice seam).
- **Non-Functional**:
  - Zero non-permissive or unattributed third-party dependencies (`generate-licenses.ps1` fails build if any dependency lacks an SPDX license or uses copyleft `GPL`/`AGPL`).

## Architecture & Data Flow

```text
cargo metadata + pnpm licenses ──► scripts/generate-licenses.ps1 ──► oss-licenses.json
                                                                           │
useStudioState (ai/human/hybrid provenance + HITL event trail) ────────────┼──► ComplianceDrawer.tsx
                                                                           │
nesting-cli bench (1000 train files) ──► preliminary-1000-summary.json ────┴──► README.md (Hồ sơ B3/B5)
```

## Files to Create / Modify

- Create: `scripts/generate-licenses.ps1`
- Create: `web/src/generated/oss-licenses.json`
- Create: `web/src/components/ComplianceDrawer.tsx`
- Modify: `crates/nesting-server/src/routes.rs` (add `GET /api/compliance/manifest` returning anti-cheat, zero-PII, and embedded OSS license metadata)
- Modify: `web/src/hooks/useStudioState.ts` (record concise timestamped HITL action log entries for manual drag/rotate, lock/unlock, stop, compact-remaining, and export)
- Modify: `web/src/App.tsx` (mount `ComplianceDrawer` with live provenance counts and HITL log)
- Create: `README.md`

## Tasks & Steps

- [ ] Write and execute `scripts/generate-licenses.ps1` to extract all resolved Rust (`cargo metadata`) and frontend (`pnpm licenses list --json`) dependencies into `web/src/generated/oss-licenses.json`, failing non-zero if any package has an unknown or `GPL`/`AGPL` license.
- [ ] Add `GET /api/compliance/manifest` in `crates/nesting-server/src/routes.rs` returning runtime compliance facts (`bind_addr: "127.0.0.1:3000"`, `telemetry_enabled: false`, `pii_collected: false`, `solver_network_crates: 0`, `checker_epsilon_mm: 1e-6`, and OSS package count).
- [ ] Extend `web/src/hooks/useStudioState.ts` with a lightweight in-memory `hitlAuditLog` (capped at 200 entries, zero PII) tracking human overrides and AI runs, and build `web/src/components/ComplianceDrawer.tsx` covering Điều 10.3, Điều 11, and Điều 22.
- [ ] Build release binaries and production frontend (`pnpm --dir web build` + `cargo build --release --workspace`).
- [ ] Execute the full `1000`-file `nesting-cli bench` verification pass over `data/ithackathon/train` (`--start 0 --count 1000 --time-limit-secs 0.5 --out-csv benchmarks/preliminary-1000.csv --out-json benchmarks/preliminary-1000-summary.json`), confirming `1000 / 1000` files pass `checker::validate_exact` with zero geometric errors.
- [ ] Write `README.md` incorporating verified setup commands, CLI & Web Studio usage, exact checker & hybrid solver architecture, Responsible AI compliance matrix, full OSS license attribution table, and empirical 1000-file benchmark metrics for `01 - Hồ sơ đăng ký`.

## Verification

Run full end-to-end release verification from `F:\Nam\UIT\IU Hackathon 2026` in `pwsh`:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/generate-licenses.ps1
cargo test --workspace --release
cargo tree -p nesting-core
cargo tree -p nesting-cli
pnpm --dir web test -- --run
pnpm --dir web build
cargo build --release --workspace
cargo run --release -p nesting-cli -- bench --dir data/ithackathon/train --start 0 --count 1000 --time-limit-secs 0.5 --out-csv benchmarks/preliminary-1000.csv --out-json benchmarks/preliminary-1000-summary.json
$summary = Get-Content benchmarks/preliminary-1000-summary.json | ConvertFrom-Json
if ($summary.total_files -ne 1000 -or $summary.checker_valid_count -ne 1000) {
  throw "Benchmark gate failed: $($summary | ConvertTo-Json -Compress)"
}
```

Verify single-command production Web Studio server startup and clean shutdown:

```powershell
if (netstat -ano | Select-String "127.0.0.1:3000.*LISTENING") { throw "Port 3000 already in use" }
$srv = Start-Process -FilePath "target/release/nesting-server.exe" -PassThru -NoNewWindow
try {
  Start-Sleep -Seconds 2
  $manifest = Invoke-RestMethod -Uri "http://127.0.0.1:3000/api/compliance/manifest"
  if ($manifest.pii_collected -ne $false -or $manifest.solver_network_crates -ne 0) {
    throw "Compliance manifest check failed"
  }
} finally {
  Stop-Process -Id $srv.Id -Force
}
```

Expected pass criteria:
- `generate-licenses.ps1` exits `0` with 100% permissive SPDX licenses inventoried in `oss-licenses.json`.
- `cargo tree -p nesting-core` and `cargo tree -p nesting-cli` confirm zero network crates.
- All Rust & Web unit/integration tests pass; `preliminary-1000-summary.json` shows `total_files == 1000` and `checker_valid_count == 1000`.
- Production `nesting-server.exe` serves both the compiled CAD Nesting Studio UI and `/api/compliance/manifest` on `127.0.0.1:3000` and terminates cleanly with zero orphaned processes.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *Transitive Cargo or pnpm dependencies all declare machine-readable permissive SPDX licenses*: *Observable break signal*: `generate-licenses.ps1` encounters a crate with `license = null` (only `license_file` set, e.g., `ring` or similar). *Response*: Keep dependency tree minimal (`serde`, `serde_json`, `rayon`, `clap`, `thiserror`, `axum`, `tokio`, `tower-http`, `uuid`, `react`, `lucide-react`, `tailwindcss`—all standard `MIT`/`Apache-2.0`), and handle SPDX `OR`/`AND` expressions cleanly in `generate-licenses.ps1`.
- **Rollback**: Regenerate `oss-licenses.json` or revert `ComplianceDrawer.tsx` / `README.md` edits without affecting `nesting-core`, `nesting-cli`, or interactive CAD Studio functionality.
