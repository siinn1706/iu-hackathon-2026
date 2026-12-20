---
phase: 4
title: "Interactive Semi-Automatic CAD Editor & HITL Override"
status: completed
priority: P1
effort: "2.5h"
dependencies: [3]
---

# Phase 4: Interactive Semi-Automatic CAD Editor & HITL Override

## Goal

Turn the Web Studio into an interactive Semi-Automatic CAD Editor supporting `+Y`-up drag-and-drop translation, continuous `0°..360°` CCW rotation without reflection or cumulative drift, piece/set locking, undo/redo, and one-click **"Solve / Compact Remaining"** human-in-the-loop (HITL) optimization.

## Requirements

- **Functional Requirements**:
  <!-- Updated: Red Team Review - Centroid-anchored pose, Circle branch, instanceId, delta handle rotation, AbortController+layoutRevision validate race guard, solveSessionId/hotkey guards, safe toFixed(12), and unified ProvenanceStats -->
  - **Zero-Drift, Zero-Reflection Client Rigid Engine (`web/src/lib/rigid.ts`)**:
    - Every placed piece tracks a unique `instanceId: string` (preventing collisions when `quantity >= 2`) and canonical centroid-anchored pose `{ instanceId, set_id, piece_id, cx, cy, thetaRad, locked, rawOverride?: Placement }` in official `+Y`-up math space.
    - When importing an external `placements.json` or receiving solver SSE layouts, recover `(cx, cy, thetaRad)` via 2D `SO(2)` Procrustes (`extractRigidPose`) for polygons—returning `pose: null` (read-only diagnostic geometry via `rawOverride`) if an external file has unknown `piece_id`, shape mismatch, or wrong vertex count—and explicit `Circle` handling (`cx = center[0]`, `cy = center[1]`, `thetaRad = 0`, emit `center: [round12(cx), round12(cy)]`, hide rotation handle). Preserve untouched raw coordinates unless edited; on any user polygon edit, synthesize `vertices` fresh around centroid via `Q_i = [cx, cy] + Rot(thetaRad) * (P_i - P_bar)` using finite-guarded `Number(v.toFixed(12))` (never `Math.round(v * 1e12) / 1e12`, avoiding `2^53` overflow on long fabric rolls) + fixed-12 string serializer on export. Reflection (`det = -1`) is structurally unrepresentable.
  - **Interactive SVG Manipulation (`CadCanvas.tsx`)**:
    - Click to select piece by `instanceId` (highlighting piece + parent `set_id` siblings; violations match exact `placement_index_a`/`placement_index_b`); drag piece to translate (`Δcx = Δx_svg / zoom`, `Δcy = -Δy_svg / zoom`).
    - Drag SVG rotation handle extending from piece centroid (polygons only) to rotate continuously `0°..360°` CCW in math space via delta `thetaStart + (atan2Now - atan2Start)` (zero initial-click angle jump), with `Shift`-key `15°` angle snapping.
    - Visual padlock badge on locked pieces; locked pieces ignore accidental pointer drags until unlocked; canvas edits are disabled while an SSE solve stream (`solveSessionId + inputDocId`) is active, and global hotkeys (`L`, `R`, `Ctrl+Z`, `Ctrl+Y`) are ignored whenever focus is inside an `<input>` or `<textarea>`.
    - Track monotonic `layoutRevision` and `validationSeq`: trigger single-flight `AbortController`-cancelled `/api/validate` (throttled `40 ms` during drag + immediate on pointer-up), discarding any response with `seq < latestSeq`, displaying `Validating...` whenever `validatedRevision !== layoutRevision`, and awaiting a fresh `/api/validate` for the current revision before Export!
  - **Piece & Set Inspector + HITL Override (`PieceInspector.tsx`)**:
    - Display piece catalog (`id`, `quantity`, dimensions/radius, area) and placed sets accordion (`set_id`, piece count completeness, lock entire set toggle, remove set, **"Add New Complete Set"** staging template at top-right staging margin for manual arrangement).
    - Precision numeric inputs (validated finite, committing to compact pose-tuple 50-slot Undo stack on blur/Enter) for selected piece centroid `X (mm)`, `Y (mm)`, `Angle θ (0°..360°)` (polygons only), quick `+90°` / `180°` CCW buttons, Lock/Unlock (`L`), and Undo/Redo (`Ctrl+Z` / `Ctrl+Y`).
    - **"Solve / Compact Remaining" (HITL Button)**: Serializes locked pieces (`locked: true`) as `Placement[]` (`vertices | center`) into `SolverConfig.locked_placements` and invokes `POST /api/solve` SSE stream bound to `solveSessionId + inputDocId`—reconciling `locked` flags onto incoming `OutputSpec`, committing a single Undo entry on `event: complete`, and surfacing HTTP `422` lock-conflict `ValidationReport`s or SSE `event: error` uncompletable-set diagnostics directly in `ViolationList` without erasing user locks.
    - Track unified `ProvenanceStats` (`mode: "AI Auto-Nested" | "Human-Guided HITL" | "External Import"`, `manualEdits: number`, `events: ProvenanceEvent[]` recording solve, import, drag, rotate, lock, and HITL compaction) consumed directly by Phase 6's `ComplianceDrawer.tsx` (Điều 10.3 & Điều 15).
- **Non-Functional Invariants**:
  - Even after 1,000 consecutive drag and rotation interactions on a 256-vertex polygon, Procrustes rigid-fit error in `nesting-core::checker` MUST remain `<= 1e-11 mm` (`100,000x` inside `ε = 1e-6 mm`).
  - Exported `placements.json` warns clearly if current manual edits contain unresolved checker violations, while offering "Export Validated JSON" or "Auto-Repair / Solve Remaining".

## Architecture & Data Flow

```text
User Pointer Drag / Rotate / Numeric Input on Selected Piece (instanceId)
  │
  ├── Convert SVG pointer (px_svg, py_svg) ──► Math (px_math, W - py_svg)
  ├── Update centroid pose { cx, cy, thetaRad ∈ [0, 2π) } (blocked if locked or SSE solving)
  ├── Polygon: Q_i = [cx, cy] + Rot_CCW(thetaRad) * (P_i - P_bar) | Circle: center = [cx, cy]
  │
  ├──► Render 60fps SVG frame immediately + increment layoutRevision + push compact pose on commit
  └──► Single-flight AbortController POST /api/validate (seq-guarded) ──► Update SVG Violation Overlays

User Clicks "Solve / Compact Remaining" (HITL)
  │
  └──► Filter locked == true -> serialize Placement[] -> SolverConfig.locked_placements
         └──► POST /api/solve (HTTP 422 on lock conflict | SSE progress/error/complete bound to solveSessionId)
```

## Files to Create / Modify

- Create: `web/src/lib/rigid.ts` — `extractRigidPose` (polygon + circle + malformed `null` fallback), `applyRigidPose` (centroid-pivoted + circle branch), `normalizeAngleRad`, finite-guarded `round12` (`Number(v.toFixed(12))`), `formatPlacementsJson12`, plus `web/src/lib/rigid.test.ts` testing 1,000 sequential random drags/rotations against `SO(2)` Procrustes error `< 1e-11 mm`, centroid rotation invariance, circle handling, `L = 12_000 mm` precision, and CCW direction parity.
- Create: `web/src/components/PieceInspector.tsx` — Piece catalog, per-`set_id` completeness & lock manager, selected piece centroid numeric `X / Y / θ°` controls (commit on blur/Enter), Add/Delete Complete Set, compact pose-tuple Undo/Redo toolbar, and **"Solve / Compact Remaining"** HITL trigger.
- Modify: `web/src/components/CadCanvas.tsx` — Add `instanceId` pointer hit-testing, `+Y`-up drag translation, delta-angle centroid rotation handle (`0°..360°` CCW + `Shift` `15°` snap, hidden for circles), lock padlock icon overlay, violation highlighting by `placement_index_a/b`, and input-safe keyboard shortcuts (`L` lock, `R` +90° CCW, `Escape` deselect, `Ctrl+Z`/`Ctrl+Y`).
- Modify: `web/src/types/nesting.ts` & `web/src/lib/api.ts` — Add `EditorPlacementState` (`instanceId`, `cx`, `cy`, `thetaRad`, `rawOverride`), `ProvenanceStats` (`mode`, `manualEdits`, `events: ProvenanceEvent[]`), `validationSeq` / `AbortController` validate client, and HTTP `422` / SSE `event: error` handling for `SolverConfig.locked_placements`.
- Modify: `crates/nesting-server/src/routes.rs` — Add integration tests `test_solve_with_locked_placements_sse` (preserving locked poses within `1e-9 mm` and emitting valid complete-set solution) and `test_solve_invalid_locked_placements_returns_422`.
- Modify: `web/src/App.tsx` — Integrate 3-column Studio workspace (`PieceInspector` left, `CadCanvas` center, `SolverPanel` + `ViolationList` right), compact pose undo/redo reducer, `solveSessionId + inputDocId` guard, `layoutRevision` pre-export validation barrier, and unified HITL provenance event logging.

## Tasks & Steps

- [x] Implement `web/src/lib/rigid.ts` and unit tests in `web/src/lib/rigid.test.ts` proving 1,000 chained manual edits accumulate zero drift (`< 1e-11 mm`) and never invert CCW winding.
- [x] Upgrade `CadCanvas.tsx` with interactive piece selection, smooth math-space drag translation, visual rotation handle around piece centroid (`0°..360°` CCW), lock indicators, and throttled live `/api/validate` calls.
- [x] Build `PieceInspector.tsx` with set completeness breakdown, piece/set lock toggles, exact numeric `X`, `Y`, `θ°` inputs, "Add Complete Set" / "Delete Set", and **"Solve / Compact Remaining"**.
- [x] Add `test_solve_with_locked_placements_sse` in `crates/nesting-server/src/routes.rs` proving locked placements survive end-to-end HTTP SSE solving unchanged and pass `validate_exact`.
- [x] Wire Undo/Redo history stack, keyboard shortcuts, and violation-aware `placements.json` export confirmation in `App.tsx`.

## Verification

Run in PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
cargo test --workspace
cargo test --manifest-path crates/nesting-server/Cargo.toml
cd web
pnpm typecheck
pnpm test
pnpm build
cd ..
```

**Expected Pass Criteria**:
- `cargo test --workspace` and `cargo test --manifest-path crates/nesting-server/Cargo.toml` pass including `test_solve_with_locked_placements_sse` and `test_solve_invalid_locked_placements_returns_422` (`exit 0`).
- `pnpm test` passes `coords.test.ts` and `rigid.test.ts` (1,000-step drift `< 1e-11 mm`, centroid rotation invariance, circle handling, `L = 12_000 mm` precision, `det = +1`, CCW angle verification).
- `pnpm typecheck` and `pnpm build` exit `0`.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *Screen-space pointer drag while zoomed/panned could desync from SVG world coordinates*: *Break signal*: piece jumps or lags cursor during drag at `3x` zoom. *Pre-decided response*: use native `SVGSVGElement.getScreenCTM().inverse()` (with unit-tested math fallback `(clientX - panX) / scale`) to convert `PointerEvent` coordinates directly into SVG viewBox units `[0..L, 0..W]` before applying `y_math = W - y_svg`.
  2. *User locks two overlapping pieces (`< 1 mm` apart) or an uncompletable partial set and clicks "Solve / Compact Remaining"*: *Break signal*: locked pieces themselves violate `1.0 - 1e-6 mm` clearance or make remaining set pieces geometrically impossible to fit. *Pre-decided response*: `POST /api/solve` runs `checker::validate_locked_placements` synchronously before starting SSE and returns HTTP `422` with the exact `ValidationReport` (highlighting colliding locked pairs via `placement_index_a/b`), while uncompletable partial sets emit SSE `event: error` leaving user locks intact on the canvas.
- **Rollback Strategy**: Revert interactive handlers in `CadCanvas.tsx` and `PieceInspector.tsx` to read-only inspection while keeping Phase 3 Auto-Solver and Vector Checker completely intact.
