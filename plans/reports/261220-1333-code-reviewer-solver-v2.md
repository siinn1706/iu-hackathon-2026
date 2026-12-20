# Code Review: Solver v2 (zero-starvation, Y-band contact, tiling, Stage 2 SA)

## Outcome

No Critical or High findings. Every layout that reaches `SolveOutcome`, and every `on_progress` emission, has passed `verify_candidate_roundtrip`. The only exceptions are the two empty-output fallbacks, which are re-validated by `validate_exact`. The new geometry (`x_span_in_y_band`, the contact anchors, both slide functions) is exact or conservative. Every position it returns is verified collision-free against the index, so overlaps are not left for the final checker to catch. The change is safe to commit. The two Medium items are worth a follow-up but neither can produce an invalid submission.

Tests were not re-run. The host watcher reported disk pressure "hold" during the review, so this review relies on code reading. The phase report states 38 + 4 tests pass with 0 warnings.

## Scope

- Files: `crates/nesting-core/src/solver.rs` (3,424 lines; the main path is around lines 1–2731) and `crates/nesting-core/src/geom.rs` (new functions at lines 569–685 and 1066–1855). `checker.rs` was read for contract constants.
- Design reference: `plans/reports/261220-0654-phase2-solver-zero-starvation.md`.

## What was verified (no finding)

- **Promotion gate.** `Incumbent::promote` (solver.rs:1957–1998) builds the output with the locked placements included, round-trips it, and validates it exactly before storing the result or calling `on_progress`. All producers go through it: the seed (2539, 2670, 2700), the super-block (2556), the n_cap=1 path (2578), Stage 1 (2658) and Stage 2 (2355). The final match (2704–2723) accepts only `rep.valid`. Otherwise it re-verifies the locked-only layout or emits an empty layout with a fresh `validate_exact` report. The immediate-cancel path (2510–2527) behaves the same way.
- **Forbidden zones.** Zones are added to `statics`, which feed `LockedContext::obstacles`. That makes them index obstacles at `G_SAFE = 1.005` (squeeze `1.0005`), against the checker's `MIN_GAP - EPS = 0.999999`. Paths that build an index without them (`eval_superblock_task`, `fill_tail_sets`, seed replication) are all gated on `locked.obstacles.is_empty()` (1676, 2544). The polygon/polygon and polygon/circle narrow phases include containment tests (geom.rs:825–834, 946), so a piece placed fully inside a zone is detected.
- **Angle windows.** The solver uses the checker's own `normalize_angle_windows`. `window_index_of` and `clamp_to_window` handle wrap-around windows such as `[357, 3]` and `[-3, 3]` along the shortest arc. Circles get `(0, TAU)` and skip micro-rotation (solver.rs:320, 1875). The checker also ignores windows for circles, and its `ANGLE_EPS_RAD = 1e-5` tolerance far exceeds 12-decimal round-trip drift.
- **Set ids.** Suffix ids start at `max(max_frozen + 1, locked.next_set_id)`, and incomplete locked-set ids are kept (2055–2080). Freezing is disabled while locked sets are incomplete (2032, 2217). Super-block ids start at 1 only on unlocked sheets, and tail ids continue from max+1 (1379).
- **Tiling soundness.** `grid_counts` keeps the last copy inside `delta + l_eff`. Copies are separated by at least `G_SAFE` between AABBs, and `aabb_w`/`aabb_h` are exact rotated extents. The tail seal rectangle (1349–1356) covers exactly the instances it skips (`right_x <= x1 && top_y <= y1`), and every other instance is inserted explicitly.
- **`x_span_in_y_band` (geom.rs:1071).** The polygon extremes come from in-band vertices plus edge crossings at the band limits, which is complete for a clipped region. The circle chord is correct, and a degenerate band (`y_lo == y_hi`) works. The `x_after = band_max_x + g` anchor is provably free of that obstacle: horizontal separation is at least g inside the band, and vertical separation exceeds g outside it.
- **Slides.** `slide_left_inner` returns only `x_min` after a free check, or a `hi` that was a verified-free probe. `slide_down_inner` behaves the same way. `skip_below` can skip a feasible anchor in front of a concave blocker. That costs search quality only, and it is documented as a heuristic.
- **Panics.** Production code has no `unwrap` except a safe pop in `rollback_to`. Sorting uses `total_cmp` throughout. Every `clamp` has min ≤ max, including `cell_range` (cols ≥ 1) and `candidate_y_levels`, where `y_max` was first raised to at least `y_min`. Empty pieces and quantity 0 are rejected by `validate_input_spec`. With `n_max = 0`, every stage is skipped and the solver returns an empty valid report. If the sheet is smaller than every piece, every placement attempt fails and the solver returns an empty layout.
- **Loops.** Every unbounded loop checks `should_stop`, which includes the cancel flag: `'targets`/epoch (2211, 2263), greedy (1138), tail (1380), and the per-piece and per-pose/level checks (785, 804, 819).

## Medium

### M1. Budget overshoot from verification after the deadline, and cancellation is not honored during validation

- **Where:** solver.rs:1975 (`verify_candidate_roundtrip` calls the non-cancellable `validate_exact`), 2355 (Stage 2 promote after the last epoch), 2698–2702 (trailing seed promote), and 2489 (`reserve_ms = (budget/12).clamp(15, 1500)`).
- **Scenario:** At `timeout_ms = 250`, the reserve is 20 ms. The last Stage 2 epoch ends at the deadline, and then `promote` serializes, round-trips and exactly validates the whole layout. The cost grows with placement count, up to `MAX_PLACEMENTS = 20,000`. The phase report measured a 263 ms maximum on a 250 ms budget. That passes the plan gate (≤ 400 ms) and the test (≤ 350 ms) but breaks the budget itself. A cancel arriving during that validation is ignored until it finishes.
- **Fix:** Call `validate_exact_cancellable(input, &rt, cancel)` inside `verify_candidate_roundtrip` and treat a truncated report as "not promoted". Also scale the reserve with the size of the incumbent, for example `reserve = max(budget/12, k * placements)`. Alternatively, skip Stage 2 promotions that only shorten the strip without adding a set once `remaining_ms == 0`.

### M2. The guaranteed seed discards a valid locked-set completion when no extra set fits

- **Where:** solver.rs:1649 (`target = locked.locked_set_count + 1`) and 1673 (`if state.complete_sets < target { continue; }`).
- **Scenario:** The user locks partial sets on a nearly full sheet. `pack_greedy_sets` completes the missing pieces, fails to add a new set, and returns a state with `complete_sets == locked_set_count`. The seed rejects that state and runs all three attempts, using up time, and finally returns `None`. On a short budget, Stage 1 may then find nothing before the deadline, and line 2675 returns `UncompletableLockedSets` even though a valid completion was found and thrown away. This is also the case where `target` can exceed `n_cap`.
- **Fix:** When `!locked.missing_items.is_empty()`, accept `state.complete_sets >= locked.locked_set_count`, so the completion is the seed. Keep the `+1` target only for unlocked sheets. Alternatively, keep the best partial state across the attempts and return it if no attempt reaches `target`.

## Low

- **L1. Dead branch and doc drift.** solver.rs:2602. Stage 1 runs only when `best.sets() == 0` (`!tiled`, 2588–2589), so `skip_full_greedy` (which needs `best.sets() >= 20`) can never be true. The phase report also says Stage 1 is capped at 35% of the remaining time once a layout exists, but no such cap exists in the code (`s1_deadline = deadline`, 2604). Remove the dead branch and correct the report.
- **L2. Stage 1 is skipped after an eager seed promotion on locked or obstacle sheets.** The comment at 2586 says Stage 1 still runs on those sheets. But `tiled = best.sets() > 0` is also true after the eager seed promotion (2537–2541, when ≤ 60 ms remain), so on short budgets with zones or locks Stage 1 is skipped and only Stage 2 runs. The impact is small given the time left. Gate on a "the super-block produced it" flag instead of `best.sets() > 0`.
- **L3. Results depend on the machine.** `num_workers = rayon::current_num_threads().clamp(2, 8)` (2206) changes the number of chains, which changes their suffix sizes and seeds. The same seed therefore gives different layouts on machines with different core counts. Outcomes also depend on wall-clock time through the convergence windows (2380) and deadline-truncated passes. If reproducibility matters for benchmarks or judging, fix the chain count at `STAGE2_SUFFIX_SETS.len()`, since `par_iter_mut` still schedules them across whatever threads exist.
- **L4. Stage 2 promotes only the single best chain result.** At 2340–2358, if the minimum-`l_used` candidate fails verification, other chains' fitting candidates from the same epoch are dropped, and an equivalent failure can recur in later epochs, each costing a full validation. This is rare because index and checker agree, but trying the next fitting candidate is cheap.
- **L5. Angle overrides replace the piece's own windows.** At 2467, a non-empty `angle_overrides[i]` replaces `allowed_angles_deg` instead of intersecting with it. A caller could then generate poses the checker rejects. The result would be lost layouts, not invalid output. The only current caller is a test, so either document the precedence or intersect the windows.

## Positive observations

- Splitting `instance_to_placement` from `instance_to_spatial_shape` (by `theta`) keeps micro-rotated instances consistent between output and index. Stage 2 never reuses `poses[pose_idx]` geometry for a rotated instance.
- The per-chain `SpatialIndex` with `rollback_to(base_len)` is clean. The incumbent replays the realized poses (`Hint(p.pose_idx)`).
- Tie-breaks are deterministic in every parallel reduction: worker or task index, with `total_cmp`.
- The exact anchor construction plus verified bracket polishing is a sound design: correctness never depends on how good the anchors are.

## Test gaps worth adding

- Locked partial sets on a sheet with room only for the completion (covers M2).
- Forbidden zones combined with locked placements, and a Stage 2 run where both frozen sets and locked sets are present.
- A large-placement layout near `MAX_PLACEMENTS` on a 250 ms budget, with an elapsed-time assertion (covers M1).

## Unresolved questions

- Is the 250 ms budget a hard external limit, or is the plan's 400 ms batch ceiling the real contract? This decides whether M1 is Medium or High.
- Should runs with the same seed be reproducible across machines (L3)?

Status: DONE
Summary: No path emits an unverified layout and the new geometry is sound; two Medium issues remain (post-deadline verification overshoot without cancellation, and the seed discarding locked-only completions), plus five Low items.

## Review fixes (2026-12-20)

All five requested items are fixed in `crates/nesting-core/src/solver.rs`; no other source file changed. L3 and L5 are left as documented. The 1000-file sweep at 250 ms stays at 0 invalid and 0 zero-set, with max 213 ms and mean 70.59%. Fast5s on 50 files holds at 72.03% mean and 2,462 ms p50.

| Item | Fix |
|---|---|
| M1 | `verify_candidate_roundtrip` now takes a cancel flag and calls `validate_exact_cancellable`. A `truncated` report counts as a rejection, so a cancelled validation never promotes. `Incumbent` passes the solver's cancel flag. The two fallbacks that build the returned answer (immediate cancel, locked-only) still validate to completion, because their result is what gets returned. The reserve is now `max(budget/12 clamped to [15, 1500], min(size_reserve, budget/2))`. Here `size_reserve` is 1.0 us per vertex × vertices per set × (n_cap + locked sets) × 1.25 + 2 ms. Stage 2 also ends each target's epochs early by the verification estimate for an (n+1)-set layout, using the slowest per-vertex rate measured on earlier promotions. |
| M2 | `phase_zero_seed` accepts `complete_sets >= locked_set_count` when locked sets are incomplete; unlocked sheets keep the `+1` target. New test `test_seed_accepts_locked_only_completion_when_no_extra_set_fits` fails on the old condition and passes now. It calls the seed directly with `n_cap = 1` and also runs a 60 ms solve. |
| L1 | Removed `skip_full_greedy`, its wrapper block and the redundant `s1_deadline` alias. The phase report's "Stage 1 capped at 35%" line is corrected. |
| L2 | The Stage 1 skip uses a `tiled_layout` flag set only when the super-block promotion succeeds. An eager seed promotion no longer skips Stage 1 on locked or obstacle sheets. Stage 1 still stops at the deadline. |
| L4 | Each Stage 2 epoch sorts its fitting chain results by `(l_used, worker)` and tries to promote them in order until one verifies or the deadline/cancel hits. Plateau tracking still uses the epoch's shortest result. |

Test isolation. Full-suite runs exposed wall-clock flakiness in `test_tight_250ms_deadline_compliance` (396–442 ms) and, under two concurrent test processes, `test_high_n_periodic_superblock_tiling` (535 ms against a 500 ms assertion). Tracing showed the overshoot inside a single Stage 2 `par_iter_mut`. The epoch started with 40 ms left and the join returned about 200 ms late, because the solver's tasks were queued behind other tests' work in the shared global rayon pool. Run on its own, the high-n case finishes in about 193 ms through the CLI. Both tests now solve in a dedicated thread pool via the `solve_in_dedicated_pool` helper, and the assertions are unchanged. The CLI bench runs files sequentially and is not affected. A server that runs several solves at once on the global pool would show the same queueing.

### Verification

- `ak host gate -- cargo test --workspace --release`: 39 core tests (38 + 1 new) and 4 CLI tests passed in 6 consecutive full-workspace runs after the final edit. `cargo build --workspace --release --all-targets` reports 0 warnings.
- 1000 files, `--timeout-ms 250 --seed 42`:

  | Metric | Value |
  |---|---|
  | Valid | 1000 |
  | Invalid | 0 |
  | Zero-set files | 0 |
  | Mean utilization | 70.59% |
  | Median utilization | 70.39% |
  | p50 | 192 ms |
  | p95 | 205 ms |
  | Max | 213 ms |

  Before these fixes the run gave 70.56% mean, 224 ms p50 and 263 ms max. Against that run, 12 files gained a set and 14 lost one. Max now stays below the 250 ms solver budget.
- 50 files Fast5s, `--stride 20 --preset fast`:

  | Metric | Value |
  |---|---|
  | Mean utilization | 72.03% |
  | Median utilization | 71.63% |
  | p50 | 2,462 ms |
  | p95 | 3,664 ms |
  | Max | 4,429 ms |
  | Invalid | 0 |

  Before: 72.03% mean, 2,442 ms p50. Both gates (mean ≥ 72.0%, p50 ≤ 2,500 ms) hold, but the margins are thin: 0.03 pp and 38 ms.

