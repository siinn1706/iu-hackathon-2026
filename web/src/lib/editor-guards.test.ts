import { describe, expect, it } from "vitest";
import { isGestureLive, isReportCurrentAfterFlush, planGestureCommit } from "./editor-guards";
import type { EditorPlacementState } from "../types/nesting";

function state(id: string, cx: number): EditorPlacementState {
  return {
    instanceId: id,
    set_id: 1,
    piece_id: "SQ",
    pose: { cx, cy: 10, thetaRad: 0 },
    locked: false,
    rawOverride: { set_id: 1, piece_id: "SQ", center: [cx, 10] },
  };
}

describe("isReportCurrentAfterFlush", () => {
  function revisions(layout: number, validated: number) {
    return { layout, validated };
  }

  it("runs the flush before comparing revisions, so an edit it commits blocks the snap", () => {
    const rev = revisions(5, 5);
    const flush = () => {
      rev.layout += 1; // a typed inspector edit moves a piece
    };
    expect(isReportCurrentAfterFlush(flush, () => rev.layout, () => rev.validated)).toBe(false);
  });

  it("allows the snap when the flush changes nothing and the report covers the layout", () => {
    const rev = revisions(5, 5);
    let flushed = false;
    const ok = isReportCurrentAfterFlush(
      () => {
        flushed = true;
      },
      () => rev.layout,
      () => rev.validated
    );
    expect(flushed).toBe(true);
    expect(ok).toBe(true);
  });

  it("blocks the snap while the report is for an older revision", () => {
    expect(isReportCurrentAfterFlush(null, () => 7, () => 6)).toBe(false);
  });

  it("accepts a missing flush handler", () => {
    expect(isReportCurrentAfterFlush(undefined, () => 3, () => 3)).toBe(true);
  });
});

describe("isGestureLive", () => {
  it("is live only on the document the gesture began on", () => {
    expect(isGestureLive(2, 2)).toBe(true);
    expect(isGestureLive(2, 3)).toBe(false);
    expect(isGestureLive(null, 0)).toBe(false);
  });
});

describe("planGestureCommit", () => {
  const pose = { cx: 99, cy: 42, thetaRad: 0.5 };

  it("drops a drag whose document was replaced by a load mid-gesture", () => {
    const states = [state("a", 10)];
    expect(planGestureCommit(1, 2, states, "a", pose)).toBeNull();
  });

  it("drops a drag on a piece the new document does not contain", () => {
    // The load emptied the editor and the new document has no instance with this id.
    expect(planGestureCommit(2, 2, [], "a", pose)).toBeNull();
    expect(planGestureCommit(2, 2, [state("b", 10)], "a", pose)).toBeNull();
  });

  it("drops a commit with no gesture in progress", () => {
    expect(planGestureCommit(null, 0, [state("a", 10)], "a", pose)).toBeNull();
  });

  it("moves only the dragged piece and clears its raw imported placement", () => {
    const states = [state("a", 10), state("b", 70)];
    const next = planGestureCommit(4, 4, states, "a", pose);
    expect(next).not.toBeNull();
    expect(next![0].pose).toEqual(pose);
    expect(next![0].rawOverride).toBeUndefined();
    expect(next![1]).toBe(states[1]);
    expect(states[0].pose).toEqual({ cx: 10, cy: 10, thetaRad: 0 }); // input untouched
  });
});
