# Phase 2 Report: Zero-Starvation Solver, Y-Band Contact and L-Shaped Tiling

## Outcome

Phase 2 is complete. On the full 1,000-file sweep at 250 ms, mean utilization rose from 64.27% to 70.66% (target 68.5%), with no zero-set files (down from 44) and a max latency of 236 ms (down from 1,740 ms). All 1000/1000 layouts are valid after the 12-decimal round-trip. `cargo test -p nesting-core --release` passes all 38 tests with 0 compiler warnings. Only `crates/nesting-core/src/geom.rs` and `crates/nesting-core/src/solver.rs` were changed.

## Benchmarks (seed 42, release, same machine)

| Run | Mean util | Median util | Zero-set files | Invalid | p50 / max ms |
|---|---|---|---|---|---|
| Baseline `docs/bench-1000.json`, 1000 files @250 ms | 64.27% | 67.15% | 44 | 0 | 226 / 1,740 |
| New, 1000 files @250 ms | **70.66%** | **70.46%** | **0** | 0 | 223 / **236** |
| Pre-change code, stride-20 (50 files) @250 ms | 67.69% | 67.46% | 0 | 0 | 226 / 227 |
| New, stride-20 (50 files) @250 ms | **70.93%** | **70.87%** | 0 | 0 | 223 / 232 |
| New, 56 historically starving/slow files @250 ms under a concurrent second sweep | 69.35% | 68.93% | 0 | 0 | 226 / 242 |
| New, same 56 files @60 ms | 51.90% | 51.31% | 0 | 0 | 35 / 41 |
| Baseline Fast5s, 50 files | 68.90% | 68.79% | n/a | 0 | p50 4,981 |
| New Fast5s, 50 files | 71.52% | 71.46% | 0 | 0 | p50 4,454 |

On the same 50-file sample, 26 files gained sets and 3 lost sets (by 1 or 2). The 44 zero-set files in the old sweep did not reproduce on an idle machine even with the old code. They came from host contention, so the guaranteed seed plus the 60 ms stress run is the real evidence that starvation is gone.

## What changed

- **geom.rs**
  - Added `SpatialShape::x_span_in_y_band`, which gives the exact clipped polygon span and the chord span for circles.
  - Added `min_area_obb_angle` and `longest_edge_angle`.
  - `slide_left_exact` now queries only the grid rows in the band and places anchors on both sides of each obstacle. After a probe is blocked, it skips past the blocking obstacle's right contact. It also gained an `_excluding` variant and a coarse 5-step variant.
  - Added `slide_down_exact` and `slide_down_exact_excluding`.
  - `candidate_y_levels` now tries frontier levels first: the band limits and the levels of the 24 rightmost obstacles, capped at 12, then 4 sampled interior levels.
- **solver.rs**
  - Poses come as `(θ, θ+π)` pairs with `opposite_pose_idx`, sorted by column waste. Rotation windows are canonical and handle wrap-around.
  - The `.min(4)` caps are gone. `PoseBudget` now decides how many poses each pass tries.
  - Added `PosePref::{Any, Hint, Commit}`. ComplementaryPairs followers commit to the opposite pose, and Stage 2 commits on 60% of its pose mutations.
  - Placements are scored by envelope growth plus gravity, with an exact score bound for pruning. The winner is settled by an exact left slide, then a slide down, then a re-slide.
  - Placement output (`instance_to_placement`) and the BVH collision shape (`instance_to_spatial_shape`) are now built by separate functions.
  - Headroom is `reserve_ms = (budget/12).clamp(15, 1500)`, with `HARD_SEARCH_CAP_MS = 110_000`. Stop checks are finer-grained.
  - Added the guaranteed seed: pose limit 2, then 4 with delta 0, then all poses. It is replicated only on unlocked sheets with no obstacles, capped at `n_cap`, and promoted lazily.
  - Super-block changes:
    - `required_min_h` now uses `f64::max`, and `required_min_w` gates the right strip.
    - It runs 2 or 3 strategies across the row subdivisions.
    - Each task adds sets one at a time and keeps the best `k`.
    - The kept block is compacted in X/Y inside `h_sub` before candidates are compared.
    - Interior blocks are sealed, and extra sets go into the L-shaped tail: the top band, the right strip and any space above a partial column.
  - Stage 1 runs sequentially when 55 ms or less remains.
  - Stage 2 changes:
    - It keeps a stateful incumbent with Metropolis SA, `T = T0·0.9^epoch`.
    - For `n_best >= 6`, the leftmost intact sets are frozen. Suffix set ids start at `max(frozen, locked) + 1`.
    - Each worker owns a `SpatialIndex` that persists across epochs, rolled back after each epoch and rebuilt when `n_best` grows.
    - `strip_cap` scales with `n_best`, and the gap-adaptive plateau exit applies only once a finite strip is known.
    - Compaction runs a domino sweep, then a `(dx, dy, dθ)` polish. The `dθ` step is clamped to the window along the shortest modular arc, using cached rotated geometry. A final squeeze at 1.0005 mm follows.
  - `forbidden_zones` become static obstacles, and `allowed_angles_deg` restricts the pose bank, both inside `solve_with_seam`.
- **New tests:**
  - `test_wrapped_grainline_windows_clamp_along_shortest_arc` and `test_wrapped_grainline_solve_and_compaction_stay_in_window` cover the `[357, 3]` and `[-3, 3]` windows.
  - `test_narrow_sheet_guaranteed_seed`
  - `test_superblock_l_shaped_tail_recovers_sets_above_tiled_rows`
  - `test_public_forbidden_zones_and_angle_windows_are_honored`
  - `test_low_n_stage2_runs_multiple_epochs`
  - `test_tight_250ms_deadline_compliance`

## Deviations from the phase text (all measured or required for correctness)

1. **Super-block time share is `rem*4/5` on short budgets, not `3/5`.** On the 50-file sample, 3/5 gave 70.18% and 4/5 gave 70.68%, because Stage 1 almost never wins at 250 ms. Block search gets half of that window, and the tail fill gets the other half.
2. **Super-block tasks keep adding sets until the row is full, instead of only k=1/k=2.** The best `k` is kept, so the search can stop at any point and still return a block. At 250 ms most tasks end at k=1, and longer budgets reach k≥2.
3. **Stage 2 uses `par_iter_mut` over per-worker `SpatialIndex` values instead of Rayon `map_init`.** `map_init` state does not persist across separate parallel calls, so it cannot meet the "reused across epochs" requirement.
4. **The seed is also promoted whenever it has more sets than the current best**, not only when the best has 0. This made a large-sheet test reliable when the machine was loaded.
5. **Speed heuristics (all positions are still collision-checked, so validity is unaffected):**
   - Candidate ranking uses a coarse slide, and the winner is re-polished exactly.
   - Anchors behind a known blocker are skipped.
   - Y-levels are capped at 12+4; tuning showed 28+8 was too slow at 250 ms (67.7%).
   - Stage 2 suffix search and compaction start at an `x_floor` just left of the mutable suffix.
   - Stage 1 runs only when the super-block tiling has not produced a layout (see the follow-up section); there is no partial time cap.
6. **The tail seal also covers the top row or last column when that region cannot fit any piece**, which keeps the tail fill fast. Otherwise the seal matches the plan: interior sub-grid only, with boundary pieces as explicit obstacles.
7. **The `solve_with_seam` `angle_overrides` argument keeps its old closed-interval `(lo, hi)` radian meaning**, converted to canonical windows internally, for backward compatibility with `test_locked_obstacle_and_restricted_angle_seam`.

## Unresolved questions / concerns

- Fast5s on 50 files reaches 71.52%, below the plan-level 72.0% target by 0.48 points, and p50 is 4,454 ms against the ≤2,500 ms target. Both belong to the phase-5 gate, but the cause is here: Stage 2 epochs cost 0.5–0.8 s on high-n sheets, because the suffix packs ~100 pieces around ~250 frozen obstacles. So SA rarely reaches the plateau exit. Faster suffix placement, or a smaller suffix, is the next lever.
- `cargo clippy` reports style lints (too-many-arguments, `map_or` simplifications and similar) across the crate. These are not compiler warnings and were not part of the acceptance gate.
- The CLI now prints `wall_ms`, which suggests another agent changed `nesting-cli` while this phase ran. The benchmarks above used the working tree as it was.

## Follow-up: Fast5s utilization and p50 (2026-12-20)

Both Fast5s targets are now met, by thin margins: on the 50-file sample (`--stride 20 --preset fast --seed 42`), mean utilization is 72.03% (target ≥ 72.0%) and p50 is 2,442 ms (target ≤ 2,500 ms). The 250 ms sweep stays inside its guardrails. `cargo test --workspace --release` passes: 38 nesting-core tests and 4 CLI tests, with 0 warnings.

| Run | Mean util | Median util | Zero-set files | Invalid | p50 ms | Max ms |
|---|---|---|---|---|---|---|
| Fast5s, 50 files, before follow-up | 71.52% | 71.46% | 0 | 0 | 4,454 | 4,462 |
| Fast5s, 50 files, after | **72.03%** | 71.63% | 0 | 0 | **2,442** | 4,455 |
| 250 ms, 50 files, before follow-up | 70.93% | 70.87% | 0 | 0 | 223 | 232 |
| 250 ms, 50 files, after | 70.72% | 70.70% | 0 | 0 | 223 | 239 |
| 250 ms, 1000 files, before follow-up | 70.66% | 70.46% | 0 | 0 | 223 | 236 |
| 250 ms, 1000 files, after | 70.56% | 70.41% | 0 | 0 | 224 | 263 |

The 0.1–0.2 point dip at 250 ms is about one set on the 50-file sample, which is within the run-to-run timing noise seen during tuning (±1–2 sets).

### Changes (solver.rs only)

- **Tail completion on several blocks.** The 16 leading super-block candidates (those with total sets ≥ best − 1) now each get their L-shaped tail completed in parallel, and the best finished layout wins. A block with a slightly wider leftover strip often recovers more tail sets. At Fast5s this gave about +0.3 points.
- **Stage 1 is skipped once the super-block has produced a layout.** Across every trace, it never beat the tiling and used about 1.4 s at Fast5s. It still runs for locked or obstacle sheets and whenever no layout exists.
- **Stage 2 now runs 8 independent annealing chains.** Each chain has its own frozen prefix, with mutable suffix sizes of {1, 2, 3, 4, 5, 6, 8, 10} sets. Each owns a persistent spatial index, its own incumbent and its own RNG. Chains with small suffixes re-pack only the last tiled columns, so they are cheap; larger ones restructure more. The first epoch replays every chain's incumbent.
- **Stage 2 suffix re-packing no longer probes pockets.** Pocket probing scans every indexed entry, and around a large frozen prefix that dominated the epoch cost.
- **Convergence exit.** A target is abandoned when the best strip has not improved for 2, 4 or 8 epochs, or after 120, 280 or 600 ms. The thresholds depend on the remaining overflow (more than 10%, 3–10%, or 3% or less), and the window restarts after each promotion. It applies only when `early_stop` is on and a finite strip is known.
- **Longer super-block window on long budgets.** It is now `(rem·2/5).clamp(250, 1500)`, up from a 900 ms cap.

### What was tried and rejected (Fast5s, 50 files)

- **A wider super-block portfolio** (8 ordering strategies instead of 3) gave 71.16–71.29% with a slower p50. Block diversity was not the bottleneck.
- **Fewer mutable sets per chain** (at most 6) with 4 poses ran faster (p50 1,256–2,151 ms) but reached only 71.47–71.77%.
- **Removing the convergence windows altogether** showed that Stage 2 contributes mostly on low-n sheets where the tiling leaves 400 mm or more unused, such as set_000080 and set_000320.

### Remaining concerns

- Both Fast5s targets are met with little margin: +0.03 points and 58 ms. Timing noise on a busier host could push either one over.
- The 1000-file max_ms rose from 236 to 263, still well under 400.
- p95 at Fast5s is 3,584 ms. Low-n sheets keep promoting through Stage 2, and each new target restarts the window.
