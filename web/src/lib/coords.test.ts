import { describe, expect, it } from "vitest";
import {
  computeFitViewport,
  mathToSvg,
  pointInPolygon,
  polygonLabelPoint,
  polygonToSvgPoints,
  signedArea2D,
  svgToMath,
} from "./coords";
import type { Point2D } from "../types/nesting";

describe("coords +Y-up <-> SVG projection", () => {
  it("is an exact involution: svgToMath(mathToSvg(p, W), W) == p", () => {
    const W = 1500;
    const pts: Point2D[] = [
      [0, 0],
      [6000, 1500],
      [123.456789, 987.654321],
      [3000, 750],
    ];
    for (const p of pts) {
      const rt = svgToMath(mathToSvg(p, W), W);
      expect(rt[0]).toBeCloseTo(p[0], 12);
      expect(rt[1]).toBeCloseTo(p[1], 12);
    }
  });

  it("places math origin (0,0) at SVG bottom-left (0,W) and preserves un-mirrored L-shape chirality", () => {
    const W = 1500;
    expect(mathToSvg([0, 0], W)).toEqual([0, 1500]);
    expect(mathToSvg([100, 1500], W)).toEqual([100, 0]);

    // Asymmetric CCW L-shape in +Y-up math space
    const lShape: Point2D[] = [
      [0, 0],
      [40, 0],
      [40, 10],
      [10, 10],
      [10, 30],
      [0, 30],
    ];
    expect(signedArea2D(lShape)).toBeGreaterThan(0);

    // SVG Y points downward, so screen-space visual orientation preserves CCW without mirroring:
    // the vertical leg stays on the LEFT (x=0..10), horizontal foot stays at the BOTTOM (y_svg=W-10..W)
    const svgVerts = lShape.map((p) => mathToSvg(p, W));
    expect(svgVerts[0]).toEqual([0, 1500]); // bottom-left
    expect(svgVerts[1]).toEqual([40, 1500]); // bottom-right
    expect(svgVerts[5]).toEqual([0, 1470]); // top-left
    // Round-trip recovers exact positive CCW signed area
    const roundTripped = svgVerts.map((p) => svgToMath(p, W));
    expect(signedArea2D(roundTripped)).toBeCloseTo(signedArea2D(lShape), 12);

    const ptsStr = polygonToSvgPoints(lShape, W);
    expect(ptsStr.startsWith("0,1500 40,1500")).toBe(true);
  });

  it("computes fit viewport centered on sheet", () => {
    const vp = computeFitViewport(6000, 1500, 1200, 600);
    expect(vp.vbW).toBeGreaterThan(6000);
    expect(vp.vbH).toBeGreaterThan(1500);
    expect(vp.vbX + vp.vbW / 2).toBeCloseTo(3000, 6);
    expect(vp.vbY + vp.vbH / 2).toBeCloseTo(750, 6);
  });
});

describe("concave-safe label anchor", () => {
  it("returns an interior point for a C-shaped piece whose centroid lies in the notch", () => {
    const cShape: [number, number][] = [
      [0, 0],
      [240, 0],
      [240, 50],
      [60, 50],
      [60, 190],
      [240, 190],
      [240, 240],
      [0, 240],
    ];
    const centroid = cShape.reduce(
      (acc, [x, y]) => [acc[0] + x / cShape.length, acc[1] + y / cShape.length],
      [0, 0]
    ) as [number, number];
    expect(pointInPolygon(centroid, cShape)).toBe(false);
    expect(pointInPolygon(polygonLabelPoint(cShape), cShape)).toBe(true);
  });

  it("keeps the centroid for convex pieces", () => {
    const sq: [number, number][] = [
      [0, 0],
      [10, 0],
      [10, 10],
      [0, 10],
    ];
    expect(polygonLabelPoint(sq)).toEqual([5, 5]);
  });
});
