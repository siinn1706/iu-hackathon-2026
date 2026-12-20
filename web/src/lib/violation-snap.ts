import type {
  EditorPlacementState,
  InputSpec,
  PieceDef,
  RigidPose,
  ValidationReport,
  Violation,
} from "../types/nesting";
import { isCirclePiece, isCirclePlacement } from "../types/nesting";
import { applyRigidPose } from "./rigid";

/** Clearance a one-click snap targets: the 1.0 mm gap plus a small safety margin. */
export const SNAP_TARGET_CLEARANCE_MM = 1.005;
/** Inset from the sheet border an out-of-bounds snap clamps a piece to. */
export const BOUNDS_SNAP_INSET_MM = 0.002;

const MIN_SEPARATION_MM = 1e-9;

export type SnapPlan =
  | { ok: true; instanceId: string; pose: RigidPose; action: string; detail: string }
  | { ok: false; reason: string };

interface Bounds {
  minX: number;
  maxX: number;
  minY: number;
  maxY: number;
}

function isMovable(s: EditorPlacementState | undefined): s is EditorPlacementState & { pose: RigidPose } {
  return !!s && !s.locked && s.pose !== null;
}

function placementBounds(def: PieceDef, state: EditorPlacementState): Bounds | null {
  const pl = applyRigidPose(def, state);
  if (isCirclePlacement(pl)) {
    if (!isCirclePiece(def)) return null;
    const [cx, cy] = pl.center;
    const r = def.radius;
    return { minX: cx - r, maxX: cx + r, minY: cy - r, maxY: cy + r };
  }
  if (pl.vertices.length === 0) return null;
  const b: Bounds = { minX: Infinity, maxX: -Infinity, minY: Infinity, maxY: -Infinity };
  for (const [x, y] of pl.vertices) {
    b.minX = Math.min(b.minX, x);
    b.maxX = Math.max(b.maxX, x);
    b.minY = Math.min(b.minY, y);
    b.maxY = Math.max(b.maxY, y);
  }
  return b;
}

/**
 * Translation along one axis that brings `[min, max]` inside `[inset, dim - inset]`.
 * A piece too wide for the inset band (exact fit) is aligned flush to `0`; a piece wider
 * than the sheet cannot be fixed by translation and yields `null`.
 */
function axisShift(min: number, max: number, dim: number, inset: number): number | null {
  const extent = max - min;
  if (extent > dim + 1e-9) return null;
  if (extent > dim - 2 * inset) return -min;
  if (min < inset) return inset - min;
  if (max > dim - inset) return dim - inset - max;
  return 0;
}

function stillMatches(
  state: EditorPlacementState | undefined,
  pieceId: string | null,
  setId: number | null
): boolean {
  return (
    !!state &&
    (pieceId === null || state.piece_id === pieceId) &&
    (setId === null || state.set_id === setId)
  );
}

/**
 * Resolves the editor state a violation's first placement index refers to, or `undefined`
 * when the index no longer names the same set and piece (the report is stale for this layout).
 */
export function resolveViolationPlacement(
  v: Violation,
  states: EditorPlacementState[]
): EditorPlacementState | undefined {
  if (v.placement_index_a === null) return undefined;
  const st = states[v.placement_index_a];
  return stillMatches(st, v.piece_id_a, v.set_id_a) ? st : undefined;
}

/**
 * Banner text for a solve rejected because the locked placements conflict. The rejection
 * report indexes only the locked subset, so it is summarised here rather than shown as the
 * layout's report; the violation list keeps showing the full-layout checker report.
 */
export function describeLockConflict(
  message: string,
  report: Pick<ValidationReport, "violations"> | null | undefined
): string {
  const n = report?.violations.length ?? 0;
  if (n === 0) return message;
  return `${message} (${n} violation${n === 1 ? "" : "s"} among locked pieces; see the violation list)`;
}

/**
 * Plans a single rigid translation that resolves a clearance or out-of-bounds violation
 * reported by the Rust checker. The checker remains the authority: the resulting layout is
 * re-validated after the snap is committed. Never yields non-finite poses.
 */
export function planViolationSnap(
  v: Violation,
  input: InputSpec,
  states: EditorPlacementState[]
): SnapPlan {
  const pieceDefs = new Map(input.pieces.map((p) => [p.id, p]));

  if (v.kind === "ClearanceViolation") {
    if (v.placement_index_a === null || v.placement_index_b === null) {
      return { ok: false, reason: "Violation does not reference two placements" };
    }
    const sa = states[v.placement_index_a];
    const sb = states[v.placement_index_b];
    if (!stillMatches(sa, v.piece_id_a, v.set_id_a) || !stillMatches(sb, v.piece_id_b, v.set_id_b)) {
      return { ok: false, reason: "Layout changed since this report; wait for re-validation" };
    }
    const moverIsA = isMovable(sa);
    const mover = moverIsA ? sa : isMovable(sb) ? sb : null;
    if (!mover || !mover.pose) {
      return { ok: false, reason: "Both pieces are locked or read-only" };
    }
    if (!v.witness_a || !v.witness_b) {
      return { ok: false, reason: "Checker reported no witness points" };
    }
    const [ax, ay] = v.witness_a;
    const [bx, by] = v.witness_b;
    const gap = Math.hypot(ax - bx, ay - by);
    if (!(gap > MIN_SEPARATION_MM) || v.distance_mm === 0) {
      return { ok: false, reason: "Overlapping — drag apart first" };
    }
    if (gap >= SNAP_TARGET_CLEARANCE_MM) {
      return { ok: false, reason: "Witness gap already meets the snap clearance" };
    }
    const sign = moverIsA ? 1 : -1;
    const ux = (sign * (ax - bx)) / gap;
    const uy = (sign * (ay - by)) / gap;
    const shift = SNAP_TARGET_CLEARANCE_MM - gap;
    const pose: RigidPose = {
      cx: mover.pose.cx + ux * shift,
      cy: mover.pose.cy + uy * shift,
      thetaRad: mover.pose.thetaRad,
    };
    if (!Number.isFinite(pose.cx) || !Number.isFinite(pose.cy)) {
      return { ok: false, reason: "Snap direction is undefined" };
    }
    return {
      ok: true,
      instanceId: mover.instanceId,
      pose,
      action: "Snap Clearance",
      detail: `Set ${mover.set_id} ${mover.piece_id} moved ${shift.toFixed(4)} mm to ${SNAP_TARGET_CLEARANCE_MM} mm gap`,
    };
  }

  if (v.kind === "OutOfBounds") {
    if (v.placement_index_a === null) {
      return { ok: false, reason: "Violation does not reference a placement" };
    }
    const sa = states[v.placement_index_a];
    if (!stillMatches(sa, v.piece_id_a, v.set_id_a)) {
      return { ok: false, reason: "Layout changed since this report; wait for re-validation" };
    }
    if (!isMovable(sa)) {
      return { ok: false, reason: "Piece is locked or read-only" };
    }
    const def = pieceDefs.get(sa.piece_id);
    if (!def) return { ok: false, reason: `Unknown piece '${sa.piece_id}'` };
    const b = placementBounds(def, sa);
    if (!b) return { ok: false, reason: "Piece geometry unavailable" };
    const dx = axisShift(b.minX, b.maxX, input.L, BOUNDS_SNAP_INSET_MM);
    const dy = axisShift(b.minY, b.maxY, input.W, BOUNDS_SNAP_INSET_MM);
    if (dx === null || dy === null) {
      return { ok: false, reason: "Piece is larger than the sheet at this rotation" };
    }
    if (dx === 0 && dy === 0) {
      return { ok: false, reason: "Piece bounding box is already inside the sheet" };
    }
    const pose: RigidPose = { cx: sa.pose.cx + dx, cy: sa.pose.cy + dy, thetaRad: sa.pose.thetaRad };
    if (!Number.isFinite(pose.cx) || !Number.isFinite(pose.cy)) {
      return { ok: false, reason: "Snap direction is undefined" };
    }
    return {
      ok: true,
      instanceId: sa.instanceId,
      pose,
      action: "Snap Into Bounds",
      detail: `Set ${sa.set_id} ${sa.piece_id} shifted (${dx.toFixed(4)}, ${dy.toFixed(4)}) mm`,
    };
  }

  return { ok: false, reason: "Snap is available for clearance and bounds violations only" };
}
