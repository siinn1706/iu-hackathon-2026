# CAD Studio hardening (web/) — implementation report

## Outcome

Every task in `phase-04-cad-studio-hitl-precision-and-a11y.md` is implemented under `web/src/`. All three gates exit 0: `pnpm typecheck`, `pnpm test` (6 files, 43 tests) and `pnpm build`. The phase checkboxes are ticked and the frontmatter is `status: completed`. Nothing outside `web/src/` changed, except this report and the phase file.

## Command evidence (run in `web/` through `ak host gate --`)

- `pnpm typecheck`: `tsc --noEmit` exited 0 with no errors.
- `pnpm test`: `vitest run` passed 6 test files and 43 tests (rigid 24, violation-snap 6, coords 5, csv-export 3, bench-stats 3, ComplianceDrawer 2).
- `pnpm build`: `vite build` finished with 1644 modules, `index-*.js` 383.39 kB (110.27 kB gzip) and 0 errors.

## What changed

- **Types** (`types/nesting.ts`): added `ObstacleZone` (polygon or circle), `forbidden_zones?`, `allowed_angles_deg?`, the two new violation kinds, `BenchSummary.job_id?`, `BenchProgressEvent` and `BenchOpenContext`.
- **Library** (`lib/rigid.ts`):
  - New upload validators: `validateUploadedInputSpec` (deep checks on pieces, angle windows and forbidden zones), `validateUploadedOutputSpec` and `validateUploadedBenchSummary`, plus `assertUploadSize`, which enforces the 10 MB cap.
  - `extractRigidPose` now requires `signedArea2D(q) > 0`.
  - The locked-placement match now compares every vertex.
  - `createNewCompleteSet` now clamps using the centroid offset.
  - New `renumberSetIdsContiguous`, which only remaps `set_id >= 1`.
- **New pure modules**:
  - `lib/violation-snap.ts`: plans the one-click Snap. It never produces NaN, refuses zero-distance overlaps, and clamps out-of-bounds pieces to an inset of 0.002 mm (or flush to 0 for exact fits).
  - `lib/csv-export.ts`: RFC 4180 quoting with formula neutralization.
  - `lib/bench-stats.ts`: exact median for even counts, and percentiles that match the server.
  - `lib/coords.ts` now also has `polygonLabelPoint` and `pointInPolygon`.
- **API** (`lib/api.ts`):
  - `AbortSignal` support on the dataset and bench-result fetches, plus a typed `?job_id=`.
  - `stopSolve` and `stopBench` return `{ stopped }` and throw on `!res.ok`.
  - `streamPostSse` throws `IncompleteStreamError` if the stream closes without a `complete` or `error` frame.
- **Components**:
  - New `ErrorBoundary` (wraps `<App />` in `main.tsx`).
  - `PieceInspector`: per-field dirty tracking, `.toFixed(4)` display, and an imperative flush ref.
  - `CadCanvas`:
    - Panning uses the inverse screen CTM.
    - Space-pan is ignored while typing or on buttons and resets on window blur.
    - Adds pointer-cancel and lost-capture handling, `touch-none`, and a native non-passive wheel listener.
    - `PlacedPieceGlyph` is memoized, with labels kept inside concave pieces and culled on dense sheets.
    - Highlights the two new violation kinds in red and magenta, and draws read-only hatched forbidden zones.
  - `ViolationList`: each row is a `<li>` with sibling Focus and Snap buttons.
  - `SolverPanel`: labels linked with `htmlFor`, plus the "Normalize set_id" toggle.
  - `BenchmarkView`:
    - Captures `job_id`, applies the import cap and validator, and neutralizes CSV formulas.
    - Charts are paused while the tab is hidden, and `abortSweep` is exposed to the App.
    - Adds a filter, a 0-set filter, pagination and `aria-sort` header buttons.
  - `ComplianceDrawer`: dialog ARIA, backdrop click and Escape to close, focus trap and restoration, the tab pattern, and `cargo_dev?`.
  - `index.css`: `prefers-reduced-motion` support.
- **App** (`App.tsx`):
  - A failed check shows `validationError` and "Checker unavailable" instead of "Validating..." forever. `cancelPendingValidation` and `revalidateIfStale` keep it in sync.
  - Loads are guarded by `loadAbortRef` and `inputDocIdRef`.
  - The undo entry is pushed on the first progress frame.
  - Running Auto-Solver asks for confirmation before it drops locked pieces.
  - The benchmark view stays mounted, and a solve and a sweep cancel each other.
  - The inspector edit is flushed before a selection change or the start of a drag, and that drag starts from the pose the App returns.
  - Keyboard: Escape for the drawer has top priority. All shortcuts are blocked off the Studio tab or while the drawer is open. Arrow nudges move 1, 10 or 0.1 mm, and `[` / `]` rotate.
  - Export renumbers set IDs (if enabled) and then validates exactly the bytes it will write.

## Deviations and decisions

- **Overlapping pieces**: for zero-distance overlaps, Snap is disabled with an "Overlapping — drag apart first" tooltip instead of separating the centroids. The phase allows either. A 1 mm move cannot fix an overlap of unknown depth.
- **Which rows get Snap**: only clearance and out-of-bounds rows have a Snap button. Forbidden-zone and angle violations get Focus only, which keeps the defect overlays read-only.
- **"Open in CAD" and the cache**: only live sweeps from this server process pass `job_id`. Preset and imported benchmarks open with `jobId: null` and quick-solve the file, so they never pick up a cached layout from another run. "Open in CAD" no longer aborts a running sweep. The sweep is cancelled only when a quick-solve actually starts.
- **New files**: I added `lib/violation-snap.ts`, `lib/csv-export.ts`, `lib/bench-stats.ts` and their tests (all under `web/src/`) so the logic can be tested in isolation.
- **Stray file**: an empty file `F:/tmp_bv_parts.txt` was created by mistake outside the repo, and the safety check blocked my attempt to remove it. Please delete it by hand.

## Unresolved questions

- The backend contract for `forbidden_zones` and `allowed_angles_deg` is being built concurrently. The client validators copy the limits currently in `model.rs`: 64 zones, 16 windows, bounds of [-360, 720] and span 0..=360. They will need re-checking if the Rust side changes them.
- No live end-to-end run against the server was possible, because the Rust work is still in progress. Nothing has exercised the canvas interactions (drag, pan, wheel, Space, flush-before-pointerdown) in a browser yet; they are covered only by typecheck and the pure-function tests.
