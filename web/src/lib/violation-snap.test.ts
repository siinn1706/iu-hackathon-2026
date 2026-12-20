import { describe, expect, it } from "vitest";
import {
  planViolationSnap,
  BOUNDS_SNAP_INSET_MM,
  SNAP_TARGET_CLEARANCE_MM,
  describeLockConflict,
  resolveViolationPlacement,
} from "./violation-snap";
import type { EditorPlacementState, InputSpec, ValidationReport, Violation } from "../types/nesting";

const input: InputSpec = {
  L: 500,
  W: 200,
  pieces: [
    {
      id: "SQ",
      quantity: 2,
      vertices: [
        [0, 0],
        [50, 0],
        [50, 50],
        [0, 50],
      ],
    },
  ],
};

function state(id: string, cx: number, cy: number, locked = false, set_id = 1): EditorPlacementState {
  return { instanceId: id, set_id, piece_id: "SQ", pose: { cx, cy, thetaRad: 0 }, locked };
}

function clearance(
  witness_a: [number, number],
  witness_b: [number, number],
  distance_mm: number
): Violation {
  return {
    kind: "ClearanceViolation",
    message: "gap",
    placement_index_a: 0,
    placement_index_b: 1,
    set_id_a: 1,
    piece_id_a: "SQ",
    set_id_b: 1,
    piece_id_b: "SQ",
    witness_a,
    witness_b,
    distance_mm,
  };
}

describe("one-click violation snap planning", () => {
  it("moves the unlocked piece away along the witness direction to the target clearance", () => {
    const states = [state("a", 100, 100), state("b", 150.5, 100)];
    const plan = planViolationSnap(clearance([125, 100], [125.5, 100], 0.5), input, states);
    expect(plan.ok).toBe(true);
    if (!plan.ok) return;
    expect(plan.instanceId).toBe("a");
    expect(plan.pose.cx).toBeCloseTo(100 - (SNAP_TARGET_CLEARANCE_MM - 0.5), 12);
    expect(plan.pose.cy).toBe(100);
  });

  it("moves piece b when piece a is locked", () => {
    const states = [state("a", 100, 100, true), state("b", 150.5, 100)];
    const plan = planViolationSnap(clearance([125, 100], [125.5, 100], 0.5), input, states);
    expect(plan.ok && plan.instanceId).toBe("b");
    if (plan.ok) expect(plan.pose.cx).toBeGreaterThan(150.5);
  });

  it("refuses zero-distance overlaps without producing NaN", () => {
    const states = [state("a", 100, 100), state("b", 120, 100)];
    const plan = planViolationSnap(clearance([110, 100], [110, 100], 0), input, states);
    expect(plan.ok).toBe(false);
    if (!plan.ok) expect(plan.reason).toMatch(/Overlapping/);
  });

  it("refuses when both pieces are locked", () => {
    const states = [state("a", 100, 100, true), state("b", 150.5, 100, true)];
    expect(planViolationSnap(clearance([125, 100], [125.5, 100], 0.5), input, states).ok).toBe(false);
  });

  it("clamps an out-of-bounds piece inside the sheet with the border inset", () => {
    const states = [state("a", 10, 100)]; // bbox x in [-15, 35]
    const v: Violation = {
      ...clearance([-15, 100], [0, 100], 15),
      kind: "OutOfBounds",
      placement_index_b: null,
      piece_id_b: null,
      set_id_b: null,
    };
    const plan = planViolationSnap(v, input, states);
    expect(plan.ok).toBe(true);
    if (plan.ok) expect(plan.pose.cx - 25).toBeCloseTo(BOUNDS_SNAP_INSET_MM, 12);
  });

  it("aligns an exact-fit piece flush to the sheet origin", () => {
    const exact: InputSpec = { ...input, W: 50 };
    const states = [state("a", 100, 24)]; // bbox y in [-1, 49], height == W
    const v: Violation = {
      ...clearance([100, -1], [100, 0], 1),
      kind: "OutOfBounds",
      placement_index_b: null,
      piece_id_b: null,
      set_id_b: null,
    };
    const plan = planViolationSnap(v, exact, states);
    expect(plan.ok).toBe(true);
    if (plan.ok) expect(plan.pose.cy).toBeCloseTo(25, 12);
  });

  it("refuses a clearance snap when an index now names the same piece of another set", () => {
    // A report indexing the locked subset: index 0 was the locked set-2 piece, but in the
    // full layout index 0 is the unlocked set-1 instance of the same piece.
    const states = [state("a", 100, 100, false, 1), state("b", 150.5, 100, true, 2)];
    const v: Violation = { ...clearance([125, 100], [125.5, 100], 0.5), set_id_a: 2, set_id_b: 2 };
    const plan = planViolationSnap(v, input, states);
    expect(plan.ok).toBe(false);
    if (!plan.ok) expect(plan.reason).toMatch(/Layout changed/);
  });

  it("refuses a bounds snap when the indexed piece belongs to another set", () => {
    const states = [state("a", 10, 100, false, 1)];
    const v: Violation = {
      ...clearance([-15, 100], [0, 100], 15),
      kind: "OutOfBounds",
      set_id_a: 3,
      placement_index_b: null,
      piece_id_b: null,
      set_id_b: null,
    };
    expect(planViolationSnap(v, input, states).ok).toBe(false);
  });
});

describe("violation placement resolution", () => {
  const states = [state("a", 100, 100, false, 1), state("b", 150, 100, true, 2)];

  it("resolves an index whose set and piece still match", () => {
    const v: Violation = { ...clearance([0, 0], [1, 1], 1), placement_index_a: 1, set_id_a: 2 };
    expect(resolveViolationPlacement(v, states)?.instanceId).toBe("b");
  });

  it("rejects an index whose set no longer matches", () => {
    const v: Violation = { ...clearance([0, 0], [1, 1], 1), placement_index_a: 0, set_id_a: 2 };
    expect(resolveViolationPlacement(v, states)).toBeUndefined();
  });

  it("rejects missing and out-of-range indices", () => {
    const base = clearance([0, 0], [1, 1], 1);
    expect(resolveViolationPlacement({ ...base, placement_index_a: null }, states)).toBeUndefined();
    expect(resolveViolationPlacement({ ...base, placement_index_a: 5 }, states)).toBeUndefined();
  });
});

describe("locked-placement conflict banner", () => {
  const report = (n: number): Pick<ValidationReport, "violations"> => ({
    violations: Array.from({ length: n }, () => clearance([0, 0], [1, 1], 1)),
  });

  it("keeps the server message when no report is attached", () => {
    expect(describeLockConflict("conflict", undefined)).toBe("conflict");
    expect(describeLockConflict("conflict", report(0))).toBe("conflict");
  });

  it("summarises the locked-subset violations without exposing their indices", () => {
    expect(describeLockConflict("conflict", report(1))).toBe(
      "conflict (1 violation among locked pieces; see the violation list)"
    );
    expect(describeLockConflict("conflict", report(3))).toMatch(/3 violations among locked pieces/);
  });
});
