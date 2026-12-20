import { describe, expect, it } from "vitest";
import {
  applyRigidPose,
  extractRigidPose,
  formatPlacementsJson12,
  normalizeAngleRad,
  round12,
  vertexCentroid,
} from "./rigid";
import { signedArea2D } from "./coords";
import type { CirclePieceDef, EditorPlacementState, Point2D, PolygonPieceDef } from "../types/nesting";

function procrustesResidual(p: Point2D[], q: Point2D[]): number {
  const pBar = vertexCentroid(p);
  const qBar = vertexCentroid(q);
  let c = 0;
  let s = 0;
  for (let i = 0; i < p.length; i++) {
    const px = p[i][0] - pBar[0];
    const py = p[i][1] - pBar[1];
    const qx = q[i][0] - qBar[0];
    const qy = q[i][1] - qBar[1];
    c += px * qx + py * qy;
    s += px * qy - py * qx;
  }
  const r = Math.hypot(c, s);
  const cos = c / r;
  const sin = s / r;
  let maxErr = 0;
  for (let i = 0; i < p.length; i++) {
    const px = p[i][0] - pBar[0];
    const py = p[i][1] - pBar[1];
    const hx = qBar[0] + cos * px - sin * py;
    const hy = qBar[1] + sin * px + cos * py;
    maxErr = Math.max(maxErr, Math.hypot(q[i][0] - hx, q[i][1] - hy));
  }
  return maxErr;
}

describe("rigid pose engine (zero drift, zero reflection, centroid-anchored)", () => {
  const asymmetricConcave: PolygonPieceDef = {
    id: "CONCAVE_TROUSER",
    quantity: 2,
    vertices: [
      [120, 40],
      [360, 35],
      [360, 85],
      [180, 95],
      [180, 210],
      [340, 215],
      [340, 265],
      [115, 260],
    ],
  };

  it("accumulates < 1e-11 mm Procrustes residual across 1,000 sequential random drags & rotations", () => {
    let state: EditorPlacementState = {
      instanceId: "inst_1",
      set_id: 1,
      piece_id: asymmetricConcave.id,
      pose: { cx: 450, cy: 320, thetaRad: 0 },
      locked: false,
    };

    const origArea = signedArea2D(asymmetricConcave.vertices);
    let seed = 1234567;
    const nextRand = () => {
      seed = (seed * 1664525 + 1013904223) >>> 0;
      return seed / 0xffffffff;
    };

    for (let step = 0; step < 1000; step++) {
      const dx = (nextRand() - 0.5) * 40;
      const dy = (nextRand() - 0.5) * 40;
      const dTheta = (nextRand() - 0.5) * Math.PI * 2;
      state = {
        ...state,
        pose: {
          cx: state.pose!.cx + dx,
          cy: state.pose!.cy + dy,
          thetaRad: normalizeAngleRad(state.pose!.thetaRad + dTheta),
        },
        rawOverride: undefined,
      };
    }

    const finalPlacement = applyRigidPose(asymmetricConcave, state);
    if (!finalPlacement.vertices) throw new Error("expected polygon placement");

    const residual = procrustesResidual(asymmetricConcave.vertices, finalPlacement.vertices);
    expect(residual).toBeLessThan(1e-11);
    // CCW winding (det = +1) preserved strictly
    expect(signedArea2D(finalPlacement.vertices)).toBeCloseTo(origArea, 6);
  });

  it("rotates around vertex centroid without translating centroid and matches CCW angle parity", () => {
    const cx = 600;
    const cy = 400;
    const pl90 = applyRigidPose(asymmetricConcave, {
      instanceId: "inst_rot",
      set_id: 1,
      piece_id: asymmetricConcave.id,
      pose: { cx, cy, thetaRad: Math.PI / 2 },
      locked: false,
    });
    if (!pl90.vertices) throw new Error("expected polygon");

    const cAfter = vertexCentroid(pl90.vertices);
    expect(cAfter[0]).toBeCloseTo(cx, 10);
    expect(cAfter[1]).toBeCloseTo(cy, 10);

    const extracted = extractRigidPose(asymmetricConcave, pl90);
    expect(extracted).not.toBeNull();
    expect(extracted!.cx).toBeCloseTo(cx, 10);
    expect(extracted!.cy).toBeCloseTo(cy, 10);
    expect(extracted!.thetaRad).toBeCloseTo(Math.PI / 2, 10);
  });

  it("handles large fabric roll coordinates (L = 12,000 mm) without 2^53 float overflow", () => {
    const largeX = 11999.123456789012;
    const rounded = round12(largeX);
    expect(Math.abs(rounded - largeX)).toBeLessThan(1e-11);
    expect(round12(12000.125)).toBe(12000.125);

    const json = formatPlacementsJson12({
      placements: [
        {
          set_id: 1,
          piece_id: "C1",
          center: [largeX, -0.0],
        },
      ],
    });
    expect(json).toMatch(/11999\.1234567890\d{2}/);
    expect(json).toContain("0.000000000000");
    expect(json).not.toContain("-0.000000000000");
    const parsed = JSON.parse(json) as { placements: Array<{ center: [number, number] }> };
    expect(Math.abs(parsed.placements[0].center[0] - largeX)).toBeLessThan(1e-11);
  });

  it("handles Circle pieces cleanly and returns pose=null for malformed external placements", () => {
    const circleDef: CirclePieceDef = { id: "BADGE", quantity: 1, radius: 45 };
    const circleState: EditorPlacementState = {
      instanceId: "c1",
      set_id: 1,
      piece_id: "BADGE",
      pose: { cx: 150.25, cy: 200.75, thetaRad: 1.23 },
      locked: false,
    };
    const pl = applyRigidPose(circleDef, circleState);
    expect(pl.center).toEqual([150.25, 200.75]);
    const extracted = extractRigidPose(circleDef, pl);
    expect(extracted).toEqual({ cx: 150.25, cy: 200.75, thetaRad: 0 });

    // Malformed external polygon with wrong vertex count -> pose: null
    const malformed = extractRigidPose(asymmetricConcave, {
      set_id: 1,
      piece_id: asymmetricConcave.id,
      vertices: [
        [0, 0],
        [10, 0],
        [10, 10],
      ],
    });
    expect(malformed).toBeNull();
  });
});
