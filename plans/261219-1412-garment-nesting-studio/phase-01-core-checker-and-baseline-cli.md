---
phase: 1
title: "Core IEEE-754 Checker & Vertical-Slice Baseline CLI"
status: completed
priority: P1
effort: "3h"
dependencies: []
---

# Phase 1: Core IEEE-754 Checker & Vertical-Slice Baseline CLI

## Goal

Deliver a working, zero-network Rust workspace (`nesting-core` + `nesting-cli`) implementing the official JSON contract, the exact IEEE-754 geometric checker (`ε = 1e-6 mm`), and a deterministic Skyline/Bottom-Left-Fill complete-set baseline solver so a 100% valid end-to-end deliverable exists within the first 3 hours.

## Requirements

- **Functional Requirements**:
  <!-- Updated: Red Team Review - Bounded Input/Output DoS guards, simplicity check, algebraic SO(2), placement_index, early dataset fetch, and serde_json raw_value -->
  - Fetch & validate the official 1,000-file training corpus early via `scripts/fetch-dataset.ps1` (`https://github.com/miqua2308/ITHackathon.git` -> gitignored `data/ITHackathon/train`, asserting all 1,000 non-empty `set_000000.json`..`set_000999.json` files exist and parse under `validate_input_spec`).
  - Parse official `InputSpec` with strict DoS/overflow bounds (`1 <= L, W <= 1_000_000`; `1..=30` unique `piece_id` types; `quantity >= 1`; `sum(quantity) <= 40`; simple non-self-intersecting CCW polygons `3..=256` vertices with `|coord| <= 1e7`, `area > 0`, distinct consecutive vertices, allowing `180°` collinear continuations while rejecting improper crossings / `0°` fold-backs; or circles with integer `1 <= radius <= 500_000`).
  - Serialize official `OutputSpec` (`{"placements": [...]}`) using `serde_json = { version = "1", features = ["raw_value"] }` (never `arbitrary_precision`), validating `f64::is_finite()`, normalizing `-0.0` (`|v| < 0.5e-12 -> 0.0`), and emitting 12-decimal JSON numeric tokens (`RawValue::from_string(format!("{:.12}", clean_v))`) preserving exact input vertex count and cyclic index order.
  - Implement exact IEEE-754 `checker::validate_exact(&InputSpec, &OutputSpec) -> ValidationReport` (plus `checker::validate_locked_placements(&InputSpec, &[Placement]) -> ValidationReport` validating `set_id >= 1`, `count(set_id, piece_id) <= quantity`, rigid-fit, sheet bounds, and pairwise clearance without requiring complete sets):
    1. Complete-set & cardinality validation: cap `placements.len() <= 20_000` and collected `violations.len() <= 256` (`truncated: bool`); require `set_id >= 1`, known `piece_id`, matching shape variant (`vertices` vs `center`), exact `Q.len() == P.len()`, and exact `quantity` of every `piece_id` per distinct `set_id`; empty `{"placements": []}` is valid (`n = 0`, `WA = L * W`).
    2. Proper Rigid Transform Match (`SO(2)`, no reflection/scaling): require `f64::is_finite()` on all `OutputSpec` coordinates; compute centroids $\bar{P}, \bar{Q}$ and algebraic cross-covariance $C = \sum (p_{ix} q_{ix} + p_{iy} q_{iy})$, $S = \sum (p_{ix} q_{iy} - p_{iy} q_{ix})$, $R = \text{hypot}(C, S)$, $(\cos\theta, \sin\theta) = (C/R, S/R)$ (rejecting if `!R.is_finite() || R <= 1e-15`), $\hat{Q}_i = \bar{Q} + \text{Rot}(\theta)(P_i - \bar{P})$. Use fail-closed `NaN`-safe checks (`!(residual <= 1e-6)`) for all $i = 1\dots m$; run all subsequent checks on $\hat{Q}$ (and exact input `radius` at submitted finite `center` for circles).
    3. Sheet containment: fail-closed `NaN`-safe checks requiring all $\hat{Q}_i \in [-\varepsilon, L+\varepsilon] \times [-\varepsilon, W+\varepsilon]$ and circle $[c_x \pm r, c_y \pm r] \subseteq [-\varepsilon, L+\varepsilon] \times [-\varepsilon, W+\varepsilon]$.
    4. Exact cutting gap (`g = 1.0 mm`): analytical minimum solid Euclidean distance across all placed piece pairs (`polygon-polygon` including concave interior containment, `polygon-circle` using true radius without polygonization, `circle-circle`) must satisfy fail-closed `dist.is_finite() && dist >= 1.0 - 1e-6`. Emit `placement_index_a: Option<usize>`, `placement_index_b: Option<usize>`, `(set_id, piece_id)`, and unified closest witness points `(witness_a, witness_b, distance_mm)` on every violation, plus `n_max` on `ValidationReport`.
  - Implement a fast constructive complete-set baseline solver (`solver::solve_baseline`) using internal safety clearance `g_safe = 1.005 mm` and adaptive sheet inset (`delta_sheet = 0.002 mm` default, automatically relaxing down to `1e-5` / `0.0` on exact-fit tight sheets), gated by 12-decimal JSON round-trip `checker::validate_exact` before returning (falling back to `{"placements": []}` if even 1 set is geometrically impossible).
  - Expose standalone zero-network CLI `nesting-cli` with `solve <input.json> -o <placements.json>` and `check <input.json> <placements.json>`.
- **Non-Functional Invariants**:
  - Root `Cargo.toml` sets `exclude = ["crates/nesting-server"]` and `[workspace.package] license = "MIT"` so root `Cargo.lock` and `cargo tree -p nesting-cli` contain **zero** network crates (`tokio`, `hyper`, `axum`, `reqwest`, `mio`, `socket2`).
  - Solver API signature accepts `&InputSpec` only — never file paths or names (anti-fingerprinting by construction).
  - Never simplify, drop, or reorder collinear input vertices `P_1..P_m`.

## Architecture & Data Flow

```text
input.json ──► nesting-cli ──► model::InputSpec (validate bounds, CCW area > 0, sum(qty) <= 40)
                                      │
                                      ▼
                       solver::solve_baseline(&InputSpec)
                       [g_safe = 1.005 mm, adaptive delta_sheet (0.002 -> 0.0)]
                       [Packs Set 1, Set 2, ... completely; drops unfinished tail set]
                       [Reconstructs Q_i = C + Rot(θ)(P_i - P_bar) directly from canonical P_i]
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
- Create: `scripts/fetch-dataset.ps1` — PowerShell script idempotently cloning `https://github.com/miqua2308/ITHackathon.git` (`--depth 1`) into gitignored `data/ITHackathon` and verifying all `1,000` non-empty `train/set_000000.json`..`set_000999.json` files exist on every run.
- Create: `Cargo.toml` — Workspace root (`resolver = "2"`, `members = ["crates/nesting-core", "crates/nesting-cli"]`, `exclude = ["crates/nesting-server"]`, `[workspace.package] license = "MIT"`, `[profile.release]` with `lto = "thin"`, `codegen-units = 1`, `opt-level = 3`).
- Create: `crates/nesting-core/Cargo.toml` — Dependencies: `serde` (derive), `serde_json = { version = "1", features = ["raw_value"] }`, `thiserror`; `license.workspace = true`.
- Create: `crates/nesting-core/src/lib.rs` — Public module exports (`model`, `geom`, `checker`, `solver`).
- Create: `crates/nesting-core/src/model.rs` — `InputSpec`, `PieceDef`, `PieceShape` (custom untagged/field-dispatched serde for `vertices` vs `radius`), `OutputSpec`, `Placement` (12-decimal `RawValue` finite-checked serializer), `ValidationReport` (including `n_max`, `truncated: bool`), `Violation` (including `placement_index_a`, `placement_index_b`, `witness_a`, `witness_b`, `distance_mm`), `ViolationKind`, `SolveOutcome`, `SolveError`.
- Create: `crates/nesting-core/src/geom.rs` — `signed_area`, `is_simple_polygon`, `point_in_or_on_polygon`, `point_to_segment_witness`, `segment_to_segment_witness`, `exact_shape_distance_witness`, `Aabb`.
- Create: `crates/nesting-core/src/checker.rs` — `procrustes_rigid_fit_so2` (algebraic `(C/R, S/R)`), `validate_input_spec`, `validate_locked_placements`, `validate_exact`.
- Create: `crates/nesting-core/src/solver.rs` — Constructive Skyline/Bottom-Left-Fill complete-set packer (`g_safe = 1.005 mm`, adaptive `delta_sheet`, `0°/90°/180°/270°` angles, direct canonical vertex synthesis, exact checker gate).
- Create: `crates/nesting-core/tests/fixtures/sample_trouser_and_circle.json` — Deterministic fixture containing concave L/C trouser panels, collinear-edge waistband, and circular badge (`radius: 45`).
- Create: `crates/nesting-cli/Cargo.toml` — Dependencies: `nesting-core`, `clap` (derive), `serde_json`; `license.workspace = true`.
- Create: `crates/nesting-cli/src/main.rs` — CLI entry point supporting `solve`, `check`, and `validate-dataset` with deterministic exit codes (`0` valid, `1` geometric/input error).

## Tasks & Steps

- [x] Initialize `.gitignore`, `scripts/fetch-dataset.ps1`, and root `Cargo.toml` workspace (`exclude = ["crates/nesting-server"]`, `[workspace.package] license = "MIT"`, optimized `[profile.release]`).
- [x] Implement `crates/nesting-core/src/model.rs` with strict input invariant checks (`1 <= L, W <= 1_000_000`, `1..=30` unique `piece_id`s, `quantity >= 1`, `sum(quantity) <= 40`, `3..=256` distinct consecutive vertices with `|coord| <= 1e7`, non-self-intersecting simple polygon allowing `180°` collinear continuations, CCW `signed_area > 0`, integer `1 <= radius <= 500_000`, `f64::is_finite()`) and 12-decimal numeric JSON formatting via `serde_json::value::RawValue::from_string(format!("{:.12}", clean_v))` (explicitly rejecting non-finite floats and normalizing `-0.0`, with a unit test verifying exact `0.000000000000` tokens and no `e-` notation).
- [x] Implement `crates/nesting-core/src/geom.rs` covering exact point-to-segment, segment-to-segment intersection/distance with closest witness points `([f64; 2], [f64; 2])`, `is_simple_polygon`, boundary-safe `point_in_or_on_polygon`, and analytical `Polygon`/`Circle` pairwise solid distance.
- [x] Implement `crates/nesting-core/src/checker.rs` replicating the exact IEEE-754 Official Checker (`EPS = 1e-6`, `GAP = 1.0`) plus `validate_locked_placements`:
  - Complete-set grouping by `set_id >= 1` (forbidding partial sets, unknown IDs, shape mismatch, or `Q.len() != P.len()`, allowing empty `placements: []`; capping `placements <= 20_000` and `violations <= 256` with `truncated` flag).
  - Algebraic `SO(2)` Procrustes rigid-fit reconstruction `Q_hat` without reflection (`det = +1`, `(C/R, S/R)` with `R <= 1e-15` guard) and fail-closed `NaN`-safe vertex residual check (`!(residual <= 1e-6)`).
  - Fail-closed sheet boundary check `[-1e-6, L + 1e-6] x [-1e-6, W + 1e-6]` on `Q_hat` and exact circles.
  - Fail-closed pairwise clearance check (`!(dist >= 1.0 - 1e-6)`) recording `Violation` structs with `placement_index_a`, `placement_index_b`, `(set_id, piece_id)`, and unified `witness_a`, `witness_b`, `distance_mm`.
  - Compute exact `A_set`, `n_max = floor((L*W)/A_set)`, `complete_sets (n)`, `wasted_area_mm2 (L*W - n*A_set)`, and `utilization_pct`.
- [x] Write adversarial unit tests in `crates/nesting-core/src/checker.rs` covering:
  - Reflected (mirrored) asymmetric & symmetric CCW polygons (must FAIL rigid-fit check even for squares/equilateral triangles because CCW vertex indexing reverses under reflection).
  - Polygon with collinear vertices (must PASS when rigid-transformed, FAIL if a collinear vertex is shifted by `2e-6 mm`).
  - Small piece / circle inside a concave C-shaped pocket with `1.05 mm` gap (PASS) vs inside solid interior (FAIL with distance `0.0`).
  - Circle–circle and polygon–circle gap at `0.999998 mm` (FAIL) vs `1.000000 mm` (PASS) proving zero polygonization error.
  - Boundary touch at `x = 0.0` and `y = W` (PASS) vs `x = -2e-6` (FAIL).
  - Partial set (`set_id: 1` missing 1 quantity of `R1`) (FAIL).
- [x] Implement `crates/nesting-core/src/solver.rs` baseline complete-set solver:
  - Sort piece instances within each set by decreasing area; test 4 cardinal orientations (`0, π/2, π, 3π/2`), place each piece at minimum-`X` valid anchor along candidate `Y` skyline coordinates using `g_safe = 1.005 mm` and adaptive sheet inset (`delta_sheet = 0.002 mm` default, relaxing down to `0.0` on exact-fit sheets).
  - Commit a set only when 100% of its piece instances fit within sheet bounds; stop adding sets when Set `k+1` overflows `L` or `Instant::now()` reaches deadline.
  - Reconstruct output vertices directly from input `P_i`, serialize/round via 12-decimal `RawValue` round-trip, verify with `checker::validate_exact`, and return `SolveOutcome`.
- [x] Implement `crates/nesting-cli/src/main.rs` (`solve`, `check`, and `validate-dataset`), fixture `crates/nesting-core/tests/fixtures/sample_trouser_and_circle.json`, and run `scripts/fetch-dataset.ps1` + `nesting-cli validate-dataset` over all 1,000 official `train/set_000000..000999.json` files in Hour 1.

## Verification

Run in PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/fetch-dataset.ps1
cargo test --workspace
cargo tree -p nesting-cli
cargo run --release -p nesting-cli -- validate-dataset --dir data/ITHackathon/train
cargo run --release -p nesting-cli -- solve crates/nesting-core/tests/fixtures/sample_trouser_and_circle.json -o target/sample_placements.json
cargo run --release -p nesting-cli -- check crates/nesting-core/tests/fixtures/sample_trouser_and_circle.json target/sample_placements.json
```

**Expected Pass Criteria**:
- `scripts/fetch-dataset.ps1` confirms `1000` non-empty files (`set_000000.json`..`set_000999.json`) and `validate-dataset` reports `1000/1000 valid, 0 errors`.
- `cargo test --workspace` exits `0` with all adversarial checker, `RawValue` 12-decimal token, and baseline solver tests passing.
- `cargo tree -p nesting-cli` and root `Cargo.lock` contain zero network crates (`tokio`/`hyper`/`axum`/`reqwest`/`mio`/`socket2`).
- `nesting-cli solve` writes `target/sample_placements.json` in `< 1s` with `n >= 1`.
- `nesting-cli check` exits `0` and prints `VALID: true | complete_sets: <n> | violations: 0`.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *12-decimal JSON serialization round-trips within `1e-6 mm` of `SO(2)` Procrustes `Q_hat`*: Serialization rounding error is `<= 5e-13 mm` (`2,000,000x` smaller than `ε = 1e-6 mm`). *Break signal*: `test_json_roundtrip_procrustes` residual exceeds `1e-10 mm`. *Pre-decided response*: format to 15 significant digits (`ryu` full `f64` precision) and re-run `validate_exact` on parsed `serde_json::from_str` output inside `solver.rs`.
  2. *Concave polygons with collinear vertices can degenerate `point_in_or_on_polygon` ray-casting*: *Break signal*: false inside/outside toggle when ray grazes a horizontal edge or vertex. *Pre-decided response*: explicit `dist_point_to_segment <= 1e-12` boundary check runs first, and strict half-open `(a.y > p.y) != (b.y > p.y)` condition excludes horizontal edges and double-counted vertices mathematically.
- **Rollback Strategy**: Phase 1 is self-contained greenfield Rust workspace code; revert cleanly via `git checkout -- crates/ Cargo.toml` or delete generated `target/sample_placements.json` without affecting external state.
