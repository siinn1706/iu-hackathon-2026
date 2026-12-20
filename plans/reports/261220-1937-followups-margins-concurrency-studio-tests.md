# Follow-ups: Fast5s margins, concurrent solves, Studio tests, dossier

## Outcome

The p50 margin of the Fast5s preset widened from 62 ms to about 330 ms. Concurrent solves on the server can no longer overlap. The Snap-order and drag-on-load fixes now have automated tests. A manual pass through the Studio found and fixed a redo bug that predates this work. The registration dossier is filled from the official template.

## Fast5s margins

- Cause: profiling showed Stage 2 almost always runs exactly one epoch. That epoch costs 0.5 to 2.7 s and is bounded by its slowest chain, the one that re-packs 10 sets. Compaction is about 1.4% of the cost.
- Change (`solver.rs`): a Stage 2 re-pack stops as soon as its strip passes `L * 1.01`. The envelope never shrinks while packing, and compaction recovered at most 0.0008 L in 432 measured chains (it never turned an overflowing strip into a fit). An aborted pack reports an annealing cost of its envelope plus the remaining area divided by the sheet height, and it is never promoted.
- Receipts (`docs/benchmark-report.md`): Fast5s 72.03% / p50 2,171 ms (was 72.03% / 2,438 ms). The 1,000-file 250 ms sweep gives 70.51% / max 248 ms, with 0 zero-set files and 1000/1000 valid.
- With 8 of 16 threads, the new code gives 72.00% / 2,033 ms, while the old code gives 72.08% / 2,738 ms. The utilization margin is still only one complete set (about +0.03 points) and moves by ±1 set with host conditions. More tiling time or longer convergence windows did not add sets.
- Side-by-side on a loaded host, both at normal priority: new 69.58%, old 69.46%, neither with zero-set files. Running the sweep under `ak host gate`'s low priority on a busy host produced 2 zero-set files and a 482 ms max with the new code. That is host starvation of the 250 ms budget, not a regression.

## Concurrent solves

The only remaining overlap was a cancelled job that outlives `start_new_job`'s 5 s wait. `AppState::solver_permit` (1 permit) is now held by the blocking thread of every solve and bench sweep. A new run that cannot obtain it within 2 s gets a 503 and releases the job slot. Test: `test_solve_and_bench_refused_while_solver_permit_is_held`.

## Studio

- The decision logic moved into `web/src/lib/editor-guards.ts` (flush-then-check gate, gesture document id) and `web/src/lib/undo-history.ts`, and both have tests.
- Redo bug: `handleUndo` and `handleRedo` read `latestStatesRef.current` inside state updaters. React can run those updaters after `restoreHistoryState` has replaced the ref, so redo restored the undone layout's predecessor. The snapshot is now captured before the setters run.
- Manual browser pass (local server, `web/dist`): auto-solve, nudge, a clearance Snap (moved 0.998 mm), the Snap-after-typed-edit gate, undo and redo, bounds Snap, a real mouse drag, a drag interrupted by a dataset load (no edit recorded), the benchmark tab and the compliance drawer.

## Checks

`cargo test -p nesting-core`: 39 passed. Server: 23 passed, 0 warnings. Web: typecheck clean, 70 tests passed, build ok.

## Unresolved

- `F:/tmp_bv_parts.txt` (empty) is still there. The agent's removal was blocked by a safety check, so it must be deleted by hand.
- The Fast5s utilization gate keeps a one-set margin.
- The dossier's Part A (team, leader, members) is left blank for the team to fill.
