# Anonymized Plan — Candidate A

=== FILE: plan.md ===
---
title: "IT Hackathon 2026 — 2D Garment Pattern Nesting Studio & High-Performance Rust Solver"
description: "Build a vertical-slice-first Rust 2D irregular nesting engine, exact IEEE-754 checker, zero-network offline CLI, and React/TypeScript CAD Nesting Studio ahead of the 2026-12-20 23:59 GMT+7 Preliminary Round deadline."
status: pending
priority: P1
effort: 16h
branch: main
tags: [feature, backend, frontend, api, critical]
blockedBy: []
blocks: []
created: 2026-12-19
---

# IT Hackathon 2026 — 2D Garment Pattern Nesting Studio Plan

## Overview

Build a vertical-slice-first Rust 2D irregular nesting engine, exact IEEE-754 checker, zero-network offline CLI, and React/TypeScript CAD Nesting Studio ahead of the `2026-12-20 23:59 GMT+7` Preliminary Round deadline. All solver, CLI, and Web UI workflows share one pure-Rust geometry and exact-validation kernel (`nesting-core`) so invalid outputs (`< 1 mm` gap, reflection, rigid drift, incomplete sets, or `> 120s` timeout) are structurally prevented.

## Scope Challenge

- **Existing code**: Empty workspace (`F:\Nam\UIT\IU Hackathon 2026`); greenfield build on Windows 11 (`rustc 1.91.1`, `cargo 1.91.1`, `node v26.7.0`, `pnpm 10.33.2`).
- **Requested scope**: (1) Rust core solver + zero-network Offline CLI (`solve`, `check`, `bench`), (2) Local Rust HTTP/SSE server + React/TS/Vite/Tailwind Auto-Solver Studio with live progress & `placements.json` export, (3) Exact IEEE-754 Vector Checker (`ε = 1e-6 mm`) with visual SVG canvas overlays, (4) Interactive Semi-Automatic CAD Editor (`+Y`-up <-> SVG transform, zoom/pan, drag, `0°..360°` CCW rotation, piece/set lock, "Solve / Compact Remaining" HITL), (5) 1000-file `ITHackathon` Batch Benchmark & Analytics, (6) Responsible AI & Compliance Drawer (Điều 10, 11, 15, 22) + `README.md` & Section B3/B5 metrics.
- **Complexity**: 3 focused Rust crates (`nesting-core`, `nesting-cli`, `nesting-server`) + 1 Vite React SPA (`web/`) across 6 vertical-slice phases; split isolates `nesting-cli` from network crates (anti-cheat proof) while sharing 100% of `nesting-core` (DRY). Zero auth, DB, cloud, or C++ FFI bloat.
- **Selected mode**: `HOLD SCOPE` — deliver 100% of confirmed scope ordered vertical-slice-first so a shippable valid CLI solver works after Phase 1 and full streaming Web Studio works after Phase 3.

## Extension Trace (Vòng Chung kết — Điều 9)

- **Credible Final Round Variant**: Fabric defect/forbidden zones on the sheet (`defects`) + per-piece warp grainline rotation limits (`grainline`, e.g., `0°`/`180° ± Δθ`).
- **Stable Contracts**: `OutputSpec` (`placements.json`), 2D `SO(2)` Procrustes rigid reconstruction `Q_i = T + Rot(θ) P_i`, complete-set rule, `EdgeBVH` + analytical shape distance kernel, `/api/solve` SSE & `/api/validate` schemas, and `y_svg = W - y_math` canvas projection remain unchanged.
- **Pieces That Change**: Optional `#[serde(default)]` `defects` / `grainline` fields in `nesting-core/src/model.rs`, defect-distance & angle-window checks in `checker.rs`, pre-seeding `defects` into the existing HITL `SpatialIndex::insert_static_obstacle` + filtering `PiecePreprocess::candidate_angles` in `solver.rs`, and rendering hatched defect zones in `CadCanvas.tsx`.
- **Proof Without Speculative Bloat**: Phase 2 (`crates/nesting-core/src/solver.rs`) proves this seam via unit test `test_locked_obstacle_and_restricted_angle_seam` exercising static obstacle pre-seeding and restricted per-piece angle banks with zero unused plugin traits.

## Phases

| Phase | Name | Effort | Status |
|-------|------|--------|--------|
| 1 | [Core IEEE-754 Checker & Vertical-Slice Baseline CLI](./phase-01-core-checker-and-baseline-cli.md) | 3h | Pending |
| 2 | [High-Performance Anytime Multi-Set Solver & HITL Compaction](./phase-02-high-performance-anytime-solver.md) | 3.5h | Pending |
| 3 | [Local Streaming HTTP/SSE Server & Web Auto-Solver Canvas](./phase-03-local-streaming-api-and-studio-shell.md) | 3h | Pending |
| 4 | [Interactive Semi-Automatic CAD Editor & HITL Override](./phase-04-interactive-cad-editor-and-hitl.md) | 2.5h | Pending |
| 5 | [1000-File Batch Benchmark Runner & Dataset Analytics](./phase-05-batch-benchmark-and-dataset-analytics.md) | 2h | Pending |
| 6 | [Responsible AI Compliance Drawer, OSS Inventory & Submission Gate](./phase-06-compliance-drawer-docs-and-submission-gate.md) | 2h | Pending |

## Acceptance Criteria

- **Exact Validity (0% Invalid Rate)**: Every CLI and Web solver output passes the exact IEEE-754 checker (`ε = 1e-6 mm`, `det(Rot) = +1` no-flip Procrustes match, `[-ε, L+ε] x [-ε, W+ε]` sheet bounds, true analytical circle + concave polygon `>= 1.0 - 1e-6 mm` clearance, complete sets only, 12-decimal coordinates).
- **Hard Timeout & Tie-Breaker Discipline**: All runs terminate deterministically `<= 115s` (under 120s limit), and exit early immediately when `n == floor((L*W)/A_set)` or strip compaction plateaus to win `< 0.01 mm²` execution-time tie-breakers.
- **Anti-Cheat Guarantee**: `cargo tree -p nesting-cli` contains zero network crates; `nesting-core::solver` takes `&InputSpec` value structs only (zero filename/hash lookup).
- **Full CAD Studio & Compliance**: Live SSE Auto-Solver, visual SVG violation callouts, un-mirrored `+Y`-up drag & `0°..360°` rotation with lock + "Solve / Compact Remaining", 1000-file benchmark analytics, Compliance Drawer (Điều 10, 11, 22), `README.md`, and B3/B5 benchmark report all verified.

## Dependencies

- Rust toolchain: `rustc 1.91.1` / `cargo 1.91.1` (pure Rust crates only; zero C/C++ FFI).
- Frontend toolchain: `node v26.7.0` / `pnpm 10.33.2` (React 19, TypeScript, Vite, Tailwind CSS v4, Vitest).
- Official training dataset: `https://github.com/miqua2308/ITHackathon.git` (`train/set_000000.json`..`set_000999.json`, fetched into gitignored `data/ITHackathon/`).

=== FILE: phase-01-core-checker-and-baseline-cli.md ===
---
phase: 1
title: "Core IEEE-754 Checker & Vertical-Slice Baseline CLI"
status: pending
priority: P1
effort: "3h"
dependencies: []
---

# Phase 1: Core IEEE-754 Checker & Vertical-Slice Baseline CLI

## Goal

Deliver a working, zero-network Rust workspace (`nesting-core` + `nesting-cli`) implementing the official JSON contract, the exact IEEE-754 geometric checker (`ε = 1e-6 mm`), and a deterministic Skyline/Bottom-Left-Fill complete-set baseline solver so a 100% valid end-to-end deliverable exists within the first 3 hours.

## Requirements

- **Functional Requirements**:
  - Parse official `InputSpec` (`L`, `W` positive integers; `1..=30` piece types; `sum(quantity) <= 40`; simple CCW polygons `3..=256` vertices with `area > 0` and possible collinear/concave vertices, or circles with integer `radius >= 1`).
  - Serialize official `OutputSpec` (`{"placements": [...]}`) formatting floating-point coordinates to 12 decimal places while keeping valid JSON numeric tokens (never strings) and preserving exact input vertex count and cyclic index order.
  - Implement exact IEEE-754 `checker::validate_exact(&InputSpec, &OutputSpec) -> ValidationReport`:
    1. Complete-set validation: every distinct `set_id` must contain exact `quantity` of every `piece_id`; partial sets or unknown IDs fail with `ViolationKind::IncompleteSet`. Empty `{"placements": []}` is valid (`n = 0`, `WA = L * W`).
    2. Proper Rigid Transform Match (`SO(2)`, no reflection/scaling): compute centroids $\bar{P}, \bar{Q}$ and 2D cross-covariance $C = \sum (p_{ix} q_{ix} + p_{iy} q_{iy})$, $S = \sum (p_{ix} q_{iy} - p_{iy} q_{ix})$, $\theta = \text{atan2}(S, C)$ (fallback $\theta = 0$ if $C = S = 0$), $\hat{Q}_i = \bar{Q} + \text{Rot}(\theta)(P_i - \bar{P})$. Require $\|Q_i - \hat{Q}_i\|_2 \le 10^{-6}\text{ mm}$ for all $i = 1\dots m$; run all subsequent checks on $\hat{Q}$ (and exact input `radius` at submitted `center` for circles).
    3. Sheet containment: all $\hat{Q}_i \in [-\varepsilon, L+\varepsilon] \times [-\varepsilon, W+\varepsilon]$; circle $[c_x \pm r, c_y \pm r] \subseteq [-\varepsilon, L+\varepsilon] \times [-\varepsilon, W+\varepsilon]$.
    4. Exact cutting gap (`g = 1.0 mm`): analytical minimum solid Euclidean distance across all placed piece pairs (`polygon-polygon` including concave interior containment, `polygon-circle` using true radius without polygonization, `circle-circle`) must be $\ge 1.0 - 10^{-6}\text{ mm}$. Emit closest witness points `(pt_a, pt_b, distance_mm)` on every violation.
  - Implement a fast constructive complete-set baseline solver (`solver::solve_baseline`) using internal safety clearance `g_safe = 1.005 mm` and sheet inset `delta_sheet = 0.002 mm`, gated by `checker::validate_exact` before returning (falling back to `{"placements": []}` if even 1 set is geometrically impossible).
  - Expose standalone zero-network CLI `nesting-cli` with `solve <input.json> -o <placements.json>` and `check <input.json> <placements.json>`.
- **Non-Functional Invariants**:
  - `nesting-core` and `nesting-cli` MUST have zero network crates in `Cargo.lock` / `cargo tree -p nesting-cli`.
  - Solver API signature accepts `&InputSpec` only — never file paths or names (anti-fingerprinting by construction).
  - Never simplify, drop, or reorder collinear input vertices `P_1..P_m`.

## Architecture & Data Flow

```text
input.json ──► nesting-cli ──► model::InputSpec (validate bounds, CCW area > 0, sum(qty) <= 40)
                                      │
                                      ▼
                       solver::solve_baseline(&InputSpec)
                       [g_safe = 1.005 mm, delta_sheet = 0.002 mm]
                       [Packs Set 1, Set 2, ... completely; drops unfinished tail set]
                       [Reconstructs Q_i = T + Rot(θ) P_i directly from canonical P_i]
                                      │
                                      ▼
                       Round coordinates to 12 decimals (f64 round-trip)
                                      │
                                      ▼
                       checker::validate_exact(&InputSpec, &OutputSpec)
                       ├── Valid ──► Emit placements.json + metrics (n, WA, util%, ms)
                       └── Invalid ► Discard candidate, emit verified fallback (0% invalid rate)
```

### Exact Pairwise Solid Distance Kernel (`crates/nesting-core/src/geom.rs`)
- **Circle–Circle**: `d = (hypot(c1.x - c2.x, c1.y - c2.y) - (r1 + r2)).max(0.0)`.
- **Polygon–Circle**: `0.0` if `point_in_or_on_polygon(center, poly)` else `(min_edge_point_dist(center, poly) - radius).max(0.0)`. Covers disjoint, edge crossing, circle-inside-polygon, and polygon-inside-circle without approximating circles.
- **Polygon–Polygon**: `0.0` if any edge pair intersects (`segments_intersect`), or `point_in_or_on_polygon(poly_a[0], poly_b)`, or `point_in_or_on_polygon(poly_b[0], poly_a)`; otherwise `min_{e_a, e_b} segment_to_segment_distance_with_witness(e_a, e_b)`.
- **Broad-Phase AABB Pruning**: If exact AABB distance `hypot(max(0, dx), max(0, dy)) >= 1.0`, skip narrow-phase pair in `O(1)` without affecting exactness below `1.0 mm`.

## Files to Create / Modify

- Create: `.gitignore` — Ignore `/target`, `/node_modules`, `/web/dist`, `/data/ITHackathon`, `*.log`.
- Create: `Cargo.toml` — Workspace root (`resolver = "2"`, `members = ["crates/nesting-core", "crates/nesting-cli"]`, `[profile.release]` with `lto = "thin"`, `codegen-units = 1`, `opt-level = 3`).
- Create: `crates/nesting-core/Cargo.toml` — Dependencies: `serde` (derive), `serde_json`, `thiserror`.
- Create: `crates/nesting-core/src/lib.rs` — Public module exports (`model`, `geom`, `checker`, `solver`).
- Create: `crates/nesting-core/src/model.rs` — `InputSpec`, `PieceDef`, `PieceShape` (custom untagged/field-dispatched serde for `vertices` vs `radius`), `OutputSpec`, `Placement` (12-decimal `f64` serializer), `ValidationReport`, `Violation`, `ViolationKind`.
- Create: `crates/nesting-core/src/geom.rs` — `signed_area`, `point_in_or_on_polygon`, `point_to_segment_witness`, `segment_to_segment_witness`, `exact_shape_distance_witness`, `Aabb`.
- Create: `crates/nesting-core/src/checker.rs` — `procrustes_rigid_fit_so2`, `validate_input_spec`, `validate_exact`.
- Create: `crates/nesting-core/src/solver.rs` — Constructive Skyline/Bottom-Left-Fill complete-set packer (`g_safe = 1.005 mm`, `delta_sheet = 0.002 mm`, `0°/90°/180°/270°` angles, direct canonical vertex synthesis, exact checker gate).
- Create: `crates/nesting-core/tests/fixtures/sample_trouser_and_circle.json` — Deterministic fixture containing concave L/C trouser panels, collinear-edge waistband, and circular badge (`radius: 45`).
- Create: `crates/nesting-cli/Cargo.toml` — Dependencies: `nesting-core`, `clap` (derive), `serde_json`.
- Create: `crates/nesting-cli/src/main.rs` — CLI entry point supporting `solve` and `check` with deterministic exit codes (`0` valid, `1` geometric/input error).

## Tasks & Steps

- [ ] Initialize `.gitignore` and root `Cargo.toml` workspace with optimized `[profile.release]`.
- [ ] Implement `crates/nesting-core/src/model.rs` with strict input invariant checks (`1..=30` types, `sum(quantity) <= 40`, `3..=256` distinct consecutive vertices, CCW `signed_area > 0`, integer `radius >= 1`, `f64::is_finite()`) and 12-decimal numeric JSON formatting (`format!("{:.12}", v)` via `serde_json::Number::from_str` or raw value formatter) so serialized numbers parse back within `< 5e-13 mm`.
- [ ] Implement `crates/nesting-core/src/geom.rs` covering exact point-to-segment, segment-to-segment intersection/distance with closest witness points `([f64; 2], [f64; 2])`, boundary-safe `point_in_or_on_polygon`, and analytical `Polygon`/`Circle` pairwise solid distance.
- [ ] Implement `crates/nesting-core/src/checker.rs` replicating the exact IEEE-754 Official Checker (`EPS = 1e-6`, `GAP = 1.0`):
  - Complete-set grouping by `set_id` (forbidding partial sets, allowing empty `placements: []`).
  - `SO(2)` Procrustes rigid-fit reconstruction `Q_hat` without reflection (`det = +1`) and max vertex residual check `<= 1e-6 mm`.
  - Sheet boundary check `[-1e-6, L + 1e-6] x [-1e-6, W + 1e-6]` on `Q_hat` and exact circles.
  - Pairwise clearance check `< 1.0 - 1e-6 mm` recording `Violation` structs with offending `(set_id, piece_id)` pairs and witness coordinates.
  - Compute exact `A_set`, `complete_sets (n)`, `wasted_area_mm2 (L*W - n*A_set)`, and `utilization_pct`.
- [ ] Write adversarial unit tests in `crates/nesting-core/src/checker.rs` covering:
  - Reflected (mirrored) asymmetric & symmetric CCW polygons (must FAIL rigid-fit check even for squares/equilateral triangles because CCW vertex indexing reverses under reflection).
  - Polygon with collinear vertices (must PASS when rigid-transformed, FAIL if a collinear vertex is shifted by `2e-6 mm`).
  - Small piece / circle inside a concave C-shaped pocket with `1.05 mm` gap (PASS) vs inside solid interior (FAIL with distance `0.0`).
  - Circle–circle and polygon–circle gap at `0.999998 mm` (FAIL) vs `1.000000 mm` (PASS) proving zero polygonization error.
  - Boundary touch at `x = 0.0` and `y = W` (PASS) vs `x = -2e-6` (FAIL).
  - Partial set (`set_id: 1` missing 1 quantity of `R1`) (FAIL).
- [ ] Implement `crates/nesting-core/src/solver.rs` baseline complete-set solver:
  - Sort piece instances within each set by decreasing area; test 4 cardinal orientations (`0, π/2, π, 3π/2`), place each piece at minimum-`X` valid anchor along candidate `Y` skyline coordinates using `g_safe = 1.005 mm` and sheet inset `0.002 mm`.
  - Commit a set only when 100% of its piece instances fit with `x_max <= L - 0.002`; stop adding sets when Set `k+1` overflows `L` or `Instant::now()` reaches deadline.
  - Reconstruct output vertices directly from input `P_i`, round to 12 decimals, verify with `checker::validate_exact`, and return `SolveOutcome`.
- [ ] Implement `crates/nesting-cli/src/main.rs` (`solve` and `check`) and fixture `crates/nesting-core/tests/fixtures/sample_trouser_and_circle.json`.

## Verification

Run in PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
cargo test --workspace
cargo tree -p nesting-cli
cargo run --release -p nesting-cli -- solve crates/nesting-core/tests/fixtures/sample_trouser_and_circle.json -o target/sample_placements.json
cargo run --release -p nesting-cli -- check crates/nesting-core/tests/fixtures/sample_trouser_and_circle.json target/sample_placements.json
```

**Expected Pass Criteria**:
- `cargo test --workspace` exits `0` with all adversarial checker & baseline solver tests passing.
- `cargo tree -p nesting-cli` outputs only `nesting-core`, `clap`, `serde`, `serde_json`, `thiserror` (and their non-network proc-macro sub-crates; zero `tokio`/`hyper`/`reqwest`/`mio`/`socket2`).
- `nesting-cli solve` writes `target/sample_placements.json` in `< 1s` with `n >= 1`.
- `nesting-cli check` exits `0` and prints `VALID: true | complete_sets: <n> | violations: 0`.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *12-decimal JSON serialization round-trips within `1e-6 mm` of `SO(2)` Procrustes `Q_hat`*: Serialization rounding error is `<= 5e-13 mm` (`2,000,000x` smaller than `ε = 1e-6 mm`). *Break signal*: `test_json_roundtrip_procrustes` residual exceeds `1e-10 mm`. *Pre-decided response*: format to 15 significant digits (`ryu` full `f64` precision) and re-run `validate_exact` on parsed `serde_json::from_str` output inside `solver.rs`.
  2. *Concave polygons with collinear vertices can degenerate `point_in_or_on_polygon` ray-casting*: *Break signal*: false inside/outside toggle when ray grazes a horizontal edge or vertex. *Pre-decided response*: explicit `dist_point_to_segment <= 1e-12` boundary check runs first, and strict half-open `(a.y > p.y) != (b.y > p.y)` condition excludes horizontal edges and double-counted vertices mathematically.
- **Rollback Strategy**: Phase 1 is self-contained greenfield Rust workspace code; revert cleanly via `git checkout -- crates/ Cargo.toml` or delete generated `target/sample_placements.json` without affecting external state.

=== FILE: phase-02-high-performance-anytime-solver.md ===
---
phase: 2
title: "High-Performance Anytime Multi-Set Solver & HITL Compaction"
status: pending
priority: P1
effort: "3.5h"
dependencies: [1]
---

# Phase 2: High-Performance Anytime Multi-Set Solver & HITL Compaction

## Goal

Upgrade `nesting-core` into a parallel, deadline-safe anytime multi-set nesting engine featuring OBB principal-axis normalization, flat `EdgeBVH` collision acceleration, concave pocket placement, interleaved multi-set strip compaction, early-exit execution-time tie-breaking, and locked-piece human-in-the-loop (HITL) compaction.

## Requirements

- **Functional Requirements**:
  - **OBB Canonical Pre-Alignment**: Compute convex hull + rotating-calipers minimum-height Oriented Bounding Box angle `θ_obb` per polygon so arbitrary input rotations normalize to horizontal before generating a 16- to 32-angle discrete pose bank (circles use `[0.0]`).
  - **Fast Exact Narrow-Phase (`EdgeBVH` + `SpatialIndex`)**: Build a flat array binary Edge AABB tree per cached polygon pose and a 2D spatial cell/X-interval broad-phase index so collision & exact horizontal left-slide queries run in microseconds even at `256` vertices and `200+` placed pieces.
  - **Concave Hollow & Circle Pocket Probing**: In addition to continuous left-slide skyline `Y`-anchors, probe bounding-box interior void anchors so small pieces and circles nest inside concave C/U hollows of larger garment panels at `g_safe = 1.005 mm`.
  - **Multi-Set Interlocking & Anytime Metaheuristic**:
    - Pack across set boundaries (`Set 1..n_target`) so adjacent sets interlock (e.g., complementary `0°` / `180°` trouser legs).
    - Run `rayon`-parallel portfolio restarts combining Constructive Heuristic Ordering, Ruin-and-Recreate (Large Neighborhood Search on bottleneck rightmost pieces), Simulated Annealing sequence/angle perturbations, and continuous coordinate-descent compaction `(dx, dy, dθ)` alternating Left-Down and Bottom-Left passes.
  - **Execution-Time Tie-Breaker Early Exit**:
    - Compute sound upper bound $n_{\max} = \lfloor (L \cdot W) / A_{\text{set}} \rfloor$. Stop immediately as soon as $n_{\text{best}} == n_{\max}$.
    - When `config.early_stop` is enabled, stop early once $n_{\text{best}}$ stabilizes and $L_{\text{used}}(n_{\text{best}} + 1)$ fails to improve over configurable plateau window, banking fast runtime for `< 0.01 mm²` tie-breakers.
  - **Hard Timeout & Streaming Cancellation**: Enforce hard ceiling `min(config.timeout_ms, 115_000)` checked via monotonic `Instant` in every inner loop plus `Arc<AtomicBool>` cancellation and `FnMut(SolveProgress)` live callback whenever a strictly better valid `n` (or tighter strip length for current `n`) passes `checker::validate_exact`.
  - **HITL Locked-Piece Compaction (`locked_placements`)**: Accept pre-placed locked pieces (`LockedPlacement`), recover their exact `(T, θ)` pose, pre-seed them as immovable obstacles in `SpatialIndex`, complete any partially-locked `set_id`s first, and pack additional complete sets in remaining sheet area.
  - **Extension Trace Proof**: Verify static obstacle pre-seeding + per-piece restricted angle banks via unit test `test_locked_obstacle_and_restricted_angle_seam`.
- **Non-Functional Invariants**:
  - Deterministic reproducibility when `SolverConfig.seed` is fixed (single-thread or deterministic per-worker seed split).
  - Zero network dependencies added to `nesting-core` or `nesting-cli`.
  - Every promoted `best_solution` MUST pass `checker::validate_exact` on 12-decimal rounded coordinates before emission or callback broadcast.

## Architecture & Data Flow

```text
InputSpec + SolverConfig (timeout_ms <= 115_000, preset, seed, locked_placements, cancel_flag)
     │
     ▼
1. Preprocess (< 2 ms)
   ├── Compute A_set, n_max = floor((L * W) / A_set)
   ├── OBB Principal Angle θ_obb + Pose Bank (16/32 angles, deduplicated; Circle = [0.0])
   └── Build flat EdgeBVH + Y-slice envelope per pose
     │
     ▼
2. Seed SpatialIndex with locked_placements (if any) + compute remaining pieces for partial sets
     │
     ▼
3. Parallel Portfolio Baseline (< 150 ms via rayon)
   ├── Orderings: Area-Desc, Length-Desc, OBB-Perimeter-Desc, 0°/180° Complementary Pair
   └── Left-Slide Skyline + Concave Void Pocket Probe ──► Exact Checker Gate ──► Emit SolveProgress #1
     │
     ▼
4. Anytime Target-(n_best + 1) Strip Minimization Loop (until n_best == n_max, plateau, cancel, or deadline)
   ├── Parallel Workers minimize L_used(n_best + 1) on [0, +∞) x [0, W]
   ├── Operators: Ruin-and-Recreate rightmost 25% + SA angle/order swap + Continuous (dx, dy, dθ) Jostle
   └── Whenever L_used <= L - 0.002:
         Synthesize 12-dec OutputSpec ──► checker::validate_exact ──► Promote n_best++ & Emit SolveProgress
```

## Files to Create / Modify

- Modify: `crates/nesting-core/Cargo.toml` — Add pure-Rust crates `rayon = "1.10"`, `fastrand = "2.1"`, `smallvec = "1.13"`.
- Modify: `crates/nesting-core/src/model.rs` — Add `BudgetPreset` (`Fast5s`, `Balanced30s`, `Max115s`, `Custom`), `SolverConfig`, `LockedPlacement`, `SolveProgress` (`complete_sets`, `wasted_area_mm2`, `utilization_pct`, `elapsed_ms`, `strip_length_mm`, `best_output`).
- Modify: `crates/nesting-core/src/geom.rs` — Add Andrew's monotone chain `convex_hull`, `min_height_obb_angle`, flat `EdgeBvh` (`Vec<BvhNode>` with subtree AABB distance pruning), `SpatialIndex` (uniform grid + X-span broad-phase supporting `insert_static_obstacle` and `max_feasible_left_x`), and concave void candidate sampler.
- Modify: `crates/nesting-core/src/solver.rs` — Implement `solve_with_callback(&InputSpec, &SolverConfig, Option<&AtomicBool>, impl FnMut(SolveProgress)) -> SolveOutcome`, multi-set interlocking LNS/SA workers, continuous `(dx, dy, dθ)` micro-compaction, HITL partial-set completion, early-exit guards, and Extension Seam unit test.
- Modify: `crates/nesting-cli/src/main.rs` — Add `--preset <fast|balanced|max>`, `--timeout-ms <u64>`, `--seed <u64>`, `--no-early-stop` flags and stderr live progress summary.

## Tasks & Steps

- [ ] Add `rayon`, `fastrand`, and `smallvec` to `crates/nesting-core/Cargo.toml`; verify `cargo tree -p nesting-cli` remains 100% network-free.
- [ ] Implement `convex_hull` and `min_height_obb_angle` in `geom.rs` so pieces rotated arbitrarily in input JSON align cleanly along `+X`/`+Y`.
- [ ] Implement flat `EdgeBvh` in `geom.rs` for polygons (`> 8` edges) and verify via property/unit tests across 200 random pose pairs that `EdgeBvh::collides_within(g_safe)` matches brute-force `exact_shape_distance < g_safe` 100% identically (`0` false negatives, `0` false positives).
- [ ] Implement `SpatialIndex` in `geom.rs` with `insert_static_obstacle`, `collides_at`, `slide_left_exact` (binary-polished continuous left shift to `g_safe = 1.005 mm`), and `sample_concave_pocket_anchors` (testing interior voids of placed large polygons for small pieces & circles).
- [ ] Build the multi-set anytime solver in `solver.rs`:
  - Stage 1 parallel portfolio over 8 heuristic sort/angle seeds producing first valid `SolveProgress` in `< 200 ms`.
  - Stage 2 target `n_best + 1` strip-length minimizer (`L_used`) using `rayon` worker chunks (short `50..100 ms` cooperative epochs checking `deadline` and `cancel_flag` every piece placement so cancellation latency is `< 30 ms` and hard deadline `115_000 ms` is never exceeded).
  - Continuous local compaction pass (`±2 mm`, `±3°` shrinking step coordinate descent respecting `PiecePreprocess::candidate_angle_bounds`) triggered when `L_used` is within `1.06 * L` to squeeze borderline `n_best + 1` sets inside `L - 0.002`.
  - Immediate termination when `n_best == n_max` or plateau threshold triggers.
- [ ] Implement HITL `locked_placements` seeding in `solver.rs`: validate locked pieces first, group by `set_id` to identify missing piece quantities for incomplete locked sets, pack those missing pieces first, then pack additional complete sets `k+1..`.
- [ ] Add unit tests in `solver.rs`:
  - `test_anytime_beats_or_equals_baseline`: verifies anytime solver achieves `>= baseline n` and `validate_exact == true` on multi-piece concave + circle fixture.
  - `test_early_exit_on_n_max`: sheet sized for exact `n_max = 1` exits in `< 200 ms` even when given a `30_000 ms` budget.
  - `test_cancellation_and_deadline_cap`: pre-triggered `AtomicBool` or `50 ms` timeout returns valid fallback/best within `< 100 ms`.
  - `test_hitl_locked_partial_set_completion`: locks 2 pieces of `set_id = 1`, verifies solver preserves exact locked poses (`<= 1e-9 mm` delta) and completes remaining pieces of `set_id = 1` plus extra sets validly.
  - `test_locked_obstacle_and_restricted_angle_seam` (**Extension Trace Proof**): inserts a central static obstacle polygon + restricts piece angles to `[0, π]`, verifying valid clearance `>= 1.0 mm` from obstacle and reconstructed angle in `{0, π}` within `1e-6 rad`.

## Verification

Run in PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
cargo test --workspace --release
cargo tree -p nesting-cli
cargo run --release -p nesting-cli -- solve crates/nesting-core/tests/fixtures/sample_trouser_and_circle.json --preset fast -o target/anytime_placements.json
cargo run --release -p nesting-cli -- check crates/nesting-core/tests/fixtures/sample_trouser_and_circle.json target/anytime_placements.json
```

**Expected Pass Criteria**:
- All unit tests (including `EdgeBvh` equivalence, `n_max` early-exit `< 200 ms`, HITL lock preservation, and `test_locked_obstacle_and_restricted_angle_seam`) pass with exit code `0`.
- `nesting-cli solve --preset fast` emits progress updates and produces a `VALID: true` output verified by `nesting-cli check` with `violations: 0`.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *`rayon` parallel epochs check cancellation/deadline frequently enough to prevent `> 120s` timeout*: *Break signal*: a single 40-piece placement evaluation takes `> 500 ms` on 256-vertex polygons. *Pre-decided response*: check `Instant::now() >= deadline` inside the per-piece anchor evaluation loop (every 16 candidate anchors), aborting the current epoch immediately and returning the pre-validated `best_solution`.
  2. *`EdgeBvh` pruning never under-estimates segment-to-segment distance*: *Break signal*: `EdgeBvh` reports non-collision when brute-force distance `< g_safe`, caught immediately by `test_edge_bvh_matches_bruteforce` or the mandatory `checker::validate_exact` gate. *Pre-decided response*: account for `point_in_or_on_polygon` containment test alongside `EdgeBvh` boundary distance so completely enclosed pieces always return distance `0.0`.
- **Rollback Strategy**: `solve_baseline` from Phase 1 remains intact as Stage 0 fallback inside `solver.rs`; if an advanced LNS/compaction candidate ever fails `validate_exact` or exceeds budget, Stage 0's verified output is returned untouched.

=== FILE: phase-03-local-streaming-api-and-studio-shell.md ===
---
phase: 3
title: "Local Streaming HTTP/SSE Server & Web Auto-Solver Canvas"
status: pending
priority: P1
effort: "3h"
dependencies: [2]
---

# Phase 3: Local Streaming HTTP/SSE Server & Web Auto-Solver Canvas

## Goal

Connect `nesting-core` to a local Rust HTTP + Server-Sent Events (SSE) server (`nesting-server` on `127.0.0.1:3001`) and build the React + TypeScript + Vite + Tailwind CSS CAD Nesting Studio with live streaming Auto-Solver controls, un-mirrored `+Y`-up SVG vector rendering, and visual IEEE-754 checker diagnostics.

## Requirements

- **Functional Requirements**:
  - **Local Rust Server (`crates/nesting-server`)**:
    - Bind deterministically to `127.0.0.1:3001` (loopback only), enforce `10 MB` JSON body cap, and serve SPA static assets from `web/dist` when built.
    - Single-active-job lifecycle manager (`ActiveJob` mutex + `Arc<AtomicBool>`): starting a new solve or hitting `POST /api/solve/stop` cleanly cancels any running solver thread so orphaned CPU jobs cannot accumulate.
    - Endpoints:
      - `GET /api/health` -> `{"status": "ok", "version": "0.1.0", "dataset_available": bool, "dataset_count": usize}`.
      - `POST /api/validate` -> accepts `{ input: InputSpec, output: OutputSpec }`, runs `nesting-core::checker::validate_exact` in `< 5 ms`, returns `ValidationReport` (including exact witness points).
      - `POST /api/solve` -> accepts `{ input: InputSpec, config: SolverConfig }`, streams `text/event-stream` SSE messages (`event: progress` on each improved valid `n` / heartbeat every `250 ms` with elapsed time, and final `event: complete` with `OutputSpec` + `ValidationReport`).
      - `POST /api/solve/stop` -> signals `cancel_flag.store(true)` on active job, causing solver to emit final `event: complete` with best valid layout found so far.
      - `GET /api/dataset` & `GET /api/dataset/{name}` -> lists and loads training JSON files from `data/ITHackathon/train` with strict `^set_\d{6}\.json$` path-traversal validation (gracefully returning `dataset_available: false` before Phase 5 dataset fetch).
  - **Frontend Auto-Solver & Vector Checker Studio (`web/`)**:
    - Load input via drag-and-drop / file picker (`input.json`), built-in sample fixture button, or dataset selector; import external `placements.json` for instant inspection; export valid `placements.json`.
    - Runtime budget presets (`Fast 5s`, `Balanced 30s`, `Max 115s`, plus custom seconds `1..115`), **Run Auto-Solver** & **Stop** buttons, and live telemetry cards (`Complete Sets n`, `Wasted Area WA mm²`, `Utilization %`, `Elapsed Time`, `Upper Bound n_max`).
    - **SVG CAD Viewport (`CadCanvas.tsx`)**:
      - Bijective coordinate mapping `x_svg = x_math`, `y_svg = W - y_math` so `(0, 0)` renders at bottom-left, `+X` right (`0..L`), `+Y` up (`0..W`), preserving true CCW polygon chirality on screen without mirroring or upside-down text.
      - Render sheet `[0, L] x [0, W]` with dynamic millimeter grid/rulers, distinct accessible per-`set_id` fill/stroke palette, piece ID labels, and true `<circle>` elements for circular pieces.
      - Smooth wheel-zoom around cursor, middle-click / space-drag pan, and "Fit Sheet" reset.
    - **Visual IEEE-754 Vector Checker (`ViolationList.tsx` + Canvas Overlays)**:
      - Highlight out-of-bounds pieces (pulsing red border + offending vertex dot), rigid-fit errors (`> 1e-6 mm` magenta outline), incomplete set warnings, and `< 1 mm` clearance violations (high-contrast red line connecting `witness_a` and `witness_b` + `0.xxx mm` callout pill; clicking any violation zooms canvas to it).
- **Non-Functional Invariants**:
  - Zero native Node C++ addons (`node-gyp`) so `pnpm install` succeeds cleanly on Windows 11 + `node v26.7.0`.
  - Zero external CDN fonts/scripts — 100% offline/airgapped UI rendering.

## Architecture & Data Flow

```text
React Studio (localhost:5173 dev / 127.0.0.1:3001 prod)
  │
  ├── POST /api/solve { input, config } (fetch ReadableStream SSE parser)
  │        │
  │        ▼
  │   nesting-server (Axum 127.0.0.1:3001)
  │   ├── Cancels previous ActiveJob (if any) via AtomicBool
  │   ├── Spawns blocking rayon solver -> mpsc::channel(SolveEvent)
  │   └── Streams SSE `progress` (best valid OutputSpec + metrics) & final `complete`
  │        │
  │        ▼
  ├── Updates React state (placements, ValidationReport, telemetry) in real time
  └── CadCanvas maps Math [x, y] ──► SVG [x, W - y] + renders witness overlays
```

## Files to Create / Modify

- Modify: `Cargo.toml` — Add `"crates/nesting-server"` to workspace `members`.
- Create: `crates/nesting-server/Cargo.toml` — Dependencies: `nesting-core`, `axum = "0.7"`, `tokio` (`rt-multi-thread`, `macros`, `sync`, `signal`, `time`), `tower-http` (`cors`, `fs`, `limit`), `tokio-stream`, `serde`, `serde_json`.
- Create: `crates/nesting-server/src/state.rs` — `AppState`, `ActiveJob` cancellation guard, canonical `^set_\d{6}\.json$` dataset path validator.
- Create: `crates/nesting-server/src/routes.rs` — `/api/health`, `/api/validate`, `/api/solve` (SSE), `/api/solve/stop`, `/api/dataset`, `/api/dataset/:name` + integration tests.
- Create: `crates/nesting-server/src/main.rs` — Loopback server bootstrap on `127.0.0.1:3001` (`NESTING_PORT` override for tests), static `web/dist` fallback, graceful `Ctrl+C` shutdown.
- Create: `web/package.json` — Scripts: `dev`, `build`, `test` (`vitest run`), `typecheck` (`tsc --noEmit`). Dependencies: `react`, `react-dom`, `lucide-react`; DevDependencies: `typescript`, `vite`, `@vitejs/plugin-react`, `tailwindcss`, `@tailwindcss/vite`, `vitest`, `@types/react`, `@types/react-dom`.
- Create: `web/tsconfig.json`, `web/vite.config.ts` (port `5173`, `/api` proxy to `http://127.0.0.1:3001`), `web/index.html`.
- Create: `web/src/index.css`, `web/src/main.tsx`.
- Create: `web/src/types/nesting.ts` — TypeScript interfaces mirroring `InputSpec`, `OutputSpec`, `Placement`, `SolverConfig`, `ValidationReport`, `Violation`, `SolveProgress`.
- Create: `web/src/lib/coords.ts` — `mathToSvg`, `svgToMath`, `polygonToSvgPoints`, `computeFitViewport`, plus unit test `web/src/lib/coords.test.ts` proving orientation/chirality preservation without mirroring.
- Create: `web/src/lib/api.ts` — Typed client for `/api/validate`, `/api/solve` (POST SSE stream reader with `AbortController`), `/api/solve/stop`, `/api/dataset`, plus embedded sample JSON fixture for instant zero-click demo.
- Create: `web/src/components/CadCanvas.tsx` — High-precision SVG CAD canvas with zoom/pan, dynamic `L x W` rulers, set-colored polygons & circles, and violation witness callouts.
- Create: `web/src/components/SolverPanel.tsx` — Input/output file actions, budget presets (`5s` / `30s` / `115s`), live SSE telemetry dashboard, Start/Stop, Export `placements.json`.
- Create: `web/src/components/ViolationList.tsx` — IEEE-754 Vector Checker status panel (`ε = 1e-6 mm`, `g = 1.0 mm`) with click-to-focus diagnostics.
- Create: `web/src/App.tsx` — Main CAD Nesting Studio layout.

## Tasks & Steps

- [ ] Create `crates/nesting-server` and register it in root `Cargo.toml`; verify `cargo tree -p nesting-cli` still has zero network dependencies (confirming clean dependency isolation).
- [ ] Implement `state.rs` and `routes.rs` with `ActiveJob` cancellation, 10 MB body limit, regex filename guard `^set_\d{6}\.json$`, `/api/validate`, and `/api/solve` SSE streaming (emitting `progress` events + `250 ms` elapsed ticks + guaranteed final `complete` event).
- [ ] Add Rust integration tests in `crates/nesting-server/src/routes.rs` exercising `/api/health`, `/api/validate` (valid + `< 1 mm` violation witness), `/api/dataset/..%2FCargo.toml` (`400 Bad Request` traversal rejection), and `/api/solve` SSE completion.
- [ ] Initialize `web/` with `pnpm`, Vite, React 19, TypeScript, Tailwind CSS v4, `lucide-react`, and Vitest.
- [ ] Implement `web/src/lib/coords.ts` and `coords.test.ts` verifying `svgToMath(mathToSvg(p, W), W) == p` and proving an asymmetric L-shaped CCW polygon retains its exact un-mirrored geometry when rendered and round-tripped.
- [ ] Implement `web/src/lib/api.ts` using `fetch` `ReadableStream` SSE parsing (supporting arbitrary-size JSON `POST /api/solve` payloads unlike `GET`-only browser `EventSource`).
- [ ] Build `CadCanvas.tsx`, `SolverPanel.tsx`, `ViolationList.tsx`, and `App.tsx` with clean technical CAD dark-slate styling, high-contrast status indicators, and instant `placements.json` download.

## Verification

Run in PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
cargo test --workspace
cargo tree -p nesting-cli
cd web
pnpm install
pnpm typecheck
pnpm test
pnpm build
cd ..
```

**Expected Pass Criteria**:
- `cargo test --workspace` passes all `nesting-core`, `nesting-cli`, and `nesting-server` route/SSE/security tests (`exit 0`).
- `cargo tree -p nesting-cli` lists zero `axum`/`tokio` dependencies.
- `pnpm typecheck`, `pnpm test` (`coords.test.ts`), and `pnpm build` (`web/dist` bundle emitted) all exit `0` with zero TypeScript or Vite errors.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *Browser `EventSource` cannot send `POST` JSON bodies for custom uploaded `InputSpec`*: Resolved up front by implementing `POST /api/solve` consumption via standard `fetch()` `response.body.getReader()` + `\n\n` SSE frame parser in `web/src/lib/api.ts`, avoiding URL length limits completely.
  2. *Port `3001` or `5173` may be held by a stale dev server*: *Break signal*: `AddrInUse` on server startup. *Pre-decided response*: inspect via `netstat -ano | findstr :3001` on Windows and terminate only owned stale `nesting-server.exe` process before restarting; `routes.rs` tests use ephemeral in-process `tower::ServiceExt::oneshot` requiring zero open OS ports.
- **Rollback Strategy**: `nesting-server` and `web/` are strictly additive consumers of `nesting-core`; reverting `crates/nesting-server` and `web/` leaves the standalone `nesting-cli` and `nesting-core` solver 100% functional.

=== FILE: phase-04-interactive-cad-editor-and-hitl.md ===
---
phase: 4
title: "Interactive Semi-Automatic CAD Editor & HITL Override"
status: pending
priority: P1
effort: "2.5h"
dependencies: [3]
---

# Phase 4: Interactive Semi-Automatic CAD Editor & HITL Override

## Goal

Turn the Web Studio into an interactive Semi-Automatic CAD Editor supporting `+Y`-up drag-and-drop translation, continuous `0°..360°` CCW rotation without reflection or cumulative drift, piece/set locking, undo/redo, and one-click **"Solve / Compact Remaining"** human-in-the-loop (HITL) optimization.

## Requirements

- **Functional Requirements**:
  - **Zero-Drift, Zero-Reflection Client Rigid Engine (`web/src/lib/rigid.ts`)**:
    - Every placed piece tracks canonical pose `{ set_id, piece_id, tx, ty, thetaRad, locked }` in official `+Y`-up math space.
    - When importing an external `placements.json` or receiving solver SSE layouts, recover `(tx, ty, thetaRad)` via 2D `SO(2)` Procrustes (`extractRigidPose`), preserving untouched raw coordinates unless edited; on any user edit, synthesize `vertices` fresh in a single step from canonical `input.pieces` (`P_i`) via `Q_i = T + Rot(thetaRad) * P_i` formatted to 12 decimals. Reflection (`det = -1`) is structurally unrepresentable.
  - **Interactive SVG Manipulation (`CadCanvas.tsx`)**:
    - Click to select piece (highlighting piece + parent `set_id` siblings); drag piece to translate (`Δx_math = Δx_svg / zoom`, `Δy_math = -Δy_svg / zoom`).
    - Drag SVG rotation handle extending from piece centroid to rotate continuously `0°..360°` CCW in math space (`atan2(py_math - cy_math, px_math - cx_math)`), with `Shift`-key `15°` angle snapping.
    - Visual padlock badge on locked pieces; locked pieces ignore accidental pointer drags until unlocked.
    - Trigger debounced (`/api/validate`, `40 ms` throttle during drag + immediate on pointer-up) exact Rust IEEE-754 validation so clearance `< 1 mm` and sheet boundary violations light up live as the user drags/rotates!
  - **Piece & Set Inspector + HITL Override (`PieceInspector.tsx`)**:
    - Display piece catalog (`id`, `quantity`, dimensions/radius, area) and placed sets accordion (`set_id`, piece count completeness, lock entire set toggle, remove set, **"Add New Complete Set"** staging template at top-right staging margin for manual arrangement).
    - Precision numeric inputs for selected piece: `X (mm)`, `Y (mm)`, `Angle θ (0°..360°)`, quick `+90°` / `180°` CCW buttons, Lock/Unlock (`L`), and Undo/Redo (`Ctrl+Z` / `Ctrl+Y`, up to 50 snapshots).
    - **"Solve / Compact Remaining" (HITL Button)**: Collects all locked pieces (`locked: true`) as `locked_placements` in `SolverConfig` and invokes `POST /api/solve` SSE stream so `nesting-core` preserves every human-locked placement verbatim, completes any partially-locked sets, and packs/compacts additional complete sets in the remaining sheet space.
    - Track session provenance state (`AI Auto-Nested` vs `Human-Edited / HITL Override` + manual edit count) for Phase 6 Responsible AI transparency (Điều 10.3).
- **Non-Functional Invariants**:
  - Even after 1,000 consecutive drag and rotation interactions on a 256-vertex polygon, Procrustes rigid-fit error in `nesting-core::checker` MUST remain `<= 1e-11 mm` (`100,000x` inside `ε = 1e-6 mm`).
  - Exported `placements.json` warns clearly if current manual edits contain unresolved checker violations, while offering "Export Validated JSON" or "Auto-Repair / Solve Remaining".

## Architecture & Data Flow

```text
User Pointer Drag / Rotate / Numeric Input on Selected Piece
  │
  ├── Convert SVG pointer (px_svg, py_svg) ──► Math (px_math, W - py_svg)
  ├── Update pose { tx, ty, thetaRad ∈ [0, 2π) } (blocked if piece.locked == true)
  ├── Recompute Q_i = T + Rot_CCW(thetaRad) * P_i directly from canonical InputSpec
  │
  ├──► Render 60fps SVG frame immediately + push snapshot on pointer-up (Undo stack)
  └──► POST /api/validate ──► Exact Rust IEEE-754 Checker ──► Update SVG Violation Overlays

User Clicks "Solve / Compact Remaining" (HITL)
  │
  └──► Filter placements where locked == true ──► SolverConfig.locked_placements
         └──► POST /api/solve (SSE) ──► Rust Solver keeps locked poses fixed & packs remaining sets
```

## Files to Create / Modify

- Create: `web/src/lib/rigid.ts` — `extractRigidPose`, `applyRigidPose`, `normalizeAngleRad`, `round12`, plus `web/src/lib/rigid.test.ts` testing 1,000 sequential random drags/rotations against `SO(2)` Procrustes error `< 1e-11 mm` and verifying CCW direction parity.
- Create: `web/src/components/PieceInspector.tsx` — Piece catalog, per-`set_id` completeness & lock manager, selected piece numeric `X / Y / θ°` controls, Add/Delete Complete Set, Undo/Redo toolbar, and **"Solve / Compact Remaining"** HITL trigger.
- Modify: `web/src/components/CadCanvas.tsx` — Add pointer hit-testing, `+Y`-up drag translation, centroid rotation handle (`0°..360°` CCW + `Shift` `15°` snap), lock padlock icon overlay, and keyboard shortcuts (`L` lock, `R` +90° CCW, `Escape` deselect, `Ctrl+Z`/`Ctrl+Y`).
- Modify: `web/src/types/nesting.ts` & `web/src/lib/api.ts` — Add `EditorPlacementState`, `ProvenanceStats`, and wire `locked_placements` into `SolverConfig` for `POST /api/solve`.
- Modify: `crates/nesting-server/src/routes.rs` — Add integration test `test_solve_with_locked_placements_sse` verifying HTTP -> `nesting-core` HITL round-trip preserves locked coordinates within `1e-9 mm` and emits a valid complete-set solution.
- Modify: `web/src/App.tsx` — Integrate 3-column Studio workspace (`PieceInspector` left, `CadCanvas` center, `SolverPanel` + `ViolationList` right), undo/redo state reducer, and HITL provenance tracking.

## Tasks & Steps

- [ ] Implement `web/src/lib/rigid.ts` and unit tests in `web/src/lib/rigid.test.ts` proving 1,000 chained manual edits accumulate zero drift (`< 1e-11 mm`) and never invert CCW winding.
- [ ] Upgrade `CadCanvas.tsx` with interactive piece selection, smooth math-space drag translation, visual rotation handle around piece centroid (`0°..360°` CCW), lock indicators, and throttled live `/api/validate` calls.
- [ ] Build `PieceInspector.tsx` with set completeness breakdown, piece/set lock toggles, exact numeric `X`, `Y`, `θ°` inputs, "Add Complete Set" / "Delete Set", and **"Solve / Compact Remaining"**.
- [ ] Add `test_solve_with_locked_placements_sse` in `crates/nesting-server/src/routes.rs` proving locked placements survive end-to-end HTTP SSE solving unchanged and pass `validate_exact`.
- [ ] Wire Undo/Redo history stack, keyboard shortcuts, and violation-aware `placements.json` export confirmation in `App.tsx`.

## Verification

Run in PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
cargo test --workspace
cd web
pnpm typecheck
pnpm test
pnpm build
cd ..
```

**Expected Pass Criteria**:
- `cargo test --workspace` passes including `test_solve_with_locked_placements_sse` (`exit 0`).
- `pnpm test` passes `coords.test.ts` and `rigid.test.ts` (1,000-step drift `< 1e-11 mm`, `det = +1`, CCW angle verification).
- `pnpm typecheck` and `pnpm build` exit `0`.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *Screen-space pointer drag while zoomed/panned could desync from SVG world coordinates*: *Break signal*: piece jumps or lags cursor during drag at `3x` zoom. *Pre-decided response*: use native `SVGSVGElement.getScreenCTM().inverse()` (with unit-tested math fallback `(clientX - panX) / scale`) to convert `PointerEvent` coordinates directly into SVG viewBox units `[0..L, 0..W]` before applying `y_math = W - y_svg`.
  2. *User locks two overlapping pieces (`< 1 mm` apart) and clicks "Solve / Compact Remaining"*: *Break signal*: locked pieces themselves violate `1.0 - 1e-6 mm` clearance, making any superset layout invalid. *Pre-decided response*: `solver.rs` runs `validate_exact` on `locked_placements` (ignoring set-completeness temporarily) at entry; if user-locked pieces already collide or sit out-of-bounds, return a structured actionable error message to the UI highlighting the conflicting locked pair instead of silently discarding user locks.
- **Rollback Strategy**: Revert interactive handlers in `CadCanvas.tsx` and `PieceInspector.tsx` to read-only inspection while keeping Phase 3 Auto-Solver and Vector Checker completely intact.

=== FILE: phase-05-batch-benchmark-and-dataset-analytics.md ===
---
phase: 5
title: "1000-File Batch Benchmark Runner & Dataset Analytics"
status: pending
priority: P1
effort: "2h"
dependencies: [3, 4]
---

# Phase 5: 1000-File Batch Benchmark Runner & Dataset Analytics

## Goal

Fetch the official 1,000-file `miqua2308/ITHackathon` training dataset (`train/set_000000.json`..`set_000999.json`) and deliver both a zero-network CLI batch benchmark command (`nesting-cli bench`) and an interactive Web Benchmark & Dataset Analytics view with CSV/JSON reporting and one-click CAD inspection.

## Requirements

- **Functional Requirements**:
  - **Idempotent Dataset Acquisition (`scripts/fetch-dataset.ps1`)**:
    - Clone `https://github.com/miqua2308/ITHackathon.git` (`--depth 1`) into gitignored `data/ITHackathon` if absent, verify presence of `train/set_000000.json`..`set_000999.json` (`1000` files), and print summary stats.
  - **Offline CLI Batch Benchmark (`nesting-cli bench`)**:
    - Subcommand `nesting-cli bench --dir data/ITHackathon/train [--limit N] [--stride K] [--timeout-ms M] [--preset fast|balanced|max] [--csv-out path.csv] [--json-out path.json]`.
    - Evaluate selected dataset files sequentially (so per-file `rayon` multi-threading inside `nesting-core` mirrors real single-instance competition evaluation timing without CPU cross-talk!) or via configurable `--file-jobs`.
    - Mandatory **Exact Checker Gate** on every single file: run `checker::validate_exact` on the serialized-and-reparsed `OutputSpec` of every file; assert `invalid_count == 0` (nonzero invalid count exits CLI with non-zero code `2`!).
    - Compute aggregate metrics: files evaluated, `valid_count`, `invalid_count`, total & mean `complete_sets (n)`, mean & median `utilization_pct`, mean `wasted_area_mm2`, `p50` / `p95` / `max` solve runtime `ms`, plus input distribution stats (piece types `6..16`, total pieces/set `9..40`, vertex count `4..96`, `A_set` mm²).
  - **Web Studio Dataset Browser & Batch Analytics (`BenchmarkView.tsx` + `/api/bench`)**:
    - Dataset quick-picker in Studio toolbar to load any `set_000000.json`..`set_000999.json` directly into the CAD Canvas.
    - `POST /api/bench` (SSE stream) & `POST /api/bench/stop` in `nesting-server` (sharing the single-active-job `ActiveJob` cancellation mutex) supporting quick stratified slices (e.g. `20 files (stride 50)`, `100 files (stride 10)`, `Custom range`, or `All 1000 files` with per-file budget `250ms..5000ms`), plus ability to import an offline `nesting-cli bench --json-out` report file directly into the UI for instant visualization of full 1,000-file runs!
    - Pure-SVG analytics charts (zero heavy charting library bloat): Utilization % histogram, Total Pieces-per-Set vs Achieved `n` scatter plot, KPI summary cards, sortable per-file result table, Export CSV button, and **"Open in CAD Studio"** row button loading both the file's `InputSpec` and benchmark `OutputSpec` straight into `CadCanvas`!
- **Non-Functional Invariants**:
  - `data/ITHackathon/` MUST remain gitignored so 1,000 dataset JSONs are never committed to the team's submission repository.
  - Zero test-case fingerprinting: `bench` reads each JSON into `InputSpec` and passes `&InputSpec` alone to `nesting-core::solver`.

## Architecture & Data Flow

```text
data/ITHackathon/train/set_000000..000999.json
       │
       ├──► nesting-cli bench --dir ... --csv-out target/bench.csv --json-out target/bench.json
       │      └── Per file: parse InputSpec -> solve_with_callback -> JSON roundtrip -> validate_exact
       │                    (hard fail exit 2 if ANY file fails validate_exact or exceeds timeout)
       │
       └──► nesting-server POST /api/bench (SSE per-file progress) OR Import target/bench.json
              └── BenchmarkView.tsx: KPI Cards + SVG Utilization Histogram + Scatter + "Open in CAD Studio"
```

## Files to Create / Modify

- Create: `scripts/fetch-dataset.ps1` — PowerShell script cloning/verifying `https://github.com/miqua2308/ITHackathon.git` into `data/ITHackathon`.
- Modify: `crates/nesting-core/src/model.rs` — Add `BenchFileRecord` and `BenchSummary` (`files_evaluated`, `valid_count`, `invalid_count`, `mean_sets`, `mean_utilization_pct`, `median_utilization_pct`, `mean_wasted_area_mm2`, `p50_ms`, `p95_ms`, `max_ms`, `records: Vec<BenchFileRecord>`).
- Modify: `crates/nesting-cli/src/main.rs` — Implement `bench` subcommand with `--dir`, `--limit`, `--stride`, `--timeout-ms`, `--preset`, `--csv-out`, `--json-out`, deterministic sorting of `set_*.json`, and strict post-serialization `validate_exact` assertion.
- Modify: `crates/nesting-server/src/routes.rs` — Add `POST /api/bench` (SSE per-file progress + final `BenchSummary`) and `POST /api/bench/stop`.
- Modify: `web/src/types/nesting.ts` & `web/src/lib/api.ts` — Add `BenchRequest`, `BenchFileRecord`, `BenchSummary`, and `runBenchStream` / `stopBench` helpers.
- Create: `web/src/components/BenchmarkView.tsx` — Stratified/full batch controls, JSON report importer, live progress bar, KPI cards, pure-SVG utilization histogram & piece-count scatter chart, sortable results table, CSV export, and "Open in CAD Studio" loader.
- Modify: `web/src/App.tsx` — Add top-level mode switch (`CAD Nesting Studio` | `Dataset & Batch Benchmark`) and toolbar quick-loader for `set_000000..set_000999`.

## Tasks & Steps

- [ ] Create and run `scripts/fetch-dataset.ps1` to verify all `1000` official `train/set_000000.json`..`set_000999.json` files parse cleanly under `nesting-core::checker::validate_input_spec`.
- [ ] Implement `BenchFileRecord` / `BenchSummary` in `model.rs` and `nesting-cli bench` in `crates/nesting-cli/src/main.rs` with CSV + JSON export and hard exit-code `2` if `invalid_count > 0`.
- [ ] Add `POST /api/bench` SSE streaming and `POST /api/bench/stop` to `crates/nesting-server/src/routes.rs` reusing `ActiveJob` cancellation, plus route unit test on a temp 3-file directory.
- [ ] Build `BenchmarkView.tsx` with live SSE batch runner, offline `bench.json` loader (allowing instant visualization of full 1,000-file CLI sweeps), SVG histogram & scatter analytics, CSV export, and one-click transfer of any benchmark result into `CadCanvas`.
- [ ] Run a real stratified + full validation sweep over `data/ITHackathon/train` verifying `1000/1000` input parse success and `0` invalid placements across real trouser contours (`6..16` piece types, `4..96` vertices).

## Verification

Run in PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/fetch-dataset.ps1
cargo run --release -p nesting-cli -- bench --dir data/ITHackathon/train --stride 20 --timeout-ms 500 --csv-out target/bench_50.csv --json-out target/bench_50.json
cargo test --workspace
cd web
pnpm typecheck
pnpm test
pnpm build
cd ..
```

**Expected Pass Criteria**:
- `scripts/fetch-dataset.ps1` reports `Verified 1000 training files in data/ITHackathon/train`.
- `nesting-cli bench` evaluates 50 stratified official files (`set_000000`, `set_000020`, ..., `set_000980`), prints summary table with `invalid_count: 0`, writes `target/bench_50.csv` and `target/bench_50.json`, and exits `0`.
- `cargo test --workspace`, `pnpm typecheck`, `pnpm test`, and `pnpm build` all exit `0`.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *GitHub network fetch of `miqua2308/ITHackathon` could be slow or offline on demo day*: *Break signal*: `git clone` fails when offline. *Pre-decided response*: `scripts/fetch-dataset.ps1` exits `0` immediately whenever `data/ITHackathon/train/set_000999.json` already exists locally (zero network needed once cached today), and the Web Studio gracefully supports arbitrary local directory/file upload when `dataset_available == false`.
  2. *Running all 1,000 files at `30s` each would take 8.3 hours*: *Break signal*: user clicks "All 1000 files" in UI expecting a 1-minute demo. *Pre-decided response*: default UI preset uses stratified `50 files (stride 20) @ 500 ms` (`~25s` live demo) AND supports `All 1000 files @ 200 ms` (`~3.3 min` full dataset sweep!) plus instant load of pre-generated `docs/bench-1000.json`.
- **Rollback Strategy**: Delete `target/bench_*` artifacts and revert `BenchmarkView.tsx` tab if needed; core CAD Studio and `nesting-cli solve/check` remain unaffected.

=== FILE: phase-06-compliance-drawer-docs-and-submission-gate.md ===
---
phase: 6
title: "Responsible AI Compliance Drawer, OSS Inventory & Submission Gate"
status: pending
priority: P1
effort: "2h"
dependencies: [4, 5]
---

# Phase 6: Responsible AI Compliance Drawer, OSS Inventory & Submission Gate

## Goal

Maximize the 10-point Responsible AI & Compliance rubric (Tie-breaker #3: Điều 10, 11, 15, 22) and Presentation/Completeness scores by adding an automated OSS license attribution generator, the in-app Responsible AI & Compliance Drawer, official Section B3/B5 benchmark documentation, `README.md`, and a deterministic end-to-end submission verification gate.

## Requirements

- **Functional Requirements**:
  - **Automated Third-Party OSS License Inventory (`scripts/generate-oss-notices.ps1` — Điều 22)**:
    - Extract exact resolved Rust crates (`cargo metadata --format-version 1`) and frontend npm packages (`pnpm licenses list --json` in `web/`), emitting `docs/oss-licenses.json` and `web/src/generated/oss-licenses.json` (`name`, `version`, `ecosystem`, `license`, `repository`) and failing if any GPL/AGPL copyleft or unknown non-permissive package is detected.
  - **Responsible AI & Compliance Drawer (`web/src/components/ComplianceDrawer.tsx`)**:
    - Accessible from the top Studio header alongside a live **Layout Provenance Pill** (`AI Auto-Nested` vs `Human-Guided HITL (N edits)` | `IEEE-754 Verified ✓`):
      1. **Điều 10.3 — AI Transparency & Human-in-the-Loop Oversight**: Clearly labels automated heuristic/metaheuristic placements, displays the active session's human override audit trail (locked pieces, manual transforms, HITL compactions), and documents how the deterministic IEEE-754 Vector Checker (`ε = 1e-6 mm`) gates every AI output before export.
      2. **Điều 11 — Data Privacy & Zero-PII Architecture**: Certifies 100% localhost execution (`127.0.0.1`), zero PII collection, zero cloud telemetry/trackers, and strict geometric-only schema ingestion (`L, W, pieces`).
      3. **Điều 22 — Intellectual Property & Open-Source Attribution**: Searchable, filterable inventory table rendering `web/src/generated/oss-licenses.json` across both Rust (`Cargo`) and Web (`pnpm`) dependencies.
  - **Official Benchmark Report & Registration Dossier Readiness (`docs/benchmark-report.md` & `scripts/export-b3-b5-report.ps1`)**:
    - Run `nesting-cli bench` across the **full 1,000-file official training dataset** (`--dir data/ITHackathon/train --timeout-ms 250`, ~3–4 minutes total) plus a high-budget stratified benchmark (`50 files @ 5000 ms`), generating `docs/benchmark-report.md` with exact reproducible tables ready to paste directly into **Section B3 (Architecture & Algorithm)** and **Section B5 (Preliminary Experimental Results)** of `01 - Hồ sơ đăng ký.doc`.
  - **Deliverable `README.md` & Single-Binary Production Verification (Điều 12)**:
    - Author `README.md` covering: Problem & Mathematical Guarantees, System Architecture (Core / CLI / Server / Web Studio), Quickstart Build & Run (`cargo` + `pnpm`), Zero-Network CLI Evaluation Command, 3-Minute Live Demo Script, Full-1000 Benchmark Summary, Final Round Extensibility (Điều 9), and Responsible AI & OSS License Compliance (Điều 10, 11, 22).
    - Verify `nesting-server` serves the compiled `web/dist` production bundle cleanly on `http://127.0.0.1:3001` so judges can also launch the entire full-stack product with a single command (`cargo run --release -p nesting-server`).
- **Non-Functional Invariants**:
  - `git status` at completion must contain zero secrets, zero `.env` files, zero `data/ITHackathon` files, and zero untracked build artifacts.
  - All claims in `README.md` and `docs/benchmark-report.md` must come from actual verified `nesting-cli bench` execution receipts — zero fabricated numbers.

## Architecture & Data Flow

```text
Cargo.lock + web/pnpm-lock.yaml ──► scripts/generate-oss-notices.ps1
                                        ├──► docs/oss-licenses.json
                                        └──► web/src/generated/oss-licenses.json ──► ComplianceDrawer.tsx

data/ITHackathon/train (1000 files) ──► scripts/export-b3-b5-report.ps1 (nesting-cli bench)
                                        └──► docs/benchmark-report.md (0% invalid proof + B3/B5 tables)

web/dist (pnpm build) ──► served by crates/nesting-server (http://127.0.0.1:3001)
```

## Files to Create / Modify

- Create: `scripts/generate-oss-notices.ps1` — PowerShell extractor generating `docs/oss-licenses.json` and `web/src/generated/oss-licenses.json` with permissive-license assertion.
- Create: `docs/oss-licenses.json` & `web/src/generated/oss-licenses.json` — Generated machine-verified third-party license manifests.
- Create: `web/src/components/ComplianceDrawer.tsx` — Slide-over drawer with Điều 10.3 AI/HITL provenance log, Điều 11 Zero-PII & offline proof, and Điều 22 searchable OSS attribution table.
- Modify: `web/src/App.tsx` — Mount provenance status pill and `Compliance & Responsible AI` drawer button in Studio header.
- Create: `scripts/export-b3-b5-report.ps1` — Automated benchmark runner executing the 1,000-file sweep + stratified deep sweep and compiling `docs/benchmark-report.md`.
- Create: `docs/benchmark-report.md` — Verified benchmark tables & architecture summary formatted for `01 - Hồ sơ đăng ký` Sections B3 & B5.
- Create: `README.md` — Root project documentation, setup/CLI/demo instructions, architecture, and OSS attribution summary.

## Tasks & Steps

- [ ] Write and run `scripts/generate-oss-notices.ps1` to generate `docs/oss-licenses.json` and `web/src/generated/oss-licenses.json`; verify every Rust and npm dependency carries a permissive SPDX license (MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0, Zlib).
- [ ] Implement `web/src/components/ComplianceDrawer.tsx` and wire the live AI/HITL provenance badge + session override audit log in `web/src/App.tsx`.
- [ ] Add component/unit tests in `web/src/components/ComplianceDrawer.test.ts` (or `oss-licenses` schema test) verifying non-empty Cargo & pnpm license entries and provenance state transitions (`AI Auto-Nested` -> `Human-Guided HITL` on drag/rotate/lock).
- [ ] Write and run `scripts/export-b3-b5-report.ps1` to execute `nesting-cli bench` over all `1,000` files in `data/ITHackathon/train` (`invalid_count == 0` mandatory gate) + stratified `50`-file `Balanced` benchmark, producing `docs/benchmark-report.md`.
- [ ] Write root `README.md` with exact build/run commands, zero-network CLI evaluation syntax, Web CAD Studio + HITL demo script, verified benchmark metrics from `docs/benchmark-report.md`, Final Round (Điều 9) extension architecture, and Điều 10/11/22 compliance summary.
- [ ] Execute the full **Submission Verification Gate**: full workspace Rust tests, CLI zero-network dependency check, `pnpm build`, production single-server smoke check on `http://127.0.0.1:3001/api/health` and `/`, and clean `git status` check.

## Verification

Run in PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/generate-oss-notices.ps1
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/export-b3-b5-report.ps1
cargo test --workspace --release
cargo tree -p nesting-cli
cd web
pnpm typecheck
pnpm test
pnpm build
cd ..
```

**Expected Pass Criteria**:
- `scripts/generate-oss-notices.ps1` exits `0`, writing `docs/oss-licenses.json` and `web/src/generated/oss-licenses.json` with `0` copyleft/unlicensed violations.
- `scripts/export-b3-b5-report.ps1` exits `0`, confirming `1000/1000` official training files solved with `invalid_count: 0` and generating `docs/benchmark-report.md`.
- `cargo test --workspace --release`, `pnpm typecheck`, `pnpm test`, and `pnpm build` all exit `0`.
- `cargo tree -p nesting-cli` confirms zero network dependencies in the standalone CLI binary.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *`pnpm licenses list --json` output shape varies across pnpm major versions (`pnpm 10.33.2`)*: *Break signal*: PowerShell JSON property lookup misses license array grouping (`{ "MIT": [ ... ] }` vs flat list). *Pre-decided response*: handle `pnpm 10` license-keyed map format (`PSObject.Properties` iterating license SPDX keys -> package arrays) with fallback inspection of `node_modules/*/package.json` if needed, asserted non-empty (`count >= 5`) in `generate-oss-notices.ps1`.
  2. *Last-minute documentation drift from actual CLI flags*: *Break signal*: a command in `README.md` fails copy-paste execution. *Pre-decided response*: verify every `nesting-cli --help` flag and execute each `README.md` command verbatim during the final submission gate before marking Phase 6 complete.
- **Rollback Strategy**: Regenerate `oss-licenses.json` and `docs/benchmark-report.md` deterministically via their scripts at any time; `ComplianceDrawer.tsx` is an isolated read-only UI surface that cannot regress solver or checker correctness.
