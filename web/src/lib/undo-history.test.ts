import { describe, expect, it } from "vitest";
import { redoStep, undoStep } from "./undo-history";

describe("undo history", () => {
  it("undo then redo returns to the layout that was undone", () => {
    const undo = undoStep(["solved", "nudged"], [], "snapped", 50)!;
    expect(undo.restored).toBe("nudged");
    expect(undo.past).toEqual(["solved"]);
    expect(undo.future).toEqual(["snapped"]);

    const redo = redoStep(undo.past, undo.future, undo.restored, 50)!;
    expect(redo.restored).toBe("snapped");
    expect(redo.past).toEqual(["solved", "nudged"]);
    expect(redo.future).toEqual([]);
  });

  it("returns null when there is nothing to step to", () => {
    expect(undoStep([], ["x"], "cur", 50)).toBeNull();
    expect(redoStep(["x"], [], "cur", 50)).toBeNull();
  });

  it("caps both stacks at the history limit", () => {
    const undo = undoStep(["a", "b"], ["f1", "f2", "f3"], "cur", 3)!;
    expect(undo.future).toEqual(["cur", "f1", "f2"]);
    const redo = redoStep(["p1", "p2", "p3"], ["n"], "cur", 3)!;
    expect(redo.past).toEqual(["p2", "p3", "cur"]);
  });

  it("does not mutate its inputs", () => {
    const past = ["a"];
    const future = ["b"];
    undoStep(past, future, "c", 50);
    redoStep(past, future, "c", 50);
    expect(past).toEqual(["a"]);
    expect(future).toEqual(["b"]);
  });
});
