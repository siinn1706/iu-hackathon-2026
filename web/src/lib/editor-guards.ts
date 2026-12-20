import type { EditorPlacementState, RigidPose } from "../types/nesting";

/**
 * Commits a pending inspector edit, then reports whether the checker report still describes the
 * layout. The flush must run first: if it moves a piece, the report's witness points belong to the
 * previous layout and a snap planned from them would land somewhere arbitrary.
 */
export function isReportCurrentAfterFlush(
  flush: (() => void) | null | undefined,
  layoutRevision: () => number,
  validatedRevision: () => number
): boolean {
  const before = layoutRevision();
  flush?.();
  return layoutRevision() === before && validatedRevision() === before;
}

/** A canvas gesture is live only on the document it began on; a load in between drops it. */
export function isGestureLive(gestureDocId: number | null, currentDocId: number): boolean {
  return gestureDocId !== null && gestureDocId === currentDocId;
}

/** Replaces one piece's pose, clearing any raw imported placement it carried. */
export function withPose(
  states: EditorPlacementState[],
  instanceId: string,
  pose: RigidPose
): EditorPlacementState[] {
  return states.map((s) => (s.instanceId === instanceId ? { ...s, pose, rawOverride: undefined } : s));
}

/**
 * Next editor states for a finished drag or rotate, or `null` when the gesture must be dropped:
 * a document load happened since it began, or the piece no longer exists.
 */
export function planGestureCommit(
  gestureDocId: number | null,
  currentDocId: number,
  states: EditorPlacementState[],
  instanceId: string,
  finalPose: RigidPose
): EditorPlacementState[] | null {
  if (!isGestureLive(gestureDocId, currentDocId)) return null;
  if (!states.some((s) => s.instanceId === instanceId)) return null;
  return withPose(states, instanceId, finalPose);
}
