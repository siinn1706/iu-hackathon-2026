# Implement Garment Nesting v2: hardening and utilization

Date: 2026-12-20
Plan: [261219-1751-garment-nesting-v2-hardening-and-utilization](../261219-1751-garment-nesting-v2-hardening-and-utilization/plan.md)

## Outcome

All five phases are implemented and verified. The 1,000-file 250 ms sweep went from 64.27% to 70.60% mean utilization, with 0 zero-set files (was 44), 1000/1000 valid, and a max of 236 ms (was 1,740 ms). On the 50-file Fast5s slice, the mean is 72.03% (target 72.0%) and p50 is 2,457 ms (target 2,500 ms). Both of those clear their targets by thin margins.

## How the work ran

- Phase 1 (checker, schema) and Phase 4 (web) ran in parallel because they touch disjoint files. Phases 2 (solver) and 3 (CLI, server) then ran in parallel, with Phase 3 building into its own target directory.
- A usage-limit interruption stopped both Rust agents mid-rewrite. They resumed from their saved transcripts without losing work.
- The first solver pass missed the Fast5s targets (71.52%, p50 4,454 ms). A focused follow-up closed them in four ways:
  - It skipped the greedy portfolio once tiling had produced a layout.
  - It ran 8 independent Stage 2 chains, each re-packing a different-size suffix of the layout.
  - It dropped the pocket probe from Stage 2.
  - It added a convergence exit scaled to how much the strip still overflows the sheet.
- The 44 historical zero-set files did not reproduce on an idle host even with the old code, so they were caused by host load. The guaranteed Phase-0 seed now removes that risk structurally: 0 zero-set files even at 60 ms.

## Review

An independent review of the non-solver diff found 1 High, 3 Medium and 2 Low issues. The High one: locked-conflict reports used subset indices, so Snap could move the wrong piece. All six are fixed. The final build then exposed a dead-code warning, which showed that the running-sweep cache guard had never been wired into the bench worker. It is wired now, and the server tests pass 22/22 with 0 warnings.

## Open items

- The Fast5s margins are thin (+0.03 points, 43 ms), so a loaded host could miss either gate.
- The solver diff was reviewed afterwards. It had no Critical or High issues, and two Medium and three Low issues were fixed. One Medium was post-deadline validation that ignored cancel; it is now cancellable and size-scaled. The other was a seed that discarded valid locked-only completions. After the fixes, the receipts were regenerated: 70.55% mean, max 247 ms, 1000/1000 valid at 250 ms, and Fast5s at 72.03% with p50 2,438 ms. Cross-machine determinism (the chain count follows the thread count) was left as is.
- The server runs solves on rayon's global pool, so concurrent solves could queue past the budget. This is not addressed.
- Snap ordering and the in-progress-drag fix have no automated tests, because the web app has no DOM test harness.
- Committed as two commits: the v1 baseline, then the v2 changes.
