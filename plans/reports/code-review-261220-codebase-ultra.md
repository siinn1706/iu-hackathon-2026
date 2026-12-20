# Codebase Review & Improvement Audit (`ak-code-review codebase --ultra`)

- **Date**: 2026-12-20
- **Workspace**: `F:\Nam\UIT\IU Hackathon 2026` (`branch: main`)
- **Inspected Scope**: Full repository — `Cargo.toml`, `crates/nesting-core`, `crates/nesting-cli`, `crates/nesting-server`, `web/`, `scripts/`, `README.md`, `docs/benchmark-report.md`, and `docs/bench-1000.json`.
- **Execution Mode**: Same-tier best-of-5 `--ultra` verifier pass on the runtime's strongest available model (5 independent read-only reviewers + Kongming rubric & evidence-backed union finalizer; not asymmetric model-tier verification).
- **Accepted Product Decisions Preserved**:
  1. Single mathematical checker authority in pure Rust (`nesting-core::checker` via `POST /api/validate`; no duplicate TypeScript checker).
  2. Root Cargo workspace (`crates/nesting-core`, `crates/nesting-cli`) excludes `crates/nesting-server`, keeping `nesting-cli` and root `Cargo.lock` free of network crates and C/C++ FFI.
  3. Localhost-only React 19 + TypeScript + Tailwind CSS v4 CAD Studio (`127.0.0.1:3001`).
  4. Scope mode: `HOLD SCOPE` (`--yagni` was not passed).

---

## Executive Outcome

- **Stage 1 (Spec Compliance)**: **PASS (`8/8` requirements met, `0` MISSING, `0` unjustified EXTRA)** against [`plans/261219-1412-garment-nesting-studio/plan.md`](file:///F:/Nam/UIT/IU%20Hackathon%202026/plans/261219-1412-garment-nesting-studio/plan.md) and official IT Hackathon 2026 rules.
- **Stage 2 (`--ultra` Best-of-5 Deduplicated Union)**: `85` candidate items evaluated across 5 independent read-only reviewers -> **`30` unique source-verified union findings** (`21` Part A defects/risks: `5` Critical, `7` High, `8` Medium, `1` Low; `9` Part B high-leverage algorithmic/UX upgrades: `5` High, `4` Medium), including **`6` single-candidate-only discoveries** (`U-A1`, `U-A6`, `U-A9`, `U-A13`, `U-A17`, `U-B6`) — every reviewer caught at least one confirmed defect or improvement missed by the other four.
- **Top Impact Findings**:
  1. **Unconditional Checker Panic (`U-A1`)**: Oversized circles (`2 * r > L` or `W`) panic in `f64::clamp` inside `checker::validate_internal` (crashing `nesting-cli check`, `POST /api/validate`, and synchronously on Tokio in `POST /api/solve`).
  2. **Mirror-Reflection CW Sliver Loophole (`U-A2`)**: `procrustes_rigid_fit_so2` omits `signed_area(q) > 0.0` / `det(H) > 0.0`, accepting reflected thin CW polygons within `EPS = 1e-6 mm`.
  3. **44/1,000 Zero-Set Collapses & `1,740 ms` Overrun (`U-A3`, `U-A4`)**: Inverted `min_piece_h` fold, `80%` upfront super-block sub-budget, static `search_ms <= 80` Stage 1 gate, unchecked inner collision/compaction loops, and throwaway `EdgeBvh::build` allocations in `build_output_from_state` drag 1,000-file mean utilization down to `64.27%` (median `67.15%`).
  4. **Massive Reclaimable Fabric Band (`U-B1`..`U-B5`)**: Periodic super-block tiling leaves the entire `[0, l_used] x [y_used + G_SAFE, W]` top horizontal band untouched, Stage 2 resets `base_seq` on every epoch (memoryless random shooting), `find_best_placement_for_piece` overrides `ComplementaryPairs` & SA pose hints, and `.min(4)` dead-codes authored cardinal orientations (`fast_pose_count = 6`).
  5. **Frontend Crash, Validation Lockup & Server SSE Resilience (`U-A5`, `U-A7`, `U-A8`, `U-A11`, `U-A12`, `U-A13`)**: Unvalidated uploaded JSON tuples crash React render, unedited `PieceInspector` `onBlur` truncates coordinates to `.toFixed(2)`, failed `/api/validate` locks the UI in `"Validating..."`, `host_allowlist_middleware` fails open when `Host` is absent, and stalled SSE clients can wedge `tx.blocking_send` / `tx_worker.send().await` before `finish_job`.

---

## Stage 1 — Spec Compliance Review

| # | Requirement | Status | Evidence |
|---|---|---|---|
| 1 | Exact IEEE-754 Vector Checker (`ε = 1e-6 mm`, `g = 1.0 mm`, `SO(2)` `det = +1`, bounds, complete sets, analytical circle & concave polygon) | PASS | [`checker.rs:89-676`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/checker.rs#L89-L676), [`geom.rs:413-965`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/geom.rs#L413-L965) |
| 2 | 12-Decimal Coordinate Serialization (`serde_json` `raw_value`, `-0.0` normalization, post-roundtrip `validate_exact` gate) | PASS | [`model.rs:146-219`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/model.rs#L146-L219), [`solver.rs:1451-1460`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L1451-L1460), [`rigid.ts:40-57`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/lib/rigid.ts#L40-L57) |
| 3 | Zero-Network Offline CLI (`solve`, `check`, `validate-dataset`, `bench`, zero network crates in root `Cargo.lock`) | PASS | [`Cargo.toml:7-9`](file:///F:/Nam/UIT/IU%20Hackathon%202026/Cargo.toml#L7-L9), [`main.rs:1-531`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-cli/src/main.rs#L1-L531) |
| 4 | Anytime Multi-Set Solver (`<= 115s` cap, early exit, Periodic Super-Block Tiling, parallel portfolio, LNS/SA + compaction, HITL locks, Điều 9 seam) | PASS | [`solver.rs:1-2262`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L1-L2262) *(timeout/utilization defects escalated to Stage 2)* |
| 5 | Loopback Streaming HTTP/SSE Server (`127.0.0.1:3001`, API routes, Host/CORS/CSRF, `10 MB` cap, `SseCancelOnDrop`, HTTP `422` pre-flight) | PASS | [`state.rs:1-195`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-server/src/state.rs#L1-L195), [`routes.rs:1-1125`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-server/src/routes.rs#L1-L1125) |
| 6 | Interactive Web CAD Studio (`+Y`-up <-> SVG `W - y`, zoom/pan, drag, `0°..360°` CCW handle, shortcuts, lock, HITL compaction, witness overlays) | PASS | [`App.tsx`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/App.tsx), [`CadCanvas.tsx`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/CadCanvas.tsx), [`PieceInspector.tsx`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/PieceInspector.tsx) |
| 7 | 1,000-File Batch Benchmark & Analytics (SVG histogram/scatter, sortable table, CSV export, `Open in CAD`, `docs/bench-1000.json`) | PASS | [`BenchmarkView.tsx:1-659`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/BenchmarkView.tsx#L1-L659), [`bench-1000.json`](file:///F:/Nam/UIT/IU%20Hackathon%202026/docs/bench-1000.json) |
| 8 | Responsible AI & Compliance Drawer (Điều 10.3, 11, 15, 22), OSS inventory, `README.md`, and Sections B3/B5 report | PASS | [`ComplianceDrawer.tsx:1-392`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/ComplianceDrawer.tsx#L1-L392), [`benchmark-report.md`](file:///F:/Nam/UIT/IU%20Hackathon%202026/docs/benchmark-report.md), [`README.md`](file:///F:/Nam/UIT/IU%20Hackathon%202026/README.md) |

---

## Stage 2 — Kongming Verifier Rubric & Candidate Ranking Appendix

All five independent read-only candidate reviews (`85` proposed items total) were anonymized and shuffled (`Candidate A..E`) before judging by Kongming against 5 concrete criteria (1–20 each).

| Rank | Anonymized ID | Original Reviewer Slot | R1: Evidence (1–20) | R2: Core/Timeout (1–20) | R3: Algo/Util (1–20) | R4: Server/Sec (1–20) | R5: Web/Tooling (1–20) | Total (/100) |
|---:|---|---|---:|---:|---:|---:|---:|---:|
| **#1** | **Candidate A** | Reviewer Slot 4 | 19 | 19 | 18 | 18 | 19 | **93** |
| **#2** | **Candidate C** | Reviewer Slot 5 | 18 | 18 | 19 | 19 | 18 | **92** |
| **#3** | **Candidate B** | Reviewer Slot 1 | 19 | 18 | 19 | 17 | 17 | **90** |
| **#4** | **Candidate E** | Reviewer Slot 3 | 19 | 17 | 19 | 18 | 17 | **90** |
| **#5** | **Candidate D** | Reviewer Slot 2 | 19 | 17 | 18 | 16 | 18 | **88** |

### Dropped or Reclassified Sub-Claims
Zero whole candidate items (`0/85`) were hallucinated or reversed accepted decisions; two narrow sub-claims inside **Candidate C (`A10`)** were refined against live code:
1. **Dropped (`C.A10` `NaN` via JSON)**: `serde_json::from_str::<InputSpec>` already rejects `NaN`/`Infinity` tokens; however, valid finite extremes (`1e200 * 1e200 = +Infinity`, or negative `L`) DO overflow `spec.l * spec.w` at [`nesting-cli/src/main.rs:391`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-cli/src/main.rs#L391) and break `serde_json::to_string(&summary)` (`U-A19` kept).
2. **Reclassified (`C.A10` non-contiguous `set_id`)**: [`checker.rs:378-399`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/checker.rs#L378-L399) intentionally accepts any distinct `set_id >= 1` (tested by HITL `set_id = 2, 3`). Reclassified into Part B (`U-B9`) as optional export-time `1..=n` renumbering for external judge compatibility.

---

## Checklist Overlay Summary (`base.md`, `api.md`, `web-app.md`)

- **Pass 1 (Blocking — Security, Concurrency, Input Validation, Crash Safety)**:
  - **Input Validation & Crash**: `U-A1` (Rust `f64::clamp` panic), `U-A5` (React JSON tuple/quantity crash & freeze), `U-A12` (uncapped synchronous `validate_locked_placements` on Tokio).
  - **Security Boundaries**: `U-A11` (fail-open missing `Host`, duplicate `Host` headers, trailing IPv6 `]` suffix, static `:3001` CORS vs `NESTING_PORT`).
  - **Race Conditions & Concurrency**: `U-A8` (validation deadlock & SSE/validate clobber), `U-A12` (SSE `tx.blocking_send` / `send().await` stall blocking `finish_job`, non-atomic bench cache wipe/write), `U-A13` (discrete `pointerdown` before `blur`), `U-A14` (unaborted async fetches, stale bench cache, lost pre-solve undo, tab-unmount sweep kill).
  - **XSS / CSRF**: No `innerHTML` / `dangerouslySetInnerHTML` XSS found; `X-Nesting-Studio: 1` POST CSRF guard confirmed intact.
- **Pass 2 (Informational — Correctness Edge Cases, Performance, Accessibility, Tooling)**:
  - **Geometry & Timeout Correctness**: `U-A2`, `U-A3`, `U-A4`, `U-A6`, `U-A9`, `U-A10`, `U-A15`, `U-A16`, `U-A17`, `U-A18`.
  - **Observability, CLI & Scripts**: `U-A12` (silent `api_bench` file drops), `U-A19` (unchecked CSV `writeln!`, overflow `WA`, `is_file()`), `U-A20` (SPDX `AND`/`OR` precedence, Cargo dev-dep scope, `.exe` portability).
  - **Accessibility & UX**: `U-A21` (`ComplianceDrawer` dialog ARIA/`Escape` conflict, `BenchmarkView` keyboard sort & even-`n` median, `SolverPanel` label binding, reduced-motion CSS).

---

## Validated Union — Part A: Confirmed Bugs, Edge-Case Defects & Concurrency/Security Risks (`21` Items)

### `U-A1` `[Critical]` `[Checker Crash]` — Unconditional `f64::clamp` Panic (`min > max`) When Circle Diameter Exceeds Sheet `L` or `W`
- **Supporting Candidates**: `[B]` *(single-candidate-only)* | **Target Phase**: Phase 1
- **Evidence**: [`checker.rs:19-33`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/checker.rs#L19-L33), [`checker.rs:68-78`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/checker.rs#L68-L78), [`checker.rs:536-565`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/checker.rs#L536-L565), [`routes.rs:201,221`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-server/src/routes.rs#L201-L221)
- **Root Cause**: `validate_input_spec` accepts `L = 500, W = 80, radius = 50`, but `validate_internal` executes `center[1].clamp(r, (input.w - r).max(0.0))` (`clamp(50.0, 30.0)`), panicking unconditionally in CLI, `/api/validate`, and `/api/solve`.
- **Fix**: Replace with `if 2.0 * r <= dim { coord.clamp(r, dim - r) } else { 0.5 * dim }` and add a regression unit test.

### `U-A2` `[Critical]` `[Checker Soundness]` — `procrustes_rigid_fit_so2` Accepts Mirror-Reflected (`det = -1`, CW) Thin Polygons Within `EPS = 1e-6 mm`
- **Supporting Candidates**: `[A, C]` | **Target Phase**: Phase 1 & Phase 4
- **Evidence**: [`checker.rs:90-141`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/checker.rs#L90-L141), [`checker.rs:417-488`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/checker.rs#L417-L488), [`geom.rs:288-353`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/geom.rs#L288-L353), [`rigid.ts:87-115`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/lib/rigid.ts#L87-L115)
- **Root Cause**: Wide thin CCW polygons (`signed_area(P) > 1e-6`, altitude `~1e-6 mm`) reflected across their long axis have `signed_area(Q) < 0` (`det = -1`) yet produce `r >> 1e-15` and `max_residual <= 1e-6`, bypassing `SO(2)` rejection.
- **Fix**: Reject `signed_area(q) <= 0.0` and `det(H) <= 0.0` in `procrustes_rigid_fit_so2` and `signedArea2D(q) <= 0` in `extractRigidPose`.

### `U-A3` `[Critical]` `[Solver Reliability]` — Solver Starvation & Zero-Set Collapse (`44/1,000` Official Files Yield `0` Sets)
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 2
- **Evidence**: [`solver.rs:768-829`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L768-L829), [`solver.rs:856-866`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L856-L866), [`solver.rs:1563-1590`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L1563-L1590), [`solver.rs:1649-1677`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L1649-L1677), [`benchmark-report.md:51-57`](file:///F:/Nam/UIT/IU%20Hackathon%202026/docs/benchmark-report.md#L51-L57)
- **Root Cause**: `try_periodic_superblock_tiling` folds `min_piece_h` with outer `f64::min` instead of `f64::max` (`max_piece(min_pose(aabb_h))`) spawning infeasible row subdivisions, consumes `80%` (`180 ms` of `225 ms`) of short budgets across an unguarded `for &delta` loop, and Stage 1 checks static `search_ms <= 80` instead of remaining time before spawning 8 contending Rayon threads that abort mid-Set-1.
- **Fix**: Add a `< 3 ms` Phase-0 single-thread guaranteed 1-set seed, fix `required_min_h` outer fold to `f64::max`, cap `sb_ms <= 40%` of remaining budget, check `should_stop` on `delta` loops, and gate Stage 1 parallelism on remaining deadline time.

### `U-A4` `[Critical]` `[Timeout Discipline]` — Multi-Second Deadline Overruns (`1,740 ms` on `250 ms`; `5,003 ms` on `5,000 ms`)
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 2 & Phase 3
- **Evidence**: [`solver.rs:22`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L22), [`solver.rs:413-443`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L413-L443), [`solver.rs:536-619`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L536-L619), [`solver.rs:1318-1456`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L1318-L1456), [`solver.rs:1485-1490`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L1485-L1490), [`geom.rs:1246-1334`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/geom.rs#L1246-L1334), [`main.rs:133-182`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-cli/src/main.rs#L133-L182)
- **Root Cause**: Unchecked pose/pocket/compaction inner loops, `O(N)` `slide_left_exact` scans, throwaway `EdgeBvh::build` inside `build_output_from_state`, fixed `25 ms` post-search slack, and CLI I/O excluded from the budget timer.
- **Fix**: Check `should_stop` inside pose, pocket, Y-level, and compaction loops; separate `instance_to_placement` from `SpatialShape` construction; reserve adaptive post-search headroom; and start wall-clock timing at CLI entry.

### `U-A5` `[Critical]` `[Frontend Crash]` — White-Screen Render Crash / Tab Freeze on Malformed JSON Uploads
- **Supporting Candidates**: `[A, B, C, D]` | **Target Phase**: Phase 4
- **Evidence**: [`App.tsx:504-569`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/App.tsx#L504-L569), [`rigid.ts:87-94,194-206,293`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/lib/rigid.ts#L87-L94), [`CadCanvas.tsx:547,577-585`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/CadCanvas.tsx#L577-L585), [`PieceInspector.tsx:419`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/PieceInspector.tsx#L419)
- **Root Cause**: Upload handlers validate only outer arrays, allowing `[null]` tuples to crash `polygonToSvgPoints` / `signedArea2D` and unbounded `quantity: 1e9` to freeze `createNewCompleteSet` (with no `ErrorBoundary`).
- **Fix**: Validate finite `[number, number]` tuples, strict `vertices` vs `radius`/`center` XOR, integer `L, W, radius, quantity, set_id` bounds, and wrap `<App />` in `ErrorBoundary.tsx`.

### `U-A6` `[High]` `[Geometry Exactness]` — `segments_intersect_witness` Dimensional `scale.max(1.0)` Floor & Unscaled `t, u` Tolerance
- **Supporting Candidates**: `[A]` *(single-candidate-only)* | **Target Phase**: Phase 1
- **Evidence**: [`geom.rs:206-244`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/geom.rs#L206-L244), [`geom.rs:302-344`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/geom.rs#L302-L344)
- **Root Cause**: `scale.max(1.0)` skips perpendicular crossing segments `< 1e-6 mm` (permitted by `is_simple_polygon` down to `1e-9 mm`), while unscaled `(-1e-12..=1.0+1e-12)` false-triggers up to `1e-5 mm` on `10^7 mm` segments.
- **Fix**: Use `scale > 1e-30 && rxs.abs() > 1e-12 * scale` and strict `(0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)` (leaving Euclidean `<= 1e-12 mm` touches to `point_on_segment`).

### `U-A7` `[High]` `[CAD Precision]` — `PieceInspector` `.toFixed(2)` Truncates Unedited Poses on `onBlur`
- **Supporting Candidates**: `[A, E]` | **Target Phase**: Phase 4
- **Evidence**: [`PieceInspector.tsx:72-104`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/PieceInspector.tsx#L72-L104), [`PieceInspector.tsx:215-260`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/PieceInspector.tsx#L215-L260)
- **Root Cause**: Focusing/blurring without editing compares `.toFixed(2)` strings against `< 1e-6` float64 poses, shifting vertices up to `0.044 mm`, breaking `1.005 mm` / `0.002 mm` margins, and logging phantom `"Human"` audit events.
- **Fix**: Track per-field dirty flags (`cx`, `cy`, `deg`), display `.toFixed(4)`, and only overwrite edited axes on commit.

### `U-A8` `[High]` `[Frontend Async Race]` — Rejected `/api/validate` & Uncancelled Timers Lock Studio in `"Validating..."` or Clobber SSE Reports
- **Supporting Candidates**: `[B, C, D, E]` | **Target Phase**: Phase 4
- **Evidence**: [`App.tsx:121-158,189-319,725`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/App.tsx#L121-L158), [`ViolationList.tsx:34-38`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/ViolationList.tsx#L34-L38)
- **Root Cause**: Failed `validateLayout` never advances `validatedRevision` (permanently trapping `isValidating = true`), and starting a solve or switching docs never clears `throttleTimerRef` or aborts/bumps `validateSeqRef`.
- **Fix**: Introduce `cancelPendingValidation()` across solve/load/undo/unmount transitions and track explicit `validationError` while settling `validatedRevision`.

### `U-A9` `[High]` `[Solver Search]` — Hardcoded `.min(4)` Dead-Codes Authored Cardinal Orientations (`fast_pose_count = 6`)
- **Supporting Candidates**: `[D]` *(single-candidate-only)* | **Target Phase**: Phase 2
- **Evidence**: [`solver.rs:234-260`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L234-L260), [`solver.rs:782,793,922,932,1066`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L782-L793)
- **Root Cause**: `preprocess_pieces` populates `fast_pose_count = 6` with raw cardinal `[0, π]` orientations after OBB angles, but all Stage 1 and Super-Block call sites clamp `.min(4)`.
- **Fix**: Pass full `pre_piece.fast_pose_count` without `.min(4)`.

### `U-A10` `[High]` `[Solver Compaction]` — Broken `0 / 2π` Grainline Clamping, 40% Dead Vertical Moves, Triple `EdgeBvh::build`, and Stale `ox / oy`
- **Supporting Candidates**: `[A, B, C, D]` *(also in `E.B5`/`E.B6`)* | **Target Phase**: Phase 2
- **Evidence**: [`solver.rs:133,274-293,1337-1450`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L1337-L1450)
- **Root Cause**: Linear `.clamp(iv_lo, iv_hi)` breaks on `0° ± δ` windows wrapped to `~6.23 rad`; `(0.0, ±step)` probes can never reduce `aabb.max_x`; lines `1369-1392` rebuild `EdgeBvh` 3× per translation (including dead `let _ = cand;`); and `inst_mut.ox / oy` are never updated.
- **Fix**: Clamp angles via shortest modular arc on $S^1$, reuse one local `EdgeBvh` across translations, separate downward settle from strict `right_x` decrease, and update `inst_mut.ox / oy`.

### `U-A11` `[High]` `[Server Security]` — Fail-Open `host_allowlist_middleware` (Missing/Duplicate `Host` & IPv6 Suffix) and Static `:3001` CORS Breaking `NESTING_PORT`
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 3
- **Evidence**: [`routes.rs:128-150,577-591`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-server/src/routes.rs#L128-L150), [`main.rs:14-20`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-server/src/main.rs#L14-L20)
- **Root Cause**: Missing `Host` passes middleware unchecked, duplicate `Host` headers are not rejected, `[::1].evil.com` passes `split(']').next()`, and CORS hardcodes `:3001`.
- **Fix**: Fail closed on missing or `> 1` `Host` headers, validate exact loopback host + optional `:u16` port, and build `CorsLayer` dynamically from bound `port`.

### `U-A12` `[High]` `[Server Concurrency]` — SSE `tx.blocking_send` / `send().await` Stalls, Sync `validate_locked_placements` & `std::fs` on Tokio, Cache Wipe Race & Silent `api_bench` File Drops
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 3
- **Evidence**: [`routes.rs:171,220-239,298-346,403-520`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-server/src/routes.rs#L220-L239), [`state.rs:58-90,116-160`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-server/src/state.rs#L58-L90)
- **Root Cause**: Full SSE channels block `tx.blocking_send` / `tx_worker.send().await` before `finish_job`; `api_solve` runs uncapped `validate_locked_placements` and `api_bench` runs `std::fs::remove_dir_all` synchronously on Tokio workers; non-atomic `fs::write` races cache reads; and `Err(_) => continue` drops invalid files in `api_bench`.
- **Fix**: Offload `validate_locked_placements` (`<= 5,000`) and filesystem ops to `spawn_blocking`, guarantee `finish_job` before bounded terminal SSE flush (removing `tx.blocking_send`), write cache atomically (`.tmp` + `rename`) with safe per-job cleanup, and record `valid: false` records in `api_bench`.

### `U-A13` `[Medium]` `[CAD Event Race]` — Canvas `pointerdown` Fires Before Inspector `<input>` `blur`, Discarding Typed Edits
- **Supporting Candidates**: `[C]` *(single-candidate-only)* | **Target Phase**: Phase 4
- **Evidence**: [`PieceInspector.tsx:72-104`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/PieceInspector.tsx#L72-L104), [`CadCanvas.tsx:187-218`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/CadCanvas.tsx#L187-L218)
- **Root Cause**: Clicking the canvas after typing a coordinate updates `selectedInstanceId` synchronously on `pointerdown` before `<input>` `blur` commits, dropping the edit.
- **Fix**: Capture `{ instanceId, basePose }` in `editingTargetRef` on input focus/change so `onBlur` commits to the original piece.

### `U-A14` `[Medium]` `[Frontend Lifecycle]` — Unaborted Async Fetches, Stale `last_bench_job_id` Cache, Lost Pre-Solve Undo, `<BenchmarkView />` Unmount Kill, Silent Lock Wipe, Single-Vertex `matchesLocked` & Unchecked `stopSolve`
- **Supporting Candidates**: `[A, B, C, E]` | **Target Phase**: Phase 4
- **Evidence**: [`App.tsx:214-328,571-647,793-800,833`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/App.tsx#L214-L328), [`BenchmarkView.tsx:52-142`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/BenchmarkView.tsx#L52-L142), [`api.ts:242-287`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/lib/api.ts#L242-L287), [`rigid.ts:183-195`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/lib/rigid.ts#L183-L195)
- **Root Cause**: Missing `AbortController`/`inputDocIdRef` guards, unconditional `/api/bench/result/:name` fetch on preset/imported rows, Undo pushed only in `onComplete`, conditional `<BenchmarkView />` unmount killing active sweeps, unconfirmed lock clear, single-vertex lock matching, and ignored `{ stopped: false }`.
- **Fix**: Guard async loads, track benchmark `sourceKind`/`jobId`, push Undo on first `onProgress`, keep `<BenchmarkView />` mounted via CSS `hidden`, confirm lock clear, match all vertices, and abort on `!res.ok || !stopped`.

### `U-A15` `[Medium]` `[CAD Staging]` — `createNewCompleteSet` ("+ Add Set") Stages Asymmetric Polygons Out-of-Bounds
- **Supporting Candidates**: `[A, C, D, E]` | **Target Phase**: Phase 4
- **Evidence**: [`rigid.ts:140-147,264-322`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/lib/rigid.ts#L264-L322)
- **Root Cause**: Clamps `(cx, cy)` by half-AABB instead of vertex-centroid `pBar` offsets, and inverts clamp when `w + 4 > L`.
- **Fix**: Offset and clamp using `[pBar[0] - minX, maxX - pBar[0]]` and `[pBar[1] - minY, maxY - pBar[1]]`.

### `U-A16` `[Medium]` `[CAD Canvas]` — Anisotropic Pan Drift, Spacebar Button Activation & Blur Stickiness, Missing `onPointerCancel`/`touch-none` & Passive `onWheel`
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 4
- **Evidence**: [`CadCanvas.tsx:132-176,251-262,315-327,399-415`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/CadCanvas.tsx#L132-L176)
- **Root Cause**: Pan scales X/Y independently against `xMidYMid meet`; `Space` triggers focused sidebar buttons and sticks on `blur`; missing `onPointerCancel`/`touch-none`; and passive React `onWheel` rejects `preventDefault()`.
- **Fix**: Compute pan deltas with `getScreenCTM().inverse()`, guard `Space` + `blur` reset, wire `onPointerCancel`/`touch-none`, and register `{ passive: false }` native `wheel` listener.

### `U-A17` `[Medium]` `[Checker Witness]` — `RigidFitError` Witness Hardcoded to `vertex[0]` Instead of `worst_idx`
- **Supporting Candidates**: `[E]` *(single-candidate-only)* | **Target Phase**: Phase 1
- **Evidence**: [`checker.rs:128-141,441-443`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/checker.rs#L128-L141)
- **Root Cause**: Residual loop never records `worst_idx`, so `witness_a/b` point to `vertex[0]`.
- **Fix**: Add `procrustes_rigid_fit_so2_with_witness` returning `worst_idx` while keeping `procrustes_rigid_fit_so2` 4-tuple signature intact.

### `U-A18` `[Medium]` `[Checker Telemetry]` — `min_clearance_mm` Returns `None` Whenever True Minimum Gap Is `>= 1.05 mm`
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 1
- **Evidence**: [`checker.rs:647-648,700-704`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/checker.rs#L647-L648), [`ViolationList.tsx:46-47`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/ViolationList.tsx#L46-L47)
- **Root Cause**: `query_cutoff = 1.05 mm` leaves `min_clearance_mm: None` on valid layouts with `>= 1.05 mm` clearance.
- **Fix**: When `min_clearance.is_none() && items.len() >= 2`, run an AABB-pruned nearest-pair pass (`< 0.5 ms`).

### `U-A19` `[Medium]` `[CLI Robustness]` — Unchecked CSV `writeln!`, Overflowing `spec.l * spec.w` Summary Crash, `0.0` Parse `WA` Skew & Missing `is_file()`
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 3
- **Evidence**: [`nesting-cli/src/main.rs:244-251,303-310,342-396,445-486`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-cli/src/main.rs#L342-L396), [`state.rs:117-143`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-server/src/state.rs#L117-L143)
- **Root Cause**: Ignored CSV write errors, `+Infinity`/negative `spec.l * spec.w` poisoning JSON serialization, `0.0` `WA` on parse errors, and directory entries not filtered by `is_file()`.
- **Fix**: Propagate buffered CSV errors, clamp invalid `wasted_area_mm2` safely, and check `file_type().is_ok_and(|ft| ft.is_file())`.

### `U-A20` `[Medium]` `[Compliance Scripts]` — Inverted SPDX `AND`/`OR` Precedence, Cargo Dev-Deps Marked `"runtime"`, Copyleft Regex Gap, Hardcoded `.exe` & Unstable Tie Sort
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 5
- **Evidence**: [`generate-oss-notices.ps1:38-68,115-138`](file:///F:/Nam/UIT/IU%20Hackathon%202026/scripts/generate-oss-notices.ps1#L38-L68), [`ComplianceDrawer.test.ts:15`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/ComplianceDrawer.test.ts#L15), [`export-b3-b5-report.ps1:21,43-45`](file:///F:/Nam/UIT/IU%20Hackathon%202026/scripts/export-b3-b5-report.ps1#L21)
- **Root Cause**: Regex split evaluates `AND` before `OR`; unfiltered `cargo metadata` marks `[dev-dependencies]` as `"runtime"`; test regex misses `(GPL-...)`/`LGPL`; and `.exe` + `CARGO_TARGET_DIR` are hardcoded.
- **Fix**: Recursive-descent SPDX parser, `--filter-platform` + `resolve.nodes` normal-edge BFS, updated test assertions, cross-platform binary path, and secondary `file_name` sort.

### `U-A21` `[Low]` `[WCAG A11y & Polish]` — Modal ARIA/`Escape` Conflict, Non-Keyboard Table Sort, Unassociated Labels, Live Even-`n` Median Drift & Reduced Motion
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 4
- **Evidence**: [`ComplianceDrawer.tsx:66-120`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/ComplianceDrawer.tsx#L66-L120), [`App.tsx:450-472`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/App.tsx#L450-L472), [`BenchmarkView.tsx:206,582-599`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/BenchmarkView.tsx#L206), [`SolverPanel.tsx:114-133,172-186`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/SolverPanel.tsx#L114-L133), [`index.css:18-29`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/index.css#L18-L29)
- **Fix**: Add `role="dialog" aria-modal="true"` + top-priority `Escape` & focus return, wrap sort headers in `<button>` with `aria-sort`, add ARIA tabs & `htmlFor`/`id` bindings, align live even-`n` median with Rust, and respect `prefers-reduced-motion`.

---

## Validated Union — Part B: High-Leverage Algorithmic, Utilization & UX Improvements (`9` Items)

### `U-B1` `[High]` `[Spatial Kernel]` — Grid-Indexed Y-Slab-Clipped Bidirectional Contact Bracketing (`x_span_in_y_band`) & Active-Frontier `candidate_y_levels`
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 2
- **Evidence**: [`geom.rs:1246-1334,1380-1433`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/geom.rs#L1246-L1334), [`solver.rs:583-618`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L583-L618)
- **Upgrade**: Query only `self.cells` rows overlapping `[y_lo, y_hi]`, clip polygon/circle obstacles to `[y_lo, y_hi]` for exact bidirectional anchors (`band_max_x + g_safe`, `band_min_x - cand_w - g_safe`), and prioritize frontier obstacles in `candidate_y_levels`.

### `U-B2` `[High]` `[Constructive Heuristic]` — Committed Pose Hints (`PosePref::Commit`) & Envelope-Growth + `slide_down_exact` Gravity Scoring
- **Supporting Candidates**: `[A, B, C, E]` | **Target Phase**: Phase 2
- **Evidence**: [`solver.rs:536-619,667-684,780-807,1173-1200,1790-1797`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L536-L619)
- **Upgrade**: Enforce `PosePref::Commit(h)` on `ComplementaryPairs` odd copies (`0°/180°` interlocking) and Stage 2 pose mutations, score with envelope-growth + gravity objective, and apply `slide_down_exact` settling.

### `U-B3` `[High]` `[Periodic Tiling]` — Reclaim Abandoned Top Horizontal Band `[0, l_used] x [y_used + G_SAFE, W]` (Full L-Shaped Remainder), Multi-Strategy Blocks & Pre-Tiling Compaction
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 2
- **Evidence**: [`solver.rs:840-842,868,953-1098`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L840-L842)
- **Upgrade**: Compact winning `1`-set/`2`-set super-blocks in 2D before computing `(m_x, m_y)`, test `{ComplementaryPairs, AreaDesc, HeightDesc}`, seal the interior tiled grid + keep topmost row & rightmost column shapes, and pack extra complete sets into BOTH the top horizontal band and the right vertical strip.

### `U-B4` `[High]` `[Stage 2 Metaheuristic]` — Stateful Incumbent Simulated Annealing + Prefix-Frozen Suffix Ruin-and-Recreate (Lifting `cur_n_init < 50` to `200`)
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 2
- **Evidence**: [`solver.rs:1735-1873`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L1735-L1873)
- **Upgrade**: Seed persistent `incumbent_seq` from Stage 1's winner + 1 set, apply Metropolis SA cooling across epochs, and freeze the leftmost `n_best - 5` sets in a reusable `SpatialIndex` so each epoch optimizes only the active suffix in `< 80 ms`.

### `U-B5` `[High]` `[Strip Compaction]` — Left-to-Right Domino Wave Compaction, Zero-Allocation `EdgeBvh` Reuse & Tight-Gap `1.0005 mm` Final Squeeze
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 2
- **Evidence**: [`solver.rs:20,1300-1456,1815-1827`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L1300-L1456)
- **Upgrade**: Sweep unlocked pieces left-to-right (`ox` ascending) before rightmost `(dx, dy, dtheta)` micro-rotation using cached local `EdgeBvh`s, and run a verified `g_safe_tight = 1.0005 mm` final squeeze when `l_used` is within `2%` of `L`.

### `U-B6` `[Medium]` `[OBB Pose Bank]` — Sheet-Width-Aware, Minimum-Area OBB & Longest-Straight-Edge Principal Orientation Bank
- **Supporting Candidates**: `[D]` *(single-candidate-only)* | **Target Phase**: Phase 2
- **Evidence**: [`geom.rs:514-565`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/geom.rs#L514-L565), [`solver.rs:226-268`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L226-L268)
- **Upgrade**: Include min-area OBB and longest straight polygon edge orientations alongside min-height OBB and raw cardinal `[0°, 180°]`, ordered by low vertical column waste `W mod (aabb_h + G_SAFE)`.

### `U-B7` `[Medium]` `[Tie-Breaker Latency]` — Dynamic `strip_cap` Pruning & Gap-Adaptive Infeasibility Early Exit (`< 0.01 mm²` Tie-Breaker Win)
- **Supporting Candidates**: `[A, B, C, E]` | **Target Phase**: Phase 2
- **Evidence**: [`solver.rs:1763,1859-1871`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L1859-L1871), [`benchmark-report.md:32-36`](file:///F:/Nam/UIT/IU%20Hackathon%202026/docs/benchmark-report.md#L32-L36)
- **Upgrade**: Bound `strip_cap = best_strip_for_target.min(1.25 * L) + max_piece_w` and shorten plateau exit thresholds when overflow exceeds `10%`, cutting converged `Fast5s` median latency from `4,981 ms` to `<= 2,500 ms`.

### `U-B8` `[Medium]` `[Final Round Điều 9]` — Backward-Compatible `#[serde(default)]` Defect Zones & Grainline Angle Windows Across Model, Checker, Solver & Canvas
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 1, Phase 2 & Phase 4
- **Evidence**: [`model.rs:16-36`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/model.rs#L16-L36), [`checker.rs:334-645`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/checker.rs#L334-L645), [`solver.rs:1463-1473,2116-2182`](file:///F:/Nam/UIT/IU%20Hackathon%202026/crates/nesting-core/src/solver.rs#L1463-L1473)
- **Upgrade**: Expose optional `forbidden_zones` (`InputSpec` / `SolverConfig`) and `allowed_angles_deg` (`PieceDef` / `SolverConfig`), validate in `checker`, wire into `solve_with_callback`, and render hatched defect zones on `CadCanvas`.

### `U-B9` `[Medium]` `[CAD HITL UX]` — Keyboard Micro-Nudging, 1-Click Witness Clearance Snap, Violation Auto-Select, Contiguous `1..=n` Export Option, Benchmark Search/Pagination & `React.memo` Piece Glyphs
- **Supporting Candidates**: `[A, B, C, D, E]` | **Target Phase**: Phase 4
- **Evidence**: [`App.tsx:448-502,650-681`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/App.tsx#L448-L502), [`ViolationList.tsx:62-88`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/ViolationList.tsx#L62-L88), [`CadCanvas.tsx:476-590`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/CadCanvas.tsx#L476-L590), [`BenchmarkView.tsx:603-656`](file:///F:/Nam/UIT/IU%20Hackathon%202026/web/src/components/BenchmarkView.tsx#L603-L656)
- **Upgrade**: Add `Arrow` micro-nudging (`1 / 10 / 0.1 mm`) + `[` / `]` rotation, 1-click **"Snap ≥ 1.005 mm"** witness repulsion, click-violation piece auto-selection, optional contiguous `1..=n` export renumbering, paginated/searchable `BenchmarkView`, and `React.memo` glyphs with concave-interior label placement.

---

<!-- Verifier Receipt -->
`ultra: union=30/85 single_candidate_only=6`
