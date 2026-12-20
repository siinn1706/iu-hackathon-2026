---
phase: 4
title: "CAD Studio State Integrity, Precision HITL & WCAG A11y"
status: completed
priority: P1
effort: "3h"
dependencies: [1, 3]
---

# Phase 4: CAD Studio State Integrity, Precision HITL & WCAG A11y

## Goal

Eliminate React upload crashes, CSV formula injection, async validation/navigation race lockups, Inspector `.toFixed(2)` / React 19 `pointerdown`-before-`blur` edit losses, and SVG pan/pointer/Space defects while upgrading HITL ergonomics (arrow micro-nudging, safe 1-click witness snap, persistent paginated BenchmarkView, read-only Điều 9 defect overlays, contiguous `1..=n` export normalization) and WCAG accessibility.

## Context & Audit Coverage

<!-- Updated: Red Team Review - 10 MB upload caps + BenchmarkView import validation + CSV formula neutralization, synchronous Inspector ref flush before pointerdown/preInteractionSnapshot, safe overlap witness snap + non-nested ViolationList buttons, hidden-tab/modal shortcut gating + symmetric solve->bench abort, pre-validation renumberSetIdsContiguous, and Điều 9 violation highlights -->
- Addresses verified `--ultra` review findings `U-A2` (TS), `U-A5`, `U-A7`, `U-A8`, `U-A13`, `U-A14`, `U-A15`, `U-A16`, `U-A21`, `U-B8` (UI), and `U-B9`.
- Preserves single pure-Rust mathematical checker authority via `POST /api/validate`.

## Files to Create / Modify

- Create: `web/src/components/ErrorBoundary.tsx` — React error boundary with fallback recovery banner and session reset button.
- Modify: `web/src/main.tsx` — Wrap `<App />` in `<ErrorBoundary>`.
- Modify: `web/src/types/nesting.ts` — Add `ObstacleZone`, optional `forbidden_zones`, `allowed_angles_deg`, `ForbiddenZoneViolation`, `AngleConstraintViolation`, `BenchOpenContext`, and optional `job_id?: number` on `BenchSummary`.
- Modify: `web/src/lib/rigid.ts` & `web/src/lib/rigid.test.ts` — Add `validateUploadedInputSpec` (including deep `forbidden_zones` & `allowed_angles_deg` bounds), `validateUploadedOutputSpec`, `validateUploadedBenchSummary`, `signedArea2D(q) > 0` in `extractRigidPose`, full-vertex `matchesLocked`, centroid-offset clamping in `createNewCompleteSet`, and `renumberSetIdsContiguous` (only remapping `set_id >= 1`, leaving `set_id <= 0` untouched so invalid IDs are never masked).
- Modify: `web/src/lib/api.ts` — Support `AbortSignal` on `fetchDatasetFile`/`fetchBenchResult`, optional `?job_id=` on `fetchBenchResult`, return `{ stopped: boolean }` / throw on `!res.ok` in `stopSolve`/`stopBench`, and surface a warning error if `streamPostSse` closes without a terminal `complete` or `error` frame.
- Modify: `web/src/App.tsx` — Add `10 MB` file size caps on uploads, `cancelPendingValidation()`, `validationError` state (unblocking `"Validating..."`), `loadAbortRef` + `inputDocIdRef` guards, first-progress Undo snapshot, CSS-hidden persistent `<BenchmarkView />` with **symmetric** solve<->bench abort (`onBeforeStartSweep` AND `stopBenchRef` when CAD solve starts), synchronous `flushPendingInspectorEditRef` invoked inside `handleSelectInstance` and `handleBeginInteraction` (prior to `preInteractionSnapshotRef` capture), lock-clear confirmation, `Arrow` micro-nudging + `[`/`]` rotation strictly gated on `activeTab === "studio" && !complianceOpen`, top-priority `Escape` for `complianceOpen` BEFORE `isTypingTarget || isSolving`, safe 1-click witness snap handler, and pre-validation contiguous `1..=n` export normalization.
- Modify: `web/src/components/CadCanvas.tsx` — Uniform `getScreenCTM().inverse()` pan, typing/button-safe `Space` pan + `window` `blur` reset, `onPointerCancel` + `onLostPointerCapture` + `touch-none`, native `{ passive: false }` `wheel` listener, `React.memo(PlacedPieceGlyph)` with concave-safe interior labels, red/magenta stroke highlights for `ForbiddenZoneViolation` and `AngleConstraintViolation` (`lines 582-591`), and hatched SVG overlays for `input.forbidden_zones`.
- Modify: `web/src/components/PieceInspector.tsx` — Per-field `dirtyFields` + `.toFixed(4)` formatting + imperative `flushPendingEdit()` ref callback so unedited `onBlur` never mutates poses and canvas `pointerdown` commits typed edits synchronously to the original `instanceId` before unmount/reselection.
- Modify: `web/src/components/SolverPanel.tsx` — Associate `<label htmlFor>` / `<input id>` controls and add `"Normalize set_id (1..n)"` export toggle.
- Modify: `web/src/components/ViolationList.tsx` — Accept `states`, `isSolving`, and `isValidating`; refactor each violation row from `<button>` to `<div>` with sibling Focus (selects `placement_index_a` + focuses `witness_a`) and Snap `<button>`s (no nested interactive controls), disabled whenever `isValidating || isSolving`, picking whichever of `(placement_index_a, placement_index_b)` is unlocked, guarding `distance_mm === 0` / `witness_a == witness_b` safely without `NaN`, and clamping `OutOfBounds` snaps to `[0.002, dim - 0.002]` (or `0.0` for exact-fit pieces).
- Modify: `web/src/components/BenchmarkView.tsx` — Capture `job_id` from streamed `progress` events (supporting mid-sweep `"Open in CAD"`), enforce `10 MB` upload cap + `validateUploadedBenchSummary` on `handleImportJson`, RFC 4180 quote + neutralize spreadsheet formula prefixes (`=`, `+`, `-`, `@`, `\t`, `\r`) in `handleExportCsv`, pause chart re-renders while CSS-hidden, expose `abortSweep()` ref to `App.tsx`, fix even-`n` live median, add filename/0-set filter + pagination beyond 250 rows, and wrap sort headers in `<button>` with `aria-sort`.
- Modify: `web/src/components/ComplianceDrawer.tsx` & `web/src/index.css` — Add `role="dialog" aria-modal="true" aria-labelledby`, backdrop click & `Escape` dismiss, focus restoration, ARIA `tablist`/`tab`/`aria-selected`, `cargo_dev?: number` display readiness in `OssManifest.summary`, and `@media (prefers-reduced-motion: reduce)` for `.violation-pulse`.

## Tasks & Steps

- [x] Create `web/src/components/ErrorBoundary.tsx` and wrap `<App />` in `web/src/main.tsx`.
- [x] Update `web/src/types/nesting.ts`, `web/src/lib/rigid.ts`, and `web/src/lib/api.ts`:
  - Add `validateUploadedInputSpec` (deeply validating `pieces`, `forbidden_zones`, and `allowed_angles_deg`), `validateUploadedOutputSpec`, and `validateUploadedBenchSummary`.
  - Enforce `signedArea2D(q) > 0` in `extractRigidPose`, compare all vertices in `matchesLocked`, fix centroid-offset clamping in `createNewCompleteSet`, and add `renumberSetIdsContiguous` (preserving `set_id <= 0` so invalid IDs are never masked).
  - Add `AbortSignal` + `?job_id=` support on dataset/bench fetches, checked `{ stopped }` returns on `stopSolve`/`stopBench`, and missing-terminal-frame error reporting in `streamPostSse`.
- [x] Refactor `web/src/App.tsx`:
  - Enforce `10 MB` `file.size` cap on JSON uploads before `file.text()`.
  - Implement `cancelPendingValidation()` and `validationError` state (eliminating permanent `"Validating..."` freeze), guard async loads with `loadAbortRef` + `inputDocIdRef`, push pre-solve Undo snapshot on first `onProgress`, and confirm before clearing locks.
  - Keep `<BenchmarkView />` mounted via CSS `hidden` with **symmetric** solve<->bench coordination (`onBeforeStartSweep` aborts CAD solve; starting CAD solve aborts any running bench sweep).
  - Invoke `flushPendingInspectorEditRef.current?.()` synchronously at the top of `handleSelectInstance` and `handleBeginInteraction` (prior to capturing `preInteractionSnapshotRef`).
  - Gate `Escape` for `complianceOpen` BEFORE `isTypingTarget || isSolving`, suppress all CAD keyboard shortcuts (`Arrow` `1 / 10 / 0.1 mm`, `[`/`]`, `L`, `R`, `Ctrl+Z/Y`) whenever `activeTab !== "studio" || complianceOpen`, and run `renumberSetIdsContiguous` BEFORE `runValidationNow` during export.
- [x] Upgrade `web/src/components/PieceInspector.tsx` with per-field `dirtyFields`, `.toFixed(4)` display precision, and imperative `flushPendingEdit()` ref callback so unedited `onBlur` never mutates poses and canvas `pointerdown` commits typed edits cleanly to the original `instanceId`.
- [x] Upgrade `web/src/components/CadCanvas.tsx`: uniform `getScreenCTM().inverse()` pan, typing/button-safe `Space` pan + `window` `blur` reset, `onPointerCancel` + `onLostPointerCapture` + `touch-none`, native `{ passive: false }` `wheel` listener, `React.memo(PlacedPieceGlyph)` with concave-interior label placement & dense-sheet culling, red/magenta highlighting for `ForbiddenZoneViolation`/`AngleConstraintViolation`, and read-only hatched SVG rendering of `input.forbidden_zones`.
- [x] Upgrade `ViolationList.tsx`, `SolverPanel.tsx`, `BenchmarkView.tsx`, `ComplianceDrawer.tsx`, and `index.css`:
  - Refactor `ViolationList.tsx` rows to `<div>` with sibling Focus & Snap `<button>`s disabled during `isValidating || isSolving`, handling zero-distance overlaps (`witness_a == witness_b`) via guarded centroid separation or disabled tooltip (zero `NaN` crashes) and clamping `OutOfBounds` to `[0.002, dim - 0.002]` (or `0.0` for exact-fit).
  - Associate `<label htmlFor>` controls in `SolverPanel.tsx`; in `BenchmarkView.tsx`, capture `job_id` on `progress` frames, enforce `10 MB` cap + `validateUploadedBenchSummary`, neutralize CSV formula injection (`=`, `+`, `-`, `@`, `\t`, `\r`), add search/0-set filter + pagination + `<button>` `aria-sort` + exact even-`n` median; add `ComplianceDrawer` dialog ARIA + focus restoration + tab roles + reduced-motion CSS.
- [x] Add Vitest unit tests in `web/src/lib/rigid.test.ts` verifying malformed tuple/`forbidden_zones`/quantity upload rejection, `validateUploadedBenchSummary`, reflected CW polygon `extractRigidPose === null`, asymmetric `createNewCompleteSet` in-bounds staging, full-vertex `matchesLocked`, and `renumberSetIdsContiguous` (preserving `set_id <= 0`).

## Verification

```powershell
Push-Location web
pnpm typecheck
pnpm test
pnpm build
Pop-Location
```

**Expected Pass Criteria**:
- `pnpm typecheck` exits `0` with `0` TypeScript errors.
- `pnpm test` exits `0` with all existing + new Vitest suites passing.
- `pnpm build` emits production `web/dist` bundle cleanly with `0` errors.

## Risk Assessment & Rollback

- **Risk**: Native `wheel` listener + CTM pan math could subtly invert zoom/pan direction if `getScreenCTM()` is called mid-render. **Mitigation**: Read `svg.getScreenCTM()` at pointer/wheel event time only, preserving exact `zoomViewportAroundPoint` involution verified by `coords.test.ts`.
- **Rollback**: Revert modified files under `web/src/` and delete `web/src/components/ErrorBoundary.tsx`.
