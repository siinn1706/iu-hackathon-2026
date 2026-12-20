---
phase: 2
title: "High-Performance Anytime Multi-Set Solver & HITL Compaction"
status: completed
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
  <!-- Updated: Red Team Review - Accelerated checker EdgeBVH, monotonic slide_left_exact, unified LockedPlacement & HITL error contracts, adaptive delta_sheet, coordinator-thread callback, and deterministic mode clarity -->
  - **Fast Exact Narrow-Phase (`EdgeBVH` + `SpatialIndex`)**: Build a flat array binary Edge AABB tree per cached polygon pose and a bounded uniform spatial grid (dynamic cell size capping total grid cells `<= 65_536`) supporting `insert_static_obstacle`, `collides_at`, `collides_at_excluding`, `update_piece`, and `slide_left_exact`. Also wire `EdgeBvh` + bounded spatial grid into `checker::validate_exact` so dense `200`-piece × `256`-vertex validation completes in `< 5 ms` with exact witness parity.
  - **Concave Hollow & Circle Pocket Probing**: Replace naive non-monotonic binary search in `slide_left_exact` with Y-band obstacle-interval scanning / right-to-left contact bracketing + binary polish strictly inside a single verified collision-free bracket `[x_blocked, x_free]`, plus interior void probing so small pieces and circles nest inside concave C/U hollows at `g_safe = 1.005 mm` (relaxing `delta_sheet` from `0.002 mm` down to `1e-5`/`0.0` automatically on exact-fit tight sheets).
  - **Multi-Set Interlocking & Anytime Metaheuristic**:
    - Pack across set boundaries (`Set 1..n_target`) so adjacent sets interlock (e.g., complementary `0°` / `180°` trouser legs).
    <!-- Updated: Validation Session 1 - Added Periodic Super-Block Tiling fast path for n_max > 40 -->
    - **High-`n` Periodic Super-Block Fast Path (`n_max > 40`, unlocked sheet)**: When small-area sets yield `n_max > 40` (and `locked_placements.is_empty()`), optimize a compact `1`-set or `2`-set super-block bounding rectangle `(ΔX, ΔY)`, replicate verified copies across `[delta_sheet, L - delta_sheet] × [delta_sheet, W - delta_sheet]` with `g_safe = 1.005 mm` pitch in `O(1)` per copy, and greedily pack additional complete sets into the remaining tail strip `[X_tiled, L] × [0, W]` before handing off to Stage 2 verification — preventing `O(M^2)` search blowup on tiny pieces/circles.
    - Run `rayon`-parallel portfolio restarts combining Constructive Heuristic Ordering, Ruin-and-Recreate (Large Neighborhood Search on bottleneck rightmost *unlocked* pieces), Simulated Annealing sequence/angle perturbations, and continuous coordinate-descent compaction `(dx, dy, dθ)` alternating Left-Down and Bottom-Left passes (using `collides_at_excluding`, centroid-pivoted on-demand `EdgeBvh` on rightmost bottleneck pieces only, and respecting discrete allowed angle intervals `PiecePreprocess::candidate_angles: Vec<(f64, f64)>` so fixed-angle sets like `[(0,0), (π,π)]` disable `dθ`).
  - **Execution-Time Tie-Breaker Early Exit**:
    - Compute sound upper bound $n_{\max} = \lfloor (L \cdot W) / A_{\text{set}} \rfloor$. Stop immediately as soon as $n_{\text{best}} == n_{\max}$.
    - When `config.early_stop` is enabled, stop early once $n_{\text{best}}$ stabilizes and $L_{\text{used}}(n_{\text{best}} + 1)$ fails to improve over configurable plateau window, banking fast runtime for `< 0.01 mm²` tie-breakers.
  - **Hard Timeout & Streaming Cancellation**: Enforce hard search cutoff `min(config.timeout_ms, 112_000)` (reserving `3s` headroom under `115s` / `120s` limit for final `validate_exact`), checked via monotonic `Instant` in every inner loop plus external `Option<&AtomicBool>` cancellation; invoke `FnMut(SolveProgress)` strictly on the coordinator thread after `rayon` epoch barriers whenever a strictly better valid `n` (or tighter strip length) passes `checker::validate_exact`.
  - **HITL Locked-Piece Compaction (`locked_placements`)**: Define `LockedPlacement = Placement` (`#[serde(default)]` in `SolverConfig`; `cancel_flag` is NEVER inside `SolverConfig`). Pre-validate via `checker::validate_locked_placements` (`set_id >= 1`, `count <= quantity`, rigid-fit, bounds, locked-vs-locked gap `>= 1.0 - 1e-6`), returning `Result<SolveOutcome, SolveError>` (`SolveError::InvalidLockedPlacements(ValidationReport)` or `SolveError::UncompletableLockedSets`). Pre-seed locked shapes as immovable obstacles (`g_safe` applied only against newly placed pieces), complete partially-locked `set_id`s first, allocate new `set_id`s starting at `max_locked_set_id + 1`, evaluate `L_used_unlocked` separately from valid boundary-touching locks, and pin locked pieces as immutable across Stage 0 fallback, LNS, and compaction.
  - **Extension Trace Proof**: Verify static obstacle pre-seeding + per-piece restricted angle intervals `PiecePreprocess::candidate_angles` via unit test `test_locked_obstacle_and_restricted_angle_seam`.
- **Non-Functional Invariants**:
  - Deterministic reproducibility in fixed-iteration/work-budget mode (`SolverConfig.seed` with deterministic `(n desc, L_used asc, worker_id asc)` barrier reduction per epoch); wall-clock anytime mode is explicitly best-effort bounded under OS scheduling.
  - Zero network dependencies added to `nesting-core` or `nesting-cli` (root `Cargo.lock` stays 100% network-free).
  - Every promoted `best_solution` MUST pass 12-decimal JSON round-trip `checker::validate_exact` before emission or callback broadcast.

## Architecture & Data Flow

```text
InputSpec + SolverConfig (timeout_ms <= 115_000, preset, seed, locked_placements) + Option<&AtomicBool>
     │
     ▼
1. Preprocess (< 2 ms)
   ├── Compute A_set, n_max = floor((L * W) / A_set)
   ├── OBB Principal Angle θ_obb + PiecePreprocess::candidate_angles (16/32 discrete angles / intervals; Circle = [0.0])
   └── Build flat EdgeBVH + Y-slice envelope per pose
     │
     ▼
2. Validate locked_placements (set_id >= 1, count <= qty, bounds, gap >= 1-1e-6) & seed immutable obstacles
     │
     ▼
3. Parallel Portfolio Baseline (< 150 ms via rayon; deterministic barrier reduction)
   ├── Orderings: Area-Desc, Length-Desc, OBB-Perimeter-Desc, 0°/180° Complementary Pair
   └── Left-Slide Contact-Bracket Skyline + Concave Void Pocket Probe ──► Exact Checker Gate ──► Emit SolveProgress #1
     │
     ▼
4. Anytime Target-(n_best + 1) Strip Minimization Loop (until n_best == n_max, plateau, cancel, or 112s search cutoff)
   ├── Parallel Workers minimize L_used_unlocked(n_best + 1) on [0, +∞) x [0, W] (locked pieces immutable)
   ├── Operators: Ruin-and-Recreate rightmost 25% unlocked + SA angle/order swap + Centroid-Pivoted (dx, dy, dθ) Jostle
   └── Whenever L_used_unlocked <= L - delta_sheet (adaptive -> 0.0 on exact-fit):
         Synthesize 12-dec OutputSpec ──► checker::validate_exact ──► Promote n_best++ & Coordinator Emit SolveProgress
```

## Files to Create / Modify

- Modify: `crates/nesting-core/Cargo.toml` — Add pure-Rust crates `rayon = "1.10"`, `fastrand = "2.1"`, `smallvec = "1.13"`.
- Modify: `crates/nesting-core/src/model.rs` — Add `BudgetPreset` (`Fast5s`, `Balanced30s`, `Max115s`, `Custom`), `SolverConfig` (JSON-serializable, `#[serde(default)] locked_placements: Vec<Placement>`, no `cancel_flag`), `LockedPlacement` type alias for `Placement`, `SolveProgress` (`complete_sets`, `n_max`, `wasted_area_mm2`, `utilization_pct`, `elapsed_ms`, `strip_length_mm`, `best_output`, `validation_report`).
- Modify: `crates/nesting-core/src/geom.rs` — Add Andrew's monotone chain `convex_hull`, `min_height_obb_angle`, flat `EdgeBvh` (`Vec<BvhNode>` with subtree AABB distance pruning), `SpatialIndex` (bounded uniform grid `<= 65_536` cells + X-span broad-phase supporting `insert_static_obstacle`, `collides_at`, `collides_at_excluding`, `update_piece`, and `slide_left_exact`), and concave void candidate sampler.
- Modify: `crates/nesting-core/src/checker.rs` — Accelerate `validate_exact` pairwise narrow-phase with `EdgeBvh` + bounded uniform spatial grid (preserving exact `< 1.0 - 1e-6` witness coordinates in `< 5 ms` on dense 200-piece layouts).
- Modify: `crates/nesting-core/src/solver.rs` — Implement `PiecePreprocess` (`candidate_angles: Vec<(f64, f64)>`), `solve_with_callback(&InputSpec, &SolverConfig, Option<&AtomicBool>, impl FnMut(SolveProgress)) -> Result<SolveOutcome, SolveError>`, multi-set interlocking LNS/SA workers with coordinator-thread barrier reduction, continuous `(dx, dy, dθ)` micro-compaction, HITL partial-set completion (allocating new `set_id`s from `max_locked_set_id + 1`), early-exit guards, and Extension Seam unit test.
- Modify: `crates/nesting-cli/src/main.rs` — Add `--preset <fast|balanced|max>`, `--timeout-ms <u64>` (strictly overrides `--preset`), `--seed <u64>`, `--no-early-stop` flags and stderr live progress summary.

## Tasks & Steps

- [x] Add `rayon`, `fastrand`, and `smallvec` to `crates/nesting-core/Cargo.toml`; verify `cargo tree -p nesting-cli` remains 100% network-free.
- [x] Implement `convex_hull` and `min_height_obb_angle` in `geom.rs` so pieces rotated arbitrarily in input JSON align cleanly along `+X`/`+Y`.
- [x] Implement flat `EdgeBvh` in `geom.rs` for polygons (`> 8` edges) and verify via property/unit tests across 200 random pose pairs that `EdgeBvh::collides_within(g_safe)` matches brute-force `exact_shape_distance < g_safe` 100% identically (`0` false negatives, `0` false positives).
- [x] Implement `SpatialIndex` in `geom.rs` (bounded `<= 65_536` grid cells) with `insert_static_obstacle`, `collides_at`, `collides_at_excluding`, `update_piece`, `slide_left_exact` (Y-band obstacle-interval contact bracketing + binary polish strictly inside a verified collision-free bracket `[x_blocked, x_free]`), and `sample_concave_pocket_anchors` (testing interior voids of placed large polygons for small pieces & circles); integrate `EdgeBvh` + bounded grid into `checker::validate_exact` and verify `< 5 ms` on a synthetic 200-piece × 96-vertex layout.
- [x] Build the multi-set anytime solver in `solver.rs`:
  - Stage 1 parallel portfolio over 8 heuristic sort/angle seeds producing first valid `SolveProgress` in `< 200 ms` with adaptive `delta_sheet` (relaxing to `0.0` on exact-fit sheets).
  - Stage 2 target `n_best + 1` strip-length minimizer (`L_used_unlocked`) using `rayon` worker chunks synchronized at fixed-iteration cooperative epoch barriers (`50..100 ms` max, invoking `FnMut(SolveProgress)` strictly on the coordinator thread and respecting `112_000 ms` search cutoff so final `validate_exact` finishes `< 115s`).
  - Continuous local compaction pass (`±2 mm`, `±3°` centroid-pivoted coordinate descent using `collides_at_excluding` and on-demand `EdgeBvh` on rightmost unlocked bottleneck pieces, strictly respecting `PiecePreprocess::candidate_angles` intervals so discrete angles disable `dθ`) triggered when `L_used_unlocked` is within `1.06 * L`.
  - Immediate termination when `n_best == n_max` or plateau threshold triggers.
- [x] Implement HITL `locked_placements` seeding in `solver.rs`: validate locked pieces first via `validate_locked_placements` (`set_id >= 1`, `count <= quantity`, bounds, locked-vs-locked `>= 1.0 - 1e-6`, returning `Err(SolveError::InvalidLockedPlacements(report))` on failure), pin locked pieces immutable across Stage 0/LNS/compaction, pack missing pieces of incomplete locked sets first (returning `Err(SolveError::UncompletableLockedSets)` if geometrically impossible rather than erasing locks), then pack additional complete sets numbered from `max_locked_set_id + 1`.
- [x] Add unit tests in `solver.rs`:
  - `test_anytime_beats_or_equals_baseline`: verifies anytime solver achieves `>= baseline n` and `validate_exact == true` on multi-piece concave + circle fixture.
  - `test_early_exit_on_n_max`: sheet sized for exact `n_max = 1` (proving adaptive `delta_sheet` works on exact-fit boundaries) exits in `< 200 ms` even when given a `30_000 ms` budget.
  - `test_cancellation_and_deadline_cap`: pre-triggered `AtomicBool` or `50 ms` timeout returns valid fallback/best within `< 100 ms`.
  - `test_hitl_locked_partial_set_completion`: locks 2 pieces of `set_id = 2` (including one touching `x = L` and verifying `set_id` allocation starts at `3` without collision), verifies solver preserves exact locked poses (`<= 1e-9 mm` delta) and completes remaining pieces + extra sets validly; also tests over-quantity lock rejection without underflow panic.
  - `test_locked_obstacle_and_restricted_angle_seam` (**Extension Trace Proof**): inserts a central static obstacle polygon + restricts `PiecePreprocess::candidate_angles` to discrete intervals `[(0, 0), (π, π)]`, verifying valid clearance `>= 1.0 mm` from obstacle and reconstructed angle in `{0, π}` within `1e-6 rad`.
  - `test_high_n_periodic_superblock_tiling`: small circle/polygon set with `n_max > 80` solves in `< 500 ms` using the Periodic Super-Block Fast Path, packing `n >= 40` complete sets with `validate_exact == true` (`0` violations).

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
