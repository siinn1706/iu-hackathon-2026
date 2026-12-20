---
phase: 2
title: "Zero-Starvation Solver, Y-Band Contact & L-Shaped Tiling"
status: completed
priority: P1
effort: "4.5h"
dependencies: [1]
---

# Phase 2: Zero-Starvation Solver, Y-Band Contact & L-Shaped Tiling

## Goal

Eliminate all `44/1,000` zero-set solver starvations and `1,740 ms` short-budget deadline overruns while boosting 1,000-file fabric utilization and winning `< 0.01 mm²` execution-time tie-breakers via Phase-0 guaranteed seeding, grid-indexed Y-band slice contact bracketing, L-shaped top-band super-block completion, Rayon-safe stateful SA/prefix-frozen LNS, and zero-allocation domino compaction.

## Context & Audit Coverage

<!-- Updated: Red Team Review - Balanced 250ms sub-budgeting, Rayon map_init thread-local prefix_index, opposite_pose_idx pairing, h_sub-bounded block compaction, partial-column seal safety, required_min_w right-tail gate, and scaled Stage 2 strip_cap -->
- Addresses verified `--ultra` review findings `U-A3`, `U-A4` (core), `U-A9`, `U-A10`, `U-B1`, `U-B2`, `U-B3`, `U-B4`, `U-B5`, `U-B6`, `U-B7`, and `U-B8` (solver wiring).
- Empirical baseline from `docs/bench-1000.json`: `64.27%` mean / `67.15%` median utilization at `250 ms/file` (`44` zero-set files, `max_ms = 1,740 ms`); `68.90%` mean / `68.79%` median at `Fast5s` (`p50 = 4,981 ms`).

## Files to Create / Modify

- Modify: `crates/nesting-core/src/geom.rs` — Add `SpatialShape::x_span_in_y_band(y_lo, y_hi)`, grid-row-indexed bidirectional anchor bracketing in `SpatialIndex::slide_left_exact` (`line 1328`), `SpatialIndex::slide_down_exact`, frontier-prioritized `SpatialIndex::candidate_y_levels` (`line 1470`), and `min_area_obb_angle` + `longest_edge_angle` helpers.
- Modify: `crates/nesting-core/src/solver.rs` — Implement Phase-0 guaranteed seed (`locked.placements.is_empty() && locked.obstacles.is_empty()` + `n_cap` guard + `pose_limit = 4` fallback), smooth adaptive headroom & fine-grained `should_stop` checks, zero-BVH `instance_to_placement`, unclamped `fast_pose_count` (`lines 769, 781, 927, 938, 1104`) + enriched `(θ, θ + π)` paired orientation bank (`opposite_pose_idx: Option<usize>`), committed `PosePref` interlocking + envelope-growth gravity scoring, `eval_block` `h_sub`-bounded 2D compaction + full-column interior seal + L-shaped top-band & right-strip (`required_min_w`) completion, Rayon `map_init` thread-local prefix-frozen suffix LNS + stateful Metropolis SA, cached-per-angle zero-allocation domino compaction + modular $S^1$ wrap-around grainline clamping + `1.0005 mm` final squeeze, scaled `strip_cap` + finite-only gap-adaptive early exit, and automatic `input.forbidden_zones` + `piece.allowed_angles_deg` wiring inside `solve_with_seam`.

## Tasks & Steps

- [x] Implement `SpatialShape::x_span_in_y_band(&self, y_lo: f64, y_hi: f64) -> Option<(f64, f64)>` in `crates/nesting-core/src/geom.rs` (exact clipped polygon edge & vertex span for `Polygon`; exact chord span for `Circle`), plus `min_area_obb_angle` and `longest_edge_angle` helpers.
- [x] Refactor `SpatialIndex::slide_left_exact` in `geom.rs` (`line 1328`) to query ONLY `self.cells` rows overlapping `[y_lo, y_hi]`, emit bidirectional Y-band anchors (`band_max_x + g_safe` and `band_min_x - tpl.aabb_w() - g_safe`) inside `[x_min, x_max]`, and add `SpatialIndex::slide_down_exact` (8-step binary polish downward at fixed `ox`).
- [x] Refactor `SpatialIndex::candidate_y_levels` in `geom.rs` (`line 1470`) to prioritize `y_min`, `y_max`, and contact Y-levels from the rightmost 24 active-frontier obstacles before sampling buried interior Y-levels.
- [x] Split `instance_to_placement` (vertex synthesis only, zero `EdgeBvh::build`) from `instance_to_spatial_shape` in `crates/nesting-core/src/solver.rs`, and update `build_output_from_state` to use `instance_to_placement`.
- [x] Enforce strict cancellation & smooth deadline headroom in `solver.rs`:
  - Reserve `reserve_ms = (budget_ms / 12).clamp(15, 1_500)` capped at `HARD_SEARCH_CAP_MS = 110_000`.
  - Check `should_stop(deadline, cancel)` at `pose_idx` entry, every 4th `pocket_anchor`, every 4th `y_level`, inside `local_compact_bottleneck` inner step loops, and at the head of all `for &delta` loops.
- [x] Add `< 4 ms` single-thread **Phase-0 Guaranteed Seed** right after `preprocess_pieces`:
  - Pack 1 set sequentially (`AreaDesc`, trying `pose_limit = 2`, falling back to `pose_limit = 4` and `delta = 0.0` on narrow `L < W` sheets, `probe_pockets = false`).
  - Replicate `(m_x, m_y)` capped at `n_cap` ONLY when `locked.placements.is_empty() && locked.obstacles.is_empty()` (otherwise keep the valid 1-set seed directly).
  - Keep Phase-0 candidate ready in memory (promoting immediately if `rem_ms <= 60` or as guaranteed fallback if super-block/Stage 1 yields `0` sets, avoiding eager redundant full-sheet `roundtrip_12` burn during `250 ms` sweeps).
- [x] Unlock `pre_piece.fast_pose_count` by removing all `.min(4)` clamps at `solver.rs:769, 781, 927, 938, 1104`. Enrich `preprocess_pieces` with canonical `(start_rad, arc_len_rad)` wrap-around angle window support (fixing `solver.rs:219-231` and `allow_dtheta` at `solver.rs:1264` for `[357°, 3°]` / `[-3°, 3°]`), add min-height OBB, min-area OBB, longest straight polygon edge, and raw cardinal orientations sorted strictly as `(θ, θ + π)` pairs (storing explicit `opposite_pose_idx: Option<usize>` on `PoseTemplate`) ordered by low `W mod (aabb_h + G_SAFE)` column waste.
- [x] Introduce `enum PosePref { Any, Hint(usize), Commit(usize) }` in `find_best_placement_for_piece`: honor `PosePref::Commit(opposite_pose_idx)` on `ComplementaryPairs` odd copies (`0°/180°` interlocking) and 60% of Stage 2 pose mutations (falling back only if the committed pose cannot fit), score candidates by envelope-growth + gravity (`0.65 * max(cur_strip_x, rx) + 0.25 * rx + 0.10 * ox + 0.005 * oy`), and settle winning placements with `slide_down_exact` + leftward re-slide.
- [x] Upgrade `try_periodic_superblock_tiling`:
  - Fix `required_min_h` outer fold to `f64::max` (`max_piece(min_pose(aabb_h))`) and compute `required_min_w = max_piece(min_pose(aabb_w))` separately for the right tail strip gate.
  - Allocate `sb_ms = if search_ms <= 600 { (rem_ms * 3 / 5).min(rem_ms) } else { (rem_ms * 2 / 5).clamp(250, 900).min(rem_ms) }`, lowering super-block's sequential threshold (`solver.rs:998`) from `80 ms` to `35 ms`, testing `1–2` strategies (`ComplementaryPairs`, `AreaDesc`) when `sb_ms < 120 ms` and adding `HeightDesc` when `sb_ms >= 120 ms`.
  - Run lightweight `h_sub`-bounded 2D (`X` then `Y` within `[0, h_sub]`) compaction INSIDE `eval_block` before computing `(m_x, m_y)` so `(bx, by)` tightening directly enters candidate selection.
  - Seal ONLY the strictly filled interior rectangular subgrid (`0..full_cols - 1 × 0..m_y - 1`), inserting topmost row, rightmost full column, AND any partial last-column shapes as explicit static obstacles in `tail_index`, then pack extra complete sets into **BOTH** the top horizontal strip `[delta_sheet, L - delta_sheet] × [y_used + G_SAFE, W - delta_sheet]` (gated by `required_min_h`) and the right strip (gated by `required_min_w`).
- [x] Gate Stage 1 Rayon parallelism on remaining time (`rem_ms <= 55` -> 1–2 sequential strategies instead of 8 threads). Upgrade Stage 2 metaheuristic & compaction:
  - Maintain stateful `incumbent_seq` initialized from the best Stage 1 / Super-Block state + 1 target set with Metropolis SA cooling (`T = T0 * 0.90^epoch`).
  - For `n_best >= 6 && locked.missing_items.is_empty()` (lifting `cur_n_init < 50` cap to `200`), freeze the leftmost complete sets (all of whose `set_id`s are intact) as `insert_static_obstacle` entries inside a **Rayon `map_init` thread-local `SpatialIndex`** (reused across epochs via `rollback_to`, rebuilt only on `n_best` increment), allocate suffix `set_id`s strictly from `max(max_frozen_set_id, max_locked_set_id) + 1`, and merge frozen `PlacedInstance`s into `PackingState`.
  - Rewrite `local_compact_bottleneck` (operating ONLY on mutable suffix/unlocked instances, never frozen obstacles): cache `(local_v, local_bvh)` per `(inst, best_theta)` rebuilding ONLY when `best_theta != poses[pose_idx].theta` (deleting dead `let _ = cand;`); run Pass 1 left-to-right domino sweep + Pass 2 rightmost `(dx, dy, dtheta)` polish; clamp `dtheta` via shortest modular arc around canonical `(start_rad, arc_len_rad)` and update `inst_mut.ox / oy`; and apply a `g_safe_tight = 1.0005 mm` final squeeze when `l_used ∈ (L - delta, L * 1.02]`.
- [x] Scale initial Stage 2 `strip_cap` dynamically: `let init_cap = (1.0 + 1.5 / (n_best.max(1) as f64)).clamp(1.25, 2.25) * input.l + max_piece_w; let strip_cap = if best_strip_for_target.is_finite() { best_strip_for_target.min(init_cap) + max_piece_w } else { init_cap };`, and apply gap-adaptive plateau early exit ONLY when `best_strip_for_target.is_finite()` (`2` stalled epochs when overflow `> 10%`, `5` when `3%..10%`, `10` when `<= 3%`).
- [x] Automatically derive `extra_static_obstacles` from `input.forbidden_zones` and `angle_overrides` from `piece.allowed_angles_deg` inside `solve_with_seam` (preserving backward compatibility with `test_locked_obstacle_and_restricted_angle_seam`).
- [x] Add regression unit tests in `crates/nesting-core/src/solver.rs` covering: wrapped `[357.0, 3.0]` & `[-3.0, 3.0]` modular grainline compaction, narrow `L < W` sheet Phase-0 seeding, L-shaped top-band super-block completion recovering extra sets above `y_used`, public `InputSpec::forbidden_zones` + `PieceDef::allowed_angles_deg` solving via `solve_with_callback`, low-`n` (`n_best = 2`) Stage 2 SA progression, and tight `250 ms` deadline compliance (`complete_sets >= 1` and `elapsed_ms <= 350 ms`).

## Verification

```powershell
cargo test -p nesting-core --release
cargo run --release -p nesting-cli -- bench --dir data/ITHackathon/train --stride 20 --timeout-ms 250 --seed 42
```

**Expected Pass Criteria**:
- All `nesting-core` release tests pass with `0` warnings.
- Stratified 50-file `250 ms` sweep reports `invalid_count: 0`, `0` zero-set files, `max_ms <= 400 ms`, and mean utilization visibly improved over the `64.27%` baseline.

## Risk Assessment & Rollback

- **Risk**: Tighter `g_safe_tight = 1.0005 mm` or top-band tiling could emit borderline `< 1.0 - 1e-6 mm` clearances after 12-decimal rounding. **Mitigation**: Every promoted layout remains gated by `verify_candidate_roundtrip` (`roundtrip_12()` + `checker::validate_exact`), structurally guaranteeing `0%` invalid outputs.
- **Rollback**: Revert `crates/nesting-core/src/geom.rs` and `crates/nesting-core/src/solver.rs`.
