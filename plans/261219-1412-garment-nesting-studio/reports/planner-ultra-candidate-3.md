# Anonymized Plan — Candidate D

=== FILE: plan.md ===
---
title: "IT Hackathon 2026 — CAD Nesting Studio & Complete-Set Garment Solver"
description: "Vertical-slice implementation plan for a high-performance Rust 2D irregular complete-set nesting engine, offline CLI, local SSE server, and React CAD Nesting Studio with exact IEEE-754 vector verification."
status: pending
priority: P1
effort: 20h
branch: main
tags: [feature, backend, frontend, api, critical]
blockedBy: []
blocks: []
created: 2026-12-19
---

# CAD Nesting Studio & Complete-Set Garment Solver Plan

## Overview

Deliver a shippable end-to-end 2D irregular garment marker-making system before `2026-12-20 23:59 GMT+7`: a pure-Rust computational geometry & multi-core complete-set nesting library (`nesting-core`), an air-gapped evaluation CLI (`nesting-cli`), a loopback HTTP + SSE server (`nesting-server`), and a React/TypeScript/Tailwind **CAD Nesting Studio** (`web/`). Every layout is gated by an exact IEEE-754 Official Vector Checker (`ε = 1e-6 mm`, proper $SO(2)$ rigid fit, `[-ε, L+ε] × [-ε, W+ε]` sheet bounds, true analytical circles, and `>= 1.0 - 1e-6 mm` pairwise clearance).

## Acceptance Criteria

- **100% Official Checker Validity**: Zero partial sets, zero reflections, `>= 1.0 - 1e-6 mm` gap (internal `g_safe = 1.005 mm`, `δ_sheet = 0.002 mm`), coordinates serialized to 12 fixed decimals (`{:.12}`), finishing strictly `< 120s` (`<= 114s` hard cutoff) with empty `{"placements": []}` fallback if `n = 0`.
- **Anti-Cheat & Offline Integrity**: `nesting-core` and `nesting-cli` have zero network crates and zero input fingerprinting; `web/` bundles all assets locally with zero CDN calls.
- **Full CAD Studio & Rubric Coverage**: Live SSE auto-solver (`5s`/`30s`/`115s`), `+Y`-up ↔ SVG canvas with 60-FPS vector violation witnesses, drag/rotate (`0°..360°`), piece/set locking, `"Solve / Compact Remaining"`, 1,000-file `ITHackathon` benchmark runner, and Responsible AI Drawer (Điều 10, 11, 15, 22).

## Scope Challenge (`HOLD SCOPE`)

- **Existing code**: Empty workspace (`F:\Nam\UIT\IU Hackathon 2026`); `rustc 1.91.1`, `cargo 1.91.1`, `node v26.7.0`, `pnpm 10.33.2` verified.
- **Requested scope**: Full Web CAD Studio + Rust Native Solver + Offline CLI + 1,000-file Benchmark Runner + Responsible AI Drawer. Zero unrequested bloat (no auth, no DB, no Docker, no C++ FFI).
- **Complexity justification**: 3 Rust crates (`nesting-core`, `nesting-cli`, `nesting-server`) + `web/` (~26 source files) across 6 vertical-slice phases are required to mechanically isolate zero-network `nesting-cli` from `axum` (`nesting-server`) while sharing 100% of geometry/solver code and guaranteeing a valid offline deliverable by Phase 2 (`6h`).

## Extension Trace (Vòng Chung kết — Điều 9 Evolution Boundary)

- **Credible Final Round Variant**: **Fabric Defect Forbidden Zones + Per-Piece Grainline Angle Constraints** on inherited Preliminary Round code.
- **Stable Contracts**: `+Y`-up coordinate frame, `{"placements": [...]}` output schema, `geometry.rs`/`checker.rs` exact distance + $SO(2)$ rigid-fit math, `PlacementArena` static-obstacle pipeline, `/api/solve` SSE lifecycle, and `mathToSvg` UI projection.
- **Changing Pieces**: Add `#[serde(default)]` `defects` on `ProblemInput` and `allowed_angles` on `PieceSpec` (`model.rs`); check defect clearance in `checker.rs` & `web/src/geometry/checker.ts`; seed defects into `PlacementArena::with_obstacles` and filter `candidate_angles(piece)` (`solver.rs`); render hatched defect overlays & angle snaps in `web/`.
- **Proof Seam (Zero Plugin Bloat)**: `PlacementArena::with_obstacles` (built for Phase 3/4 locked pieces) and pure `candidate_angles(piece)` are verified by `cargo test -p nesting-core solver_respects_static_obstacles_and_angle_set`.

## Phases

| Phase | Name | Effort | Dependencies | Status |
|-------|------|--------|--------------|--------|
| 1 | [Core Geometry Kernel & Exact IEEE-754 Official Checker](./phase-01-core-geometry-and-checker.md) | 3h | None | Pending |
| 2 | [Vertical-Slice Baseline Complete-Set Solver & Offline CLI](./phase-02-baseline-solver-and-offline-cli.md) | 3h | Phase 1 | Pending |
| 3 | [Anytime Multi-Core Interlocking Engine & Local SSE Server](./phase-03-anytime-engine-and-sse-server.md) | 4h | Phases 1, 2 | Pending |
| 4 | [Interactive CAD Nesting Studio, Vector Canvas & HITL Editor](./phase-04-cad-nesting-studio-and-editor.md) | 5h | Phase 3 | Pending |
| 5 | [1000-File Benchmark Analytics & Responsible AI Compliance Drawer](./phase-05-benchmark-analytics-and-compliance.md) | 3h | Phases 3, 4 | Pending |
| 6 | [Adversarial Hardening, Single-Binary Packaging & Submission Docs](./phase-06-hardening-packaging-and-submission.md) | 2h | Phases 1–5 | Pending |

## Dependencies

- **Rust Toolchain**: `rustc 1.91.1` / `cargo 1.91.1` (`serde`, `serde_json`, `rayon`, `rand_chacha`, `clap`, `axum`, `tokio`, `tower-http` — 100% pure Rust, MIT/Apache-2.0).
- **Web Toolchain**: `node v26.7.0` / `pnpm 10.33.2` (`react`, `typescript`, `vite`, `tailwindcss`, `lucide-react`, `vitest`).
- **Official Dataset**: `https://github.com/miqua2308/ITHackathon.git` cloned to gitignored `data/ITHackathon/train` (`set_000000.json`..`set_000999.json`).

=== FILE: phase-01-core-geometry-and-checker.md ===
---
phase: 1
title: "Core Geometry Kernel & Exact IEEE-754 Official Checker"
status: pending
priority: P1
effort: "3h"
dependencies: []
---

# Phase 1: Core Geometry Kernel & Exact IEEE-754 Official Checker

## Goal

Initialize the pure-Rust Cargo workspace and implement the provably exact IEEE-754 geometry primitives, 12-decimal JSON data contracts, and Official Vector Checker (`ε = 1e-6 mm`) exposed through `nesting-core` and `nesting-cli check`.

## Requirements

- **Functional**:
  - Parse and validate official input JSON (`L`, `W` positive integers; `<= 30` piece types; `sum(quantity) <= 40`; polygons with `3..=256` distinct consecutive vertices, simple non-self-intersecting contour, strictly positive CCW signed area; circles with integer `radius >= 1`).
  - Parse and validate official output JSON (`{"placements": [...]}`), supporting both empty `[]` (`n = 0, WA = L * W`) and multi-set placements (`set_id`, `piece_id`, `vertices` or `center`).
  - Enforce **Complete-Set Integrity**: every distinct `set_id` present in `placements` must contain the exact `quantity` of every `piece_id` in input `pieces`; partial sets, duplicate/extra pieces, or shape-kind mismatches fail immediately.
  - Enforce **Proper $SO(2)$ Rigid Transform Fit (`ε = 1e-6 mm`, NO reflection/scaling)**: given input vertices $P_0..P_{m-1}$ and submitted vertices $Q_0..Q_{m-1}$ (exact same count $m$ and index order), compute centroids $\bar{P}, \bar{Q}$ and complex cross-covariance $C = \sum (p_{ix} q_{ix} + p_{iy} q_{iy})$, $S = \sum (p_{ix} q_{iy} - p_{iy} q_{ix})$, $R = \text{hypot}(C, S)$, $(\cos\theta, \sin\theta) = R > 0 \ ? \ (C/R, S/R) : (1, 0)$, $T = \bar{Q} - \text{Rot}(\theta)\bar{P}$, and canonical $\hat{Q}_i = T + \text{Rot}(\theta) P_i$. Reject if $\max_i \|Q_i - \hat{Q}_i\|_2 > 10^{-6}\text{ mm}$. Run all subsequent checks on $\hat{Q}_i$ (and exact input `radius` at submitted `center` for circles).
  - Enforce **Sheet Containment**: every $\hat{Q}_i$ inside $[-\varepsilon, L + \varepsilon] \times [-\varepsilon, W + \varepsilon]$; every circle `[cx - r, cx + r] ⊆ [-ε, L + ε]` and `[cy - r, cy + r] ⊆ [-ε, W + ε]`. Sheet boundary touch is valid (`g` does not apply to sheet walls).
  - Enforce **Exact Cutting Gap `g = 1.0 mm`**: minimum Euclidean distance between every pair of placed pieces (polygon-polygon, polygon-circle, circle-circle, including concave hollows and full interior containment) must satisfy $\text{dist} \ge 1.0 - 10^{-6}\text{ mm}$. Circles are evaluated analytically (never polygon-approximated).
  - Return rich `ValidationReport` structs carrying `valid: bool`, `complete_sets_n: usize`, `wa: f64`, `utilization_pct: f64`, and structured `Violation` diagnostics (including exact closest witness points `witness_a: [f64; 2]`, `witness_b: [f64; 2]`, `distance_mm: f64`) for downstream Web SVG rendering.
  - Format serialized coordinates in `SolutionOutput` to 12 fixed decimal places (`{:.12}`), clamping `-0.0` (`|v| < 1e-15`) to `0.000000000000`.
- **Non-Functional**:
  - Zero networking dependencies in `nesting-core` and `nesting-cli`.
  - X-sorted AABB sweep-and-prune broad-phase (`min_x_j <= max_x_i + 1.0`) so exact checking of even `10,000` tiny pieces completes in `< 10 ms` without dropping any pair whose true distance could be `< 1.0 mm`.

## Architecture & Data Flow

```mermaid
flowchart LR
  InJSON["Input JSON (L, W, pieces)"] --> Parser["model::ProblemInput::parse_and_validate"]
  OutJSON["Placements JSON"] --> SolParser["model::SolutionOutput"]
  Parser --> Checker["checker::validate_solution"]
  SolParser --> Checker
  Checker --> Step1["1. Complete-Set Multiplicity Audit"]
  Step1 --> Step2["2. SO(2) Complex Cross-Covariance Rigid Fit -> Q_hat"]
  Step2 --> Step3["3. Sheet Bounds [-1e-6, L+1e-6] x [-1e-6, W+1e-6]"]
  Step3 --> Step4["4. X-Sorted AABB Sweep + Exact Poly/Circle Clearance >= 1 - 1e-6"]
  Step4 --> Report["ValidationReport { valid, n, WA, violations + witness points }"]
```

- **Exact Pairwise Distance Invariants (`geometry.rs`)**:
  - `circle_circle_distance(c1, r1, c2, r2)`: `d = hypot(c1.x - c2.x, c1.y - c2.y)`, returns `max(0.0, d - (r1 + r2))` plus closest witness points on the two circumferences.
  - `polygon_circle_distance(poly_q_hat, center, r)`:
    1. If `point_in_or_on_polygon_winding(center, poly_q_hat)` is true, circle center lies inside solid polygon interior $\implies \text{dist} = 0.0$.
    2. Compute minimum `point_to_segment_closest(center, edge)` across all $m$ edges of `poly_q_hat`, yielding `(d_boundary, closest_pt_on_poly)`. If `d_boundary <= r` (covering boundary intersection AND polygon completely inside circle!), $\text{dist} = 0.0$; else $\text{dist} = d_{\text{boundary}} - r$ with witness points `(closest_pt_on_poly, center + r * unit_vec)`.
  - `polygon_polygon_distance(poly_a, poly_b)`:
    1. Evaluate `segment_to_segment_closest(e_a, e_b)` over all edge pairs (returning `0.0` on proper orientation crossing, T-junction, or collinear overlap).
    2. Check interior containment via `point_in_or_on_polygon_winding(poly_a[0], poly_b)` and `point_in_or_on_polygon_winding(poly_b[0], poly_a)`; if either holds, $\text{dist} = 0.0$.
    3. Otherwise return the exact minimum edge-edge distance and exact closest witness coordinates `[pt_a, pt_b]`.

## Files to Create / Modify

- Create: `.gitignore`
- Create: `Cargo.toml`
- Create: `crates/nesting-core/Cargo.toml`
- Create: `crates/nesting-core/src/lib.rs`
- Create: `crates/nesting-core/src/model.rs`
- Create: `crates/nesting-core/src/geometry.rs`
- Create: `crates/nesting-core/src/checker.rs`
- Create: `crates/nesting-cli/Cargo.toml`
- Create: `crates/nesting-cli/src/main.rs`
- Create: `tests/fixtures/golden_checker_cases.json`

## Tasks & Steps

- [ ] Initialize root `.gitignore` (`target/`, `node_modules/`, `web/dist/`, `data/ITHackathon/`) and Cargo workspace `Cargo.toml` with members `crates/nesting-core` and `crates/nesting-cli` (placeholder for `crates/nesting-server` added in Phase 3) and optimized `[profile.release]` (`opt-level = 3`, `lto = "thin"`, `codegen-units = 1`).
- [ ] Implement `crates/nesting-core/src/model.rs` with strict `serde` types: `ProblemInput`, `PieceSpec`, `PieceShape` (untagged/validated polygon `vertices` vs circle `radius`), `SolutionOutput`, `Placement` (strictly serializing only `set_id`, `piece_id`, and `vertices` or `center` formatted via fixed 12-decimal serializer), `ValidationReport`, and typed `Violation` variants (`InputInvalid`, `UnknownPiece`, `PartialOrExcessSet`, `ShapeMismatch`, `RigidTransformError`, `OutOfSheetBounds`, `ClearanceViolation`).
- [ ] Implement input validation in `ProblemInput::validate()`: verify `L >= 1`, `W >= 1`, `1 <= pieces.len() <= 30`, unique `piece.id`, `quantity >= 1`, `sum(quantity) <= 40`, finite coordinates, `3 <= m <= 256`, distinct consecutive vertices (including `P_{m-1} != P_0`), non-self-intersecting edges (allowing shared endpoints of adjacent edges, rejecting improper crossings or `180°` folded overlap edges), positive Shoelace CCW area, or integer `radius >= 1`.
- [ ] Implement `crates/nesting-core/src/geometry.rs`: `Aabb2D`, `fit_rigid_so2(p: &[[f64; 2]], q: &[[f64; 2]]) -> RigidFitResult`, Dan Sunday winding-number `point_in_or_on_polygon`, `point_to_segment_closest`, `segment_to_segment_closest` (handling parallel/collinear overlap cleanly), and exact `shape_pair_distance_with_witnesses`.
- [ ] Implement `crates/nesting-core/src/checker.rs`: `validate_solution(problem, solution) -> ValidationReport`, `validate_obstacles(problem, placements) -> Vec<Violation>` (reused in Phase 3/4 for locked-piece validation without requiring full set completion yet), and `validate_serialized_json(problem, json_str) -> Result<ValidationReport, String>`.
- [ ] Create `crates/nesting-cli/src/main.rs` using `clap` derive with subcommand `check --input <path> --output <path> [--json]` printing human-readable or JSON `ValidationReport` and exiting with status `0` iff `report.valid == true` (else status `1`).
- [ ] Create `tests/fixtures/golden_checker_cases.json` and comprehensive unit tests in `nesting-core` covering: empty `placements: []` (`valid = true, n = 0`), reflected polygon (`det = -1` rejected), `1.0001x` scaled polygon rejected, collinear-vertex count/order preservation, sheet boundary exact touch (`x = 0`, `x = L`) accepted, `-2e-6 mm` overshoot rejected, `0.999998 mm` gap rejected, `0.9999995 mm` gap accepted, concave U-pocket nesting accepted/rejected, full polygon containment `dist = 0` rejected, true circle-polygon analytical distance vs polygon-sagitta trap, and partial set rejected.

## Verification

Run in Windows 11 PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
cargo test --workspace
cargo tree -p nesting-core -p nesting-cli
cargo run -p nesting-cli -- check --help
```

- **Expected Pass Criteria**:
  - `cargo test --workspace` exits `0` with all geometry and official IEEE-754 checker unit tests passing (`0 failed`).
  - `cargo tree -p nesting-core -p nesting-cli` contains **zero** networking crates (`tokio`, `axum`, `hyper`, `reqwest`, `ureq` absent).
  - `nesting-cli check` exits `0` on valid golden cases (including `{"placements": []}`) and exits `1` with exact witness coordinates on reflected, out-of-bounds, partial-set, and `< 1.0 - 1e-6 mm` gap fixtures.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *Collinear & touching-ray edge cases in point-in-polygon*: Standard ray-casting often miscounts when a horizontal ray passes directly through a polygon vertex or collinear horizontal garment hem.
     - *Observable Break Signal*: Unit test with horizontal collinear edges and vertex-aligned test points returns false negative/positive containment.
     - *Pre-Decided Response*: Use winding-number (`is_left` upward/downward rule) + explicit `point_to_segment_dist <= 1e-12` boundary check from the start.
  2. *Serialization quantization drift*: Pre-JSON `f64` coordinates might pass `1e-6 mm` tolerance in memory, then fail if printed with default float formatting or scientific notation.
     - *Observable Break Signal*: `validate_serialized_json` differs from in-memory `validate_solution`.
     - *Pre-Decided Response*: Fixed 12-decimal `{:.12}` formatter (`<= 0.5e-12 mm` error) verified by round-trip JSON parsing inside tests.
- **Rollback**: Workspace is isolated in `crates/nesting-core` and `crates/nesting-cli`; revert broken geometry commits via `git checkout -- crates/` without external side effects.

=== FILE: phase-02-baseline-solver-and-offline-cli.md ===
---
phase: 2
title: "Vertical-Slice Baseline Complete-Set Solver & Offline CLI"
status: pending
priority: P1
effort: "3h"
dependencies: [1]
---

# Phase 2: Vertical-Slice Baseline Complete-Set Solver & Offline CLI

## Goal

Deliver an early, 100% valid, shippable end-to-end vertical slice (`nesting-cli solve` + `nesting-cli check`) that packs complete garment sets using a continuous Bottom-Left-Gravity Slide placement arena (`g_safe = 1.005 mm`, `δ_sheet = 0.002 mm`) and guarantees official checker compliance within budget.

## Requirements

- **Functional**:
  - Implement `PlacementArena` in `crates/nesting-core/src/arena.rs` holding sheet dimensions `(L, W)`, safety gap `g_safe = 1.005 mm`, sheet inset `δ_sheet = 0.002 mm`, static/placed obstacles, conservative inner-core occupancy bitmask, and X-interval spatial index.
  - Preserve **immutable original vertex count & cyclic index order**: every placed polygon stores `(piece_index, set_id, centroid_x, centroid_y, theta_rad)` and reconstructs exported vertices directly from unmodified `PieceSpec.vertices` (`Q_i = centroid + Rot(theta) * (P_i - P_bar)`), never mutating or simplifying input vertices.
  - Implement continuous candidate anchor placement + binary-search `-X` / `-Y` slide settling so polygons and circles nest smoothly into concave hollows and flush (`δ_sheet = 0.002 mm`) against sheet borders while strictly maintaining `dist >= g_safe = 1.005 mm`.
  - Implement deterministic baseline Complete-Set Solver (`crates/nesting-core/src/solver.rs`):
    - **Stage 0**: Compute `A_set` and theoretical upper bound `n_max = floor((L * W) / A_set)`. Return valid `{"placements": []}` immediately if `n_max == 0` or any required piece cannot fit on an empty sheet in any rotation. Stop immediately whenever `best_n == n_max`.
    - **Stage 1a (Incremental Set-by-Set Checkpoint)**: Pack set `1`, verify complete set, checkpoint `best_solution`; pack set `2` into remaining sheet space + interstitial voids, checkpoint on completion; repeat while sets fit. Never retain partial-set pieces on failure.
    - **Stage 1b (Global Multi-Set Interleaved Trial)**: For `n_target = best_n + 1`, sort all `n_target * K_set` required piece instances globally by decreasing area/length so large panels across all `n_target` sets interlock first (`0°` / `180°` alternating orientation exploration) and small pieces/circles fill concave gaps across all sets afterward.
  - Gate **every** candidate `best_solution` through `checker::validate_serialized_json` before accepting it; if a bug or edge case ever caused a candidate to fail the checker, fall back to the previous verified `best_solution` (or `{"placements": []}`).
  - Expose `nesting-cli solve --input <file.json> --output <placements.json> [--budget-ms 114000] [--seed 2026]` with zero network access and zero filename/hash inspection.
- **Non-Functional**:
  - Baseline Stage 1 pass completes in `< 2.0s` on typical 9–40 piece garment sets and strictly obeys `Deadline` (`Instant` + `AtomicBool` checked inside `PlacementArena` probe loops).

## Architecture & Data Flow

```mermaid
flowchart TD
  CLI["nesting-cli solve --input in.json --output placements.json"] --> Parse["ProblemInput::validate()"]
  Parse --> UB["Stage 0: Area Upper Bound n_max & Empty-Sheet Piece Feasibility"]
  UB -->|"n_max == 0"| Empty["Emit {'placements': []}"]
  UB -->|"n_max >= 1"| S1A["Stage 1a: Set-by-Set Incremental BLF + Slide Checkpoint"]
  S1A --> S1B["Stage 1b: Global Multi-Set Interleaved Packing (n_target = best_n + 1)"]
  S1B --> Gate["Final IEEE-754 JSON Round-Trip Gate (checker::validate_serialized_json)"]
  Gate -->|"valid == true"| Write["Write 12-Decimal placements.json"]
  Gate -->|"valid == false"| Fallback["Fallback to Last Verified Checkpoint or []"]
```

- **Placement Arena Mechanics (`arena.rs`)**:
  - **Precomputed `OrientedShape`**: For a `(piece_idx, theta)` pair, precompute rotated centered vertices, tight `Aabb2D`, SOA edge vectors `(x0, y0, dx, dy, inv_len2)` with 8-segment bounding boxes for fast early-exit `distance_at_least(other, g_safe)`, and a coarse `2.5 mm` **conservative inner-core bitmask** (a grid cell bit is `1` ONLY if its center lies inside the solid shape by `>= cell_half_diag`, guaranteeing zero false rejections of valid `1.005 mm` concave fits while rejecting solid overlaps in `O(1)` bitwise `u64 & u64` ops).
  - **Candidate Y-Probes + Left/Down Settling**: Probe candidate Y lines from `δ_sheet` to `W - h - δ_sheet` (uniform stride + exact Y-tangency offsets `placed.max_y + g_safe` and `placed.min_y - h - g_safe`), scan coarse X skyline via inner bitmask, refine X leftward by 14-step bisection to `< 0.005 mm` clearance above `g_safe`, settle Y downward/upward toward nearest contact, then run a final leftward X tuck so smaller pieces slide into concave overhangs.

## Files to Create / Modify

- Create: `crates/nesting-core/src/arena.rs`
- Create: `crates/nesting-core/src/solver.rs`
- Modify: `crates/nesting-core/src/lib.rs` (export `arena` and `solver`)
- Modify: `crates/nesting-core/src/model.rs` (add `SolveConfig`, `SolveProgress`, `SolveStopReason`, `SolveResult`)
- Modify: `crates/nesting-cli/src/main.rs` (add `solve` subcommand)
- Create: `scripts/fetch-dataset.ps1`

## Tasks & Steps

- [ ] Define `SolveConfig` (`budget_ms: u64` clamped to `<= 114_000`, `seed: u64`, `locked_placements: Vec<Placement>`), `SolveProgress`, and `SolveResult` in `crates/nesting-core/src/model.rs`.
- [ ] Implement `Deadline` (`start: Instant`, `limit: Duration`, `cancel: Arc<AtomicBool>`) and `OrientedShape` + `PlacementArena` in `crates/nesting-core/src/arena.rs`, including `PlacementArena::with_obstacles(...)` so static obstacles (used for locked pieces and the Extension Trace seam) share one unified collision path.
- [ ] Implement `candidate_angles(piece: &PieceSpec, detail_level: AngleDetail) -> Vec<f64>`: return `vec![0.0]` for circles (rotational symmetry), and deduplicated `{0°, 90°, 180°, 270°}` + minimum-width convex-hull edge alignment angles for polygons.
- [ ] Implement Stage 0, Stage 1a (incremental set-by-set checkpointing), and Stage 1b (global multi-set interleaved packing across `set_id = 1..=n_target` sorted by decreasing piece area) in `crates/nesting-core/src/solver.rs`, invoking `progress_cb(&SolveProgress)` whenever a new verified `best_n` is committed.
- [ ] Add mandatory `checker::validate_serialized_json` verification gate inside `solver::solve` before accepting any `best_solution`, ensuring `SolveResult.output_json` is pre-verified byte-for-byte.
- [ ] Wire `nesting-cli solve --input <in.json> --output <out.json> [--budget-ms <ms>] [--seed <u64>]` in `crates/nesting-cli/src/main.rs`, printing concise summary stats (`n`, `WA`, `utilization %`, `elapsed_ms`, `valid: true`) to `stderr` and writing pure `{"placements": [...]}` to `--output`.
- [ ] Create `scripts/fetch-dataset.ps1` to idempotently clone `https://github.com/miqua2308/ITHackathon.git` into `data/ITHackathon` if absent and verify `train/set_000000.json`..`set_000999.json` (`1000` files) exist.
- [ ] Add integration tests in `crates/nesting-core` solving synthetic polygon+circle inputs, unplaceable oversized-piece inputs (`n = 0`), collinear-vertex polygon inputs, and real trouser samples from `data/ITHackathon/train/set_000000.json`..`set_000004.json`.

## Verification

Run in Windows 11 PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/fetch-dataset.ps1
cargo test --workspace
cargo build --release -p nesting-cli
.\target\release\nesting-cli.exe solve --input data/ITHackathon/train/set_000000.json --output target/test_placements_0.json --budget-ms 5000
.\target\release\nesting-cli.exe check --input data/ITHackathon/train/set_000000.json --output target/test_placements_0.json
```

- **Expected Pass Criteria**:
  - `scripts/fetch-dataset.ps1` reports `1000` JSON files in `data/ITHackathon/train`.
  - `nesting-cli.exe solve` finishes in `<= 5.0s`, emits `target/test_placements_0.json` with `n >= 1` complete sets on `set_000000.json`, and `nesting-cli.exe check` exits `0` (`valid: true`, `0` violations).
  - Running `solve` on an impossible input (`radius = 2000` on `W = 1500`) finishes in `< 50 ms`, outputs `{"placements": []}`, and `check` exits `0` (`n = 0, WA = L * W`).

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *Coarse inner-core bitmask soundness*: If a bitmask ever marked boundary cells outside the solid interior as occupied, valid tight concave placements (`1.005 mm`) would be skipped, hurting `n`.
     - *Observable Break Signal*: Disabling the bitmask filter in a unit test yields strictly higher `n` or closer `1.005 mm` contact on concave U-pockets than enabling it.
     - *Pre-Decided Response*: Enforce `signed_distance_to_boundary >= cell_half_diagonal` before setting an inner bitmask bit (`1`), verified by an equivalence unit test against pure exact-distance placement.
  2. *Collinear vertex mutation risk*: Any internal vertex pruning could corrupt output vertex count $m$.
     - *Observable Break Signal*: `RigidTransformError` or vertex-count mismatch in `checker`.
     - *Pre-Decided Response*: `PlacementRecord` stores only `(piece_idx, set_id, centroid, theta)` and projects original `problem.pieces[piece_idx].vertices` at serialization time.
- **Rollback**: Keep Stage 1a set-by-set packer as the guaranteed fallback baseline; if Stage 1b interleaved trial fails to pack `n_target`, Stage 1a's verified checkpoint is preserved untouched.

=== FILE: phase-03-anytime-engine-and-sse-server.md ===
---
phase: 3
title: "Anytime Multi-Core Interlocking Engine & Local SSE Server"
status: pending
priority: P1
effort: "4h"
dependencies: [1, 2]
---

# Phase 3: Anytime Multi-Core Interlocking Engine & Local SSE Server

## Goal

Upgrade `nesting-core` into a high-utilization `rayon` multi-core anytime solver (with `180°` complementary interlocking, continuous strip-length compaction, LNS ruin-and-recreate, high-`n` periodic super-block tiling, and locked-piece completion) and expose it via `nesting-server` (`axum` loopback REST + SSE live streaming).

## Requirements

- **Functional**:
  - **Stage 2 Multi-Core Anytime Metaheuristic (`crates/nesting-core/src/solver.rs`)**:
    - Parallelize candidate searches across `rayon` worker threads seeded deterministically from `ChaCha8Rng::seed_from_u64(seed ^ worker_id)`.
    - **Unconstrained Strip-Width Guiding Signal**: When searching for `n_target = best_n + 1`, pack all `n_target * K_set` pieces on strip `[δ_sheet, ∞) × [δ_sheet, W - δ_sheet]` minimizing `X_max`. Any layout achieving `X_max <= L - δ_sheet` immediately commits `n_target` complete sets and increments `n_target = best_n + 1` across all workers via `AtomicUsize`.
    - **Coordinate-Descent Strip Compaction & LNS Ruin-and-Recreate**: When a promising candidate is near `L` (e.g. `L < X_max <= 1.18 * L`), run leftward/vertical coordinate-descent compaction + ruin-and-recreate (removing 15–25% bottleneck rightmost pieces and re-inserting with fine angles `±2°, ±5°, ±10°, ±15°` and priority perturbations) to squeeze `X_max <= L - δ_sheet`.
    - **`180°` Complementary Garment Pairing Bias**: Automatically evaluate alternating `0°` / `180°` orientations across identical/large elongated pieces so trouser panels interlock tightly across set boundaries.
    - **High-`n` Periodic Super-Block Fast Path**: When `n_max > 20` (small-area sets where `n` could reach hundreds or thousands), pack a compact `k`-set super-block (`k ∈ {1, 2}`), tile verified copies across `(L, W)` with `g_safe` spacing in `O(1)` per copy, and greedily pack additional complete sets into the remaining `[X_tiled, L] × [0, W]` tail strip.
  - **Stage 3 Human-in-the-Loop Locked-Piece Completion (`locked_placements`)**:
    - Validate `locked_placements` first via `checker::validate_obstacles`. If locked obstacles themselves collide or exceed sheet bounds, return structured `ValidationReport` errors immediately.
    - Seed valid `locked_placements` into `PlacementArena::with_obstacles`, compute remaining missing piece quantities for partially locked `set_id`s, complete those partial `set_id`s first, compact unlocked pieces leftward, and pack additional complete sets into remaining free space.
  - **Extension Trace Verification Test**: Include `solver_respects_static_obstacles_and_angle_set` proving `PlacementArena::with_obstacles` + per-piece angle filtering cleanly handles forbidden zones and grainline restrictions without plugin bloat.
  - **Local HTTP + SSE Server (`crates/nesting-server`)**:
    - Bind strictly to `127.0.0.1:3000` by default (`--host`, `--port`, `--dataset-dir data/ITHackathon/train`, `--static-dir web/dist`).
    - Implement endpoints:
      - `GET /api/health`
      - `POST /api/validate` (runs `checker::validate_solution` or `validate_obstacles`)
      - `POST /api/solve` (cancels any stale active solve job, spawns bounded solver task, returns `{ job_id }`)
      - `GET /api/solve/{job_id}/events` (SSE stream emitting `progress` up to 10 Hz whenever `best_n` or `strip_extent_mm` improves, plus terminal `done` / `error`; includes RAII SSE drop-guard canceling the job if client disconnects)
      - `POST /api/solve/{job_id}/stop` (sets `cancel_flag = true`, halting workers in `< 20 ms` and emitting verified `done`)
      - `GET /api/dataset` & `GET /api/dataset/{filename}` (path-traversal sanitized `^[a-zA-Z0-9_-]+\.json$` + canonical directory prefix check).
- **Non-Functional**:
  - Hard request payload cap `10 MB`; clamp `budget_ms` to `100..=115_000` (`< 120s` official timeout).
  - Zero orphaned solver threads when an HTTP client disconnects or clicks Stop.

## Architecture & Data Flow

```mermaid
sequenceDiagram
  participant UI as Web Studio / Client
  participant API as nesting-server (127.0.0.1:3000)
  participant Pool as nesting-core (Rayon Workers)
  participant Gate as IEEE-754 Checker Gate

  UI->>API: POST /api/solve { problem, budget_ms, locked_placements }
  API->>API: Cancel previous active job & validate input/obstacles
  API-->>UI: 200 OK { job_id }
  UI->>API: GET /api/solve/{job_id}/events (SSE)
  API->>Pool: spawn_blocking solve(problem, config, progress_tx)
  loop Until best_n == n_max or deadline or stop
    Pool->>Gate: validate_serialized_json(candidate)
    Gate-->>Pool: valid == true (n sets)
    Pool-->>API: SolveProgress { best_n, wa, utilization_pct, placements }
    API-->>UI: SSE event: progress
  end
  opt User clicks Stop or closes tab
    UI->>API: POST /api/solve/{job_id}/stop (or SSE stream drop)
    API->>Pool: cancel_flag.store(true, Relaxed)
  end
  Pool-->>API: Final verified SolveResult
  API-->>UI: SSE event: done
```

## Files to Create / Modify

- Modify: `Cargo.toml` (add `crates/nesting-server` to workspace members)
- Modify: `crates/nesting-core/Cargo.toml` (ensure `rayon`, `rand`, `rand_chacha` configured)
- Modify: `crates/nesting-core/src/arena.rs` (add coordinate-descent compaction nudges & super-block cloning helper)
- Modify: `crates/nesting-core/src/solver.rs` (add Stage 2 `rayon` multi-start + strip compaction + LNS + high-`n` super-block tiler + Stage 3 `locked_placements` completion + Extension Trace obstacle/angle test)
- Create: `crates/nesting-server/Cargo.toml`
- Create: `crates/nesting-server/src/main.rs`
- Create: `crates/nesting-server/src/state.rs`
- Create: `crates/nesting-server/src/routes.rs`

## Tasks & Steps

- [ ] Add Stage 2 parallel anytime search in `crates/nesting-core/src/solver.rs`: coordinate shared `AtomicUsize` `best_n` and `Mutex<VerifiedBest>` across `rayon` threads, implement unconstrained strip packing `[δ_sheet, ∞) × [δ_sheet, W - δ_sheet]`, coordinate-descent leftward/vertical compaction, LNS ruin-and-recreate with fine angle perturbations (`±2°, ±5°, ±10°, ±15°`), and instant early exit when `best_n == n_max`.
- [ ] Implement the high-`n` periodic super-block fast path in `solver.rs` (`n_max > 20`): optimize 1-set or 2-set block bounding box `(ΔX, ΔY)`, replicate valid 2D/1D grid copies with `g_safe` separation, and run tail-strip completion on remaining `[X_tiled, L] × [0, W]`.
- [ ] Implement Stage 3 `locked_placements` completion in `solver.rs`: pre-validate locked pieces via `checker::validate_obstacles`, seed `PlacementArena::with_obstacles`, satisfy remaining pieces of any partially locked `set_id`s first, and pack additional complete sets around locked regions.
- [ ] Write unit test `solver_respects_static_obstacles_and_angle_set` in `crates/nesting-core/src/solver.rs` proving the Final Round Extension Trace seam (forbidden obstacle zone + restricted per-piece angle list).
- [ ] Create `crates/nesting-server` with `axum`, `tokio`, `tower-http` (`cors`, `fs`, `limit`), and `uuid`: implement `AppState` (`state.rs`) with single-flight `ActiveJobHandle`, RAII SSE stream cancellation guard, and cached dataset metadata scanner.
- [ ] Implement REST & SSE handlers in `crates/nesting-server/src/routes.rs` (`/api/health`, `/api/validate`, `/api/solve`, `/api/solve/{id}/events`, `/api/solve/{id}/stop`, `/api/dataset`, `/api/dataset/{filename}`) plus static fallback serving `web/dist` when present.
- [ ] Add server integration tests verifying: `/api/validate` matches `nesting-core`, `/api/solve` streams SSE `progress` and `done` with `valid: true`, `/api/solve/{id}/stop` terminates within `< 100 ms`, and `/api/dataset/..%2FCargo.toml` returns `400 Bad Request`.

## Verification

Run in Windows 11 PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
cargo test --workspace
cargo tree -p nesting-core -p nesting-cli
.\target\release\nesting-cli.exe solve --input data/ITHackathon/train/set_000001.json --output target/test_placements_1.json --budget-ms 10000
.\target\release\nesting-cli.exe check --input data/ITHackathon/train/set_000001.json --output target/test_placements_1.json
```

- **Expected Pass Criteria**:
  - `cargo test --workspace` passes 100% of `nesting-core`, `nesting-cli`, and `nesting-server` tests (including SSE lifecycle, stop cancellation, path-traversal rejection, high-`n` circle tiling, locked-piece completion, and `solver_respects_static_obstacles_and_angle_set`).
  - `cargo tree -p nesting-core -p nesting-cli` still confirms **zero** network dependencies in core and CLI crates.
  - Stage 2 anytime solver achieves equal or strictly higher `n` (and tighter strip extent) than Stage 1 baseline on `set_000000.json`..`set_000004.json` with `check` returning `valid: true`.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *Rayon thread responsive cancellation*: Long inner loops on 40-piece × 256-vertex inputs must never block past the `114s` hard cutoff or ignore `/stop`.
     - *Observable Break Signal*: Cancellation latency test exceeds `100 ms` after `cancel_flag.store(true)`.
     - *Pre-Decided Response*: Check `deadline.is_expired()` every `64` candidate probes inside `PlacementArena` and between every piece insertion and compaction nudge.
  2. *Partially locked uncompletable sets*: A user might lock 39 pieces of Set 1 blocking all remaining space for piece 40.
     - *Observable Break Signal*: Solver cannot fit remaining required pieces of a partially locked `set_id`.
     - *Pre-Decided Response*: Return structured `SolveResult` reporting `uncompletable_locked_sets` while keeping the last valid complete-set snapshot separate so invalid partial sets are never silently emitted as valid.
- **Rollback**: `SolveConfig` supports disabling Stage 2 metaheuristics (`stage1_only` fallback) if a regression appears, while `nesting-server` isolates HTTP state from `nesting-core`.

=== FILE: phase-04-cad-nesting-studio-and-editor.md ===
---
phase: 4
title: "Interactive CAD Nesting Studio, Vector Canvas & HITL Editor"
status: pending
priority: P1
effort: "5h"
dependencies: [3]
---

# Phase 4: Interactive CAD Nesting Studio, Vector Canvas & HITL Editor

## Goal

Build the React + TypeScript + Vite + Tailwind **CAD Nesting Studio** (`web/`) featuring live SSE auto-solving, a `+Y`-up ↔ SVG interactive vector canvas with 60-FPS exact IEEE-754 violation witness callouts, drift-free drag/rotate (`0°..360°`), piece/set locking, Undo/Redo, `"Solve / Compact Remaining"`, and safe `placements.json` export.

## Requirements

- **Functional**:
  - **Auto-Solver Control Bar & Live Telemetry**:
    - Upload custom input JSON, import existing `placements.json`, or load any of the 1,000 official `ITHackathon` training datasets from `/api/dataset`.
    - Runtime budget presets (`Fast 5s`, `Balanced 30s`, `Max 115s` + custom `1s..115s` input), Start / Stop live SSE streaming (`GET /api/solve/{id}/events`), displaying real-time `n` (complete sets), `WA` ($\text{mm}^2$), `Utilization %`, strip extent ($\text{mm}$), and elapsed time.
    - Export `placements.json` strictly adhering to `{"placements": [...]}` with 12-decimal coordinates, guarded by a pre-export validity check modal if manual edits introduced a geometric violation.
  - **Built-in Exact IEEE-754 Vector Checker (`ε = 1e-6 mm`)**:
    - Implement `web/src/geometry/checker.ts` mirroring `nesting-core`'s exact IEEE-754 `f64` math (proper $SO(2)$ rigid fit, `[-ε, L+ε] × [-ε, W+ε]` sheet bounds, complete-set audit, true circle distance, and `< 1.0 - 1e-6 mm` clearance checks) for instant 60-FPS feedback during interactive drags, cross-verified via `POST /api/validate` on drop/solve/export.
    - Render violations directly on the SVG canvas: crimson witness dimension lines connecting the exact closest offending points `[pA, pB]` labeled with millimeter distance (e.g. `0.724 mm < 1.000 mm`), red/amber outlines on out-of-bounds or rigid-mismatch pieces, and missing-piece badges in the Set Inspector.
  - **Interactive Semi-Automatic CAD Editor (`+Y`-up ↔ SVG)**:
    - Store all geometry exclusively in canonical `+Y`-up math coordinates `(0, 0)` bottom-left, `+X` right, `+Y` up, CCW `θ ∈ [0, 2π)`. Project to SVG strictly at render time via stateless `mathToSvg(x, y, W) = [x, W - y]` and `svgToMath(sx, sy, W) = [sx, W - sy]` — never inverting polygon CCW winding, never mirroring asymmetric pieces, and keeping SVG `<text>` labels upright.
    - Maintain drift-free canonical pose `(centroidX, centroidY, thetaRad)` per placed polygon, always recomputing vertices from unmodified input `PieceSpec.vertices` (`Q_i = centroid + Rot(theta) * (P_i - P_bar)`) so 10,000 interactive rotations accumulate `< 1e-12 mm` rigid residual (`<< 1e-6 mm`).
    - Smooth wheel-zoom toward cursor, pan (middle-drag / Space+drag / Fit-Sheet button), drag-and-drop piece translation (with optional `1.005 mm` sheet-edge snap assist), continuous `0°..360°` interactive rotation ring + precision numeric angle input (`0.01°` step + quick `0°/90°/180°/270°` buttons).
    - Lock / Unlock individual pieces or entire `set_id` sets (locked pieces show padlock icon and resist drag/solver movement), 50-step Undo/Redo, `"Revert to Last Valid AI Layout"`, and `"Solve / Compact Remaining"` sending `locked_placements` to `POST /api/solve`.
- **Non-Functional**:
  - 100% offline/air-gapped frontend assets (local system font stack + bundled `lucide-react`; zero Google Fonts or external CDN requests).
  - Smooth 60-FPS pointer interaction on layouts with `40–250` placed polygons (`4–256` vertices each) via memoized `<polygon>` / `<circle>` SVG elements and X-sorted AABB sweep in `checker.ts`.

## Architecture & Data Flow

```mermaid
flowchart LR
  Input["Input JSON / /api/dataset"] --> Store["useStudioStore (Canonical +Y-up Math State)"]
  SSE["SSE /api/solve/{id}/events"] --> Store
  Store --> CheckerTS["geometry/checker.ts (60-FPS IEEE-754 Mirror)"]
  Store --> Proj["geometry/transform.ts: mathToSvg(x, W - y)"]
  CheckerTS --> Canvas["NestingCanvas.tsx (Pieces + Witness Vectors + Bounds)"]
  Proj --> Canvas
  Canvas -->|"svgToMath + Canonical Pose Update"| Store
  Store -->|"locked_placements"| SolveRem["POST /api/solve (Solve / Compact Remaining)"]
  Store -->|"On Drop / Pre-Export"| ValidateAPI["POST /api/validate (Authoritative Rust Gate)"]
```

## Files to Create / Modify

- Create: `web/package.json`
- Create: `web/tsconfig.json`
- Create: `web/vite.config.ts`
- Create: `web/index.html`
- Create: `web/src/index.css`
- Create: `web/src/main.tsx`
- Create: `web/src/App.tsx`
- Create: `web/src/types/nesting.ts`
- Create: `web/src/geometry/transform.ts`
- Create: `web/src/geometry/checker.ts`
- Create: `web/src/api/client.ts`
- Create: `web/src/state/useStudioStore.ts`
- Create: `web/src/components/NestingCanvas.tsx`
- Create: `web/src/components/SolverToolbar.tsx`
- Create: `web/src/components/PieceSetSidebar.tsx`
- Create: `web/src/geometry/__tests__/transform.test.ts`
- Create: `web/src/geometry/__tests__/checker.parity.test.ts`

## Tasks & Steps

- [ ] Scaffold `web/` with Vite + React 19 + TypeScript + Tailwind CSS v4 (`@tailwindcss/vite`), `lucide-react`, and `vitest`; configure `vite.config.ts` dev proxy `/api -> http://127.0.0.1:3000` and strict offline asset bundling (zero external URLs in `index.html` or `index.css`).
- [ ] Implement `web/src/geometry/transform.ts`: `mathToSvg`, `svgToMath`, `signedPolygonArea`, `fitRigidSO2` (recovering `(centroid, theta)` on JSON import), `reconstructVerticesFromCanonical(inputVertices, centroid, theta)`, and 12-decimal `formatPlacementJson` emitting strictly `{"placements": [...]}`.
- [ ] Implement `web/src/geometry/checker.ts`: exact IEEE-754 complete-set validator, $SO(2)$ rigid residual check, sheet containment `[-1e-6, L+1e-6] × [-1e-6, W+1e-6]`, X-sorted AABB sweep, and exact polygon/circle clearance returning `Violation` items with `[witnessA, witnessB, distanceMm]`.
- [ ] Write `vitest` unit suites `transform.test.ts` (proving asymmetric `L`-polygon CCW winding is preserved without reflection and 1,000 incremental rotations stay within `< 1e-12 mm` rigid error) and `checker.parity.test.ts` (running against `../tests/fixtures/golden_checker_cases.json` so TS and Rust checkers agree 100%).
- [ ] Implement `web/src/api/client.ts` and `web/src/state/useStudioStore.ts` managing problem state, canonical piece poses, `provenance: "ai" | "human"`, per-piece/per-set `locked: boolean`, 50-step Undo/Redo history, `lastValidAiSnapshot`, and SSE lifecycle with clean `EventSource` teardown.
- [ ] Build `NestingCanvas.tsx` (precision dark/blueprint CAD theme, millimeter ruler ticks along `0..L` bottom-up `0..W`, distinct `set_id` color coding, padlock overlays, selection bounding ring + continuous `0°..360°` rotation handle, crimson `< 1.000 mm` clearance witness vectors, and zoom/pan controls).
- [ ] Build `SolverToolbar.tsx` and `PieceSetSidebar.tsx` wiring file upload/export, dataset quick-picker, `Fast 5s` / `Balanced 30s` / `Max 115s` presets, Start/Stop buttons, `"Solve / Compact Remaining"`, fine angle slider/input, Set/Piece Lock toggles, and clickable Violation Inspector items that pan/zoom directly to the offending contour gap.

## Verification

Run in Windows 11 PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
pnpm --dir web install
pnpm --dir web test --run
pnpm --dir web typecheck
pnpm --dir web build
```

- **Expected Pass Criteria**:
  - `pnpm --dir web test --run` passes 100% of `transform.test.ts` and `checker.parity.test.ts` golden IEEE-754 parity cases (`0 failed`).
  - `pnpm --dir web typecheck` (`tsc --noEmit`) exits `0` with zero type errors.
  - `pnpm --dir web build` produces `web/dist/` cleanly with zero external CDN imports (`Select-String -Path web/dist/index.html -Pattern "https?://"` returns empty).

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *Zero cumulative floating-point drift during continuous rotation*: Repeatedly multiplying vertices by incremental `Rot(dθ)` matrices in JS would drift past `1e-6 mm` after hundreds of mouse events.
     - *Observable Break Signal*: `transform.test.ts` 1,000-step rotation test exceeds `1e-9 mm` rigid residual.
     - *Pre-Decided Response*: Recompute `Q_i = centroid + Rot(theta)(P_i - P_bar)` from immutable `PieceSpec.vertices` on every update.
  2. *SVG Y-flip reflection hazard*: Applying CSS/SVG `scale(1, -1)` without care inverts pointer angle signs and flips `<text>` upside-down.
     - *Observable Break Signal*: Asymmetric `L`-piece appears mirrored or CCW rotation moves clockwise on screen.
     - *Pre-Decided Response*: Keep SVG canvas standard unflipped screen coordinates and project all world points via pure `mathToSvg(x, W - y)` / `svgToMath(sx, W - sy)`.
- **Rollback**: If client-side `checker.ts` ever diverges on an edge case from `POST /api/validate`, `POST /api/validate` remains the authoritative server gate before export and updates the UI violation overlay directly.

=== FILE: phase-05-benchmark-analytics-and-compliance.md ===
---
phase: 5
title: "1000-File Benchmark Analytics & Responsible AI Compliance Drawer"
status: pending
priority: P1
effort: "3h"
dependencies: [3, 4]
---

# Phase 5: 1000-File Benchmark Analytics & Responsible AI Compliance Drawer

## Goal

Add the offline & Web Batch Benchmark Runner + Dataset Analytics over the 1,000 official `miqua2308/ITHackathon` training files and implement the Responsible AI & Compliance Drawer satisfying Điều 10, 11, 15, and 22 of `03 - Thể lệ`.

## Requirements

- **Functional**:
  - **CLI Batch Benchmark (`nesting-cli benchmark`)**:
    - Accept `--dir data/ITHackathon/train`, `--start 0`, `--limit 1000`, `--stride 1`, `--budget-ms 1000`, `--seed 2026`, `--report-json <path>`, `--report-csv <path>`.
    - Run `solver::solve` + `checker::validate_serialized_json` on every selected file with zero network access, recording per-file `(filename, L, W, piece_types, pieces_per_set, max_vertices, has_circles, set_area_mm2, theoretical_max_n, achieved_n, wa_mm2, utilization_pct, elapsed_ms, valid)` and aggregate summary metrics (`total_files`, `valid_count`, `valid_rate_pct`, `mean_utilization_pct`, `median_utilization_pct`, `p90_utilization_pct`, `total_sets_placed`, `mean_elapsed_ms`, `max_elapsed_ms`).
    - Exit non-zero immediately if any file yields `valid == false` or exceeds `120_000 ms`.
  - **Server & Web Benchmark Runner + Dataset Analytics (`BenchmarkPanel.tsx`)**:
    - Expose `POST /api/benchmark`, `GET /api/benchmark/{id}/events` (SSE live per-file progress + running aggregate metrics), and `POST /api/benchmark/{id}/stop` in `nesting-server` (sharing the single-flight active-job guard so solve and benchmark never fight over CPU cores).
    - Render **Dataset Analytics** over all 1,000 official files (`GET /api/dataset`): summary cards (piece-type distribution `6..16`, pieces-per-set distribution `9..40`, vertex complexity `4..96`, theoretical max sets distribution) + interactive **Batch Benchmark Runner** (preset slices e.g. `Quick 20-File Stratified Sample @ 1s`, `100-File Stride-10 @ 2s`, `Custom Range / Full 1000`, live utilization histogram SVG chart, sortable results table, one-click `"Inspect in CAD Studio"` loading both input and solved layout directly into the editor, and JSON/CSV report download).
  - **Responsible AI & Compliance Drawer (`ComplianceDrawer.tsx` & `scripts/generate-licenses.ps1`)**:
    - **Điều 10.3 (AI Transparency & Human-in-the-Loop Oversight)**: Live session audit summary showing count of `AI Auto-Solved` placements vs `Human Edited / Locked` overrides, explicit statement that `placements.json` exports stay pure spec-compliant while optional `session-provenance.json` exports human/AI audit metadata, plus direct quick-actions (`Unlock All`, `Revert to Last Valid AI Layout`).
    - **Điều 11 (Zero-PII & Data Minimization)**: Runtime verification checklist confirming `127.0.0.1` loopback binding, zero external telemetry/CDN requests, zero PII collection, local-only memory/file processing, and anti-cheat zero-fingerprinting attestation.
    - **Điều 22 (Third-Party OSS License Inventory)**: Script `scripts/generate-licenses.ps1` extracting exact package names, versions, and permissive licenses (`MIT`, `Apache-2.0`, `BSD`) from `Cargo.lock` / `Cargo.toml` and `web/package.json` into `THIRD_PARTY_LICENSES.md` and `web/src/data/ossLicenses.json`, rendered inside a searchable table in `ComplianceDrawer.tsx`.
- **Non-Functional**:
  - Dataset metadata scan of all 1,000 JSON files in `nesting-server` completes in `< 250 ms` and caches in memory.

## Architecture & Data Flow

```mermaid
flowchart TD
  Train["data/ITHackathon/train (1000 JSON files)"] --> Scanner["nesting-server Dataset Index & CLI Benchmark"]
  Scanner --> BenchAPI["POST /api/benchmark + SSE /events"]
  BenchAPI --> BenchUI["BenchmarkPanel.tsx (Histogram + Sortable Table + CSV/JSON Export)"]
  BenchUI -->|"Inspect in CAD Studio"| Studio["useStudioStore -> NestingCanvas.tsx"]
  Locks["Cargo.toml + web/package.json"] --> LicScript["scripts/generate-licenses.ps1"]
  LicScript --> LicJSON["web/src/data/ossLicenses.json + THIRD_PARTY_LICENSES.md"]
  LicJSON --> Drawer["ComplianceDrawer.tsx (Điều 10.3, 11, 22)"]
```

## Files to Create / Modify

- Modify: `crates/nesting-core/src/model.rs` (add `DatasetFileMeta`, `BenchmarkCaseResult`, `BenchmarkSummary`)
- Modify: `crates/nesting-cli/src/main.rs` (add `benchmark` subcommand with JSON + CSV output)
- Modify: `crates/nesting-server/src/state.rs` (add dataset metadata cache & benchmark job state)
- Modify: `crates/nesting-server/src/routes.rs` (add `POST /api/benchmark`, `GET /api/benchmark/{id}/events`, `POST /api/benchmark/{id}/stop` + `Content-Security-Policy` response header enforcing `connect-src 'self' http://127.0.0.1:3000`)
- Create: `scripts/generate-licenses.ps1`
- Create: `web/src/data/ossLicenses.json`
- Create: `THIRD_PARTY_LICENSES.md`
- Create: `web/src/components/BenchmarkPanel.tsx`
- Create: `web/src/components/ComplianceDrawer.tsx`
- Modify: `web/src/App.tsx` (wire Studio / Benchmark & Dataset Analytics view switcher and Responsible AI & Compliance Drawer trigger)

## Tasks & Steps

- [ ] Add `DatasetFileMeta`, `BenchmarkCaseResult`, and `BenchmarkSummary` structs to `crates/nesting-core/src/model.rs` so CLI, server, and frontend share one schema.
- [ ] Implement `nesting-cli benchmark` in `crates/nesting-cli/src/main.rs` supporting `--dir`, `--start`, `--limit`, `--stride`, `--budget-ms`, `--seed`, `--report-json`, and `--report-csv`, enforcing `valid == true` on 100% of evaluated files.
- [ ] Extend `crates/nesting-server` with cached 1,000-file metadata scanning (`GET /api/dataset`), SSE batch benchmark endpoints (`/api/benchmark*`), and strict local-only `Content-Security-Policy` header (`default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src 'self' http://127.0.0.1:3000 http://localhost:3000`).
- [ ] Write `scripts/generate-licenses.ps1` reading `cargo metadata --format-version 1` and `web/package.json` / `node_modules/*/package.json` to emit `THIRD_PARTY_LICENSES.md` and `web/src/data/ossLicenses.json`, failing if any `GPL` / `AGPL` dependency is detected.
- [ ] Build `web/src/components/BenchmarkPanel.tsx` with 1,000-file dataset complexity cards, configurable batch benchmark controls + Stop button, pure-SVG utilization distribution histogram, per-file drill-down `"Open in CAD Studio"`, and CSV/JSON export.
- [ ] Build `web/src/components/ComplianceDrawer.tsx` presenting live Điều 10.3 AI/Human provenance & override controls, Điều 11 Zero-PII / air-gap verification status, and Điều 22 searchable OSS license table, and wire into `App.tsx`.

## Verification

Run in Windows 11 PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/generate-licenses.ps1
cargo test --workspace
cargo build --release -p nesting-cli
.\target\release\nesting-cli.exe benchmark --dir data/ITHackathon/train --start 0 --limit 20 --stride 50 --budget-ms 1000 --report-json target/bench_sample.json --report-csv target/bench_sample.csv
pnpm --dir web test --run
pnpm --dir web build
```

- **Expected Pass Criteria**:
  - `scripts/generate-licenses.ps1` exits `0`, generates non-empty `THIRD_PARTY_LICENSES.md` and `web/src/data/ossLicenses.json`, and confirms zero copyleft GPL/AGPL packages.
  - `nesting-cli.exe benchmark` evaluates the 20-file stratified sample (`set_000000`..`set_000950`) with `valid_rate_pct == 100.0` (`20/20` passing exact IEEE-754 checker) and writes valid JSON + CSV reports.
  - `pnpm --dir web build` succeeds cleanly with `BenchmarkPanel` and `ComplianceDrawer` integrated.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *CPU contention between interactive solve and batch benchmark*: Running a 1,000-file benchmark concurrently with an interactive CAD solve on one laptop would starve both and distort timing tie-breakers.
     - *Observable Break Signal*: Concurrent `/api/solve` and `/api/benchmark` requests double per-file latency.
     - *Pre-Decided Response*: Share one `Mutex<Option<ActiveJobHandle>>` in `AppState` so starting a new solve or benchmark cleanly cancels any previous background job first.
  2. *Missing `data/ITHackathon/train` on a fresh judge machine*: Server or UI must not crash if the optional 1,000-file training repo was not cloned yet.
     - *Observable Break Signal*: `GET /api/dataset` throws `500` when `data/ITHackathon/train` is absent.
     - *Pre-Decided Response*: Return `{ available: false, files: [], setup_hint: "Run scripts/fetch-dataset.ps1" }` with `200 OK` while manual JSON upload in CAD Studio remains 100% functional.
- **Rollback**: Benchmark and Compliance Drawer are additive UI panels and CLI subcommands; core `solve`/`check` and CAD editor paths remain unaffected if rolled back.

=== FILE: phase-06-hardening-packaging-and-submission.md ===
---
phase: 6
title: "Adversarial Hardening, Single-Binary Packaging & Submission Docs"
status: pending
priority: P1
effort: "2h"
dependencies: [1, 2, 3, 4, 5]
---

# Phase 6: Adversarial Hardening, Single-Binary Packaging & Submission Docs

## Goal

Execute adversarial geometric & timeout stress tests, verify single-command production serving (`nesting-server` hosting `web/dist` on `127.0.0.1:3000` with clean PID lifecycle), generate official Preliminary Round benchmark metrics for Section B3/B5 of `01 - Hồ sơ đăng ký`, and finalize `README.md`.

## Requirements

- **Functional**:
  - **Adversarial Geometry & Worst-Case Stress Suite (`crates/nesting-core/tests/adversarial.rs`)**:
    - Test maximum spec boundaries: `30` distinct piece types, `sum(quantity) == 40`, `256`-vertex highly concave comb/spiral polygons, collinear consecutive vertices, pure-circle inputs (`radius = 1` high-`n` super-block tiling and `radius = 750` exact boundary touch on `W = 1500`), non-standard `L × W` dimensions (e.g. `100 × 100`, `12000 × 800`), and hard deadline cutoff verification (`budget_ms = 500` on worst-case 40 × 256-vertex input returns within `< 750 ms` with `valid == true`).
    - Verify **Zero Fingerprinting & Determinism**: permuting input filename or renaming piece IDs while keeping identical geometry and `--seed 2026` produces identical `n` and `WA` purely from coordinates.
  - **End-to-End Smoke & Process-Safe Verification Script (`scripts/smoke-e2e.ps1`)**:
    - Build `web/dist` (`pnpm --dir web build`) and release Rust binaries (`cargo build --release`).
    - Check port `3000` before starting (`Get-NetTCPConnection -LocalPort 3000`), start `nesting-server.exe` in a `try / finally` block tracking `$proc.Id`, verify `GET /` serves the production CAD Studio HTML, `GET /api/health` returns `200`, `POST /api/solve` + SSE `/events` completes a verified solve, `POST /api/validate` confirms `valid: true`, and `finally` terminates `$proc.Id` cleanly leaving zero orphaned processes.
  - **Official Benchmark Report & Competition Deliverables (`Điều 12`, `Điều 22`, `01 - Hồ sơ đăng ký`)**:
    - Run stratified benchmark (`100` files across `set_000000.json`..`set_000990.json` + fast sweep option) via `nesting-cli.exe benchmark`, saving reproducible metrics to `docs/benchmark-preliminary.json` ready for Section B3/B5 of `01 - Hồ sơ đăng ký`.
    - Write comprehensive `README.md` covering: system architecture, exact IEEE-754 mathematical guarantees, 1-command quickstart (Offline CLI + Web CAD Nesting Studio), API/CLI reference, Final Round (`Vòng Chung kết`) extension architecture, Responsible AI compliance (Điều 10, 11, 22), and preliminary benchmark results summary linking `THIRD_PARTY_LICENSES.md`.
- **Non-Functional**:
  - Clean `git status` verification ensuring no temporary `.json` scratch outputs, `target/`, `node_modules/`, or secrets are untracked/committed.

## Architecture & Data Flow

```mermaid
flowchart LR
  BuildWeb["pnpm --dir web build -> web/dist"] --> ServerBin["target/release/nesting-server.exe"]
  BuildRust["cargo build --release"] --> ServerBin
  BuildRust --> CliBin["target/release/nesting-cli.exe"]
  CliBin --> Stress["Adversarial 30-Type / 40-Piece / 256-Vertex / Circle Stress Suite"]
  CliBin --> Bench["docs/benchmark-preliminary.json (Hồ sơ 01 B3/B5 Metrics)"]
  ServerBin --> Smoke["scripts/smoke-e2e.ps1 (Port 3000 Check + REST/SSE + Guaranteed PID Cleanup)"]
```

## Files to Create / Modify

- Create: `crates/nesting-core/tests/adversarial.rs`
- Create: `scripts/smoke-e2e.ps1`
- Create: `docs/benchmark-preliminary.json`
- Create: `README.md`

## Tasks & Steps

- [ ] Implement `crates/nesting-core/tests/adversarial.rs` exercising max-limit `30` piece types / `40` pieces / `256`-vertex concave contours, collinear edges, analytical circle tangency (`radius = 750` in `W = 1500`), high-`n` small-circle tiling (`n > 500`), deterministic seed reproducibility, and strict deadline termination margin.
- [ ] Create `scripts/smoke-e2e.ps1` implementing port-3000 preflight inspection, release build verification, live HTTP + SSE solve/validate round-trip against `127.0.0.1:3000`, offline asset check (zero external URLs), zero-network dependency check on `nesting-core`/`nesting-cli`, and `try / finally` PID termination.
- [ ] Execute `nesting-cli.exe benchmark` over the stratified 100-file official `ITHackathon` slice (`--start 0 --limit 100 --stride 10 --budget-ms 2000`) and record verified `100%` checker-passing statistics in `docs/benchmark-preliminary.json`.
- [ ] Author `README.md` documenting setup, offline CLI usage (`solve`, `check`, `benchmark`), single-binary Web CAD Studio launch, IEEE-754 precision design (`g_safe = 1.005 mm`, `12`-decimal coordinates, $SO(2)$ rigid fit), Preliminary benchmark table for `01 - Hồ sơ đăng ký` (Sections B3/B5), Final Round extension seam, and Responsible AI / OSS license links (`THIRD_PARTY_LICENSES.md`).

## Verification

Run in Windows 11 PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
cargo test --workspace --release
pnpm --dir web test --run
pnpm --dir web build
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/smoke-e2e.ps1
Get-NetTCPConnection -LocalPort 3000 -ErrorAction SilentlyContinue
```

- **Expected Pass Criteria**:
  - `cargo test --workspace --release` and `pnpm --dir web test --run` pass 100% (`0 failed`), including `adversarial.rs`.
  - `scripts/smoke-e2e.ps1` prints `E2E_SMOKE_PASS` verifying static Web UI delivery, live SSE solve + `POST /api/validate` (`valid: true`), CLI solve + check (`valid: true`), and zero network crates in `nesting-core` / `nesting-cli`.
  - `Get-NetTCPConnection -LocalPort 3000` returns empty after `smoke-e2e.ps1` finishes, proving zero orphaned server processes.
  - `docs/benchmark-preliminary.json`, `README.md`, and `THIRD_PARTY_LICENSES.md` exist and report `valid_rate_pct: 100.0`.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *Port 3000 collision during E2E test or live demo*: A stale process holding `127.0.0.1:3000` could cause startup failure.
     - *Observable Break Signal*: `Get-NetTCPConnection -LocalPort 3000` finds an existing listener before `smoke-e2e.ps1` starts.
     - *Pre-Decided Response*: `smoke-e2e.ps1` inspects the owning process (`Get-Process -Id $OwningProcess`), stops stale `nesting-server` instances it owns (or fails fast with clear PID message if owned by another application), and supports `--port` override on `nesting-server`.
  2. *Windows path separator differences in static asset or dataset resolution*: Backslashes vs forward slashes in URL/path joins could break dataset loading on Windows 11.
     - *Observable Break Signal*: `smoke-e2e.ps1` fails `GET /api/dataset/set_000000.json` or static `/` asset fetch on Windows 11.
     - *Pre-Decided Response*: Use `std::path::PathBuf::join` + `std::fs::canonicalize` exclusively in Rust rather than string concatenation.
- **Rollback**: If a late UI polish build fails near submission deadline, `nesting-cli.exe` + last passing `web/dist` bundle remain independently runnable and verified via `git checkout` of `web/` without touching `crates/nesting-core`.
