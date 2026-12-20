import type { Point2D } from "../types/nesting";

export interface ViewportState {
  /** SVG viewBox origin X */
  vbX: number;
  /** SVG viewBox origin Y */
  vbY: number;
  /** SVG viewBox width in mm */
  vbW: number;
  /** SVG viewBox height in mm */
  vbH: number;
}

/**
 * Maps official +Y-up sheet math coordinates [0..L, 0..W] into SVG +Y-down coordinates
 * so (0, 0) appears at bottom-left, +X points right, and +Y points up without flipping text
 * or mirroring polygon chirality.
 */
export function mathToSvg(p: Point2D, sheetW: number): Point2D {
  return [p[0], sheetW - p[1]];
}

/** Inverse mapping from SVG +Y-down coordinates back to official +Y-up math coordinates. */
export function svgToMath(p: Point2D, sheetW: number): Point2D {
  return [p[0], sheetW - p[1]];
}

export function polygonToSvgPoints(vertices: Point2D[], sheetW: number): string {
  return vertices
    .map(([x, y]) => {
      const [sx, sy] = mathToSvg([x, y], sheetW);
      return `${sx},${sy}`;
    })
    .join(" ");
}

export function signedArea2D(vertices: Point2D[]): number {
  let sum = 0;
  const n = vertices.length;
  for (let i = 0; i < n; i++) {
    const a = vertices[i];
    const b = vertices[(i + 1) % n];
    sum += a[0] * b[1] - b[0] * a[1];
  }
  return 0.5 * sum;
}

export function computeFitViewport(
  sheetL: number,
  sheetW: number,
  containerWidth: number,
  containerHeight: number,
  paddingFraction = 0.08
): ViewportState {
  const safeL = Math.max(sheetL, 1);
  const safeW = Math.max(sheetW, 1);
  const aspect = Math.max(containerWidth, 1) / Math.max(containerHeight, 1);
  const padX = safeL * paddingFraction;
  const padY = safeW * paddingFraction;
  const contentW = safeL + 2 * padX;
  const contentH = safeW + 2 * padY;

  let vbW = contentW;
  let vbH = contentH;
  if (contentW / contentH < aspect) {
    vbW = contentH * aspect;
  } else {
    vbH = contentW / aspect;
  }

  const vbX = safeL * 0.5 - vbW * 0.5;
  const vbY = safeW * 0.5 - vbH * 0.5;
  return { vbX, vbY, vbW, vbH };
}

export function zoomViewportAroundPoint(
  vp: ViewportState,
  anchorSvg: Point2D,
  factor: number,
  sheetL: number,
  sheetW: number
): ViewportState {
  const minDim = Math.max(20, Math.min(sheetL, sheetW) * 0.01);
  const maxDim = Math.max(sheetL, sheetW) * 4.0;
  const nextW = Math.min(Math.max(vp.vbW * factor, minDim), maxDim);
  const actualFactor = nextW / vp.vbW;
  const nextH = vp.vbH * actualFactor;

  const rx = (anchorSvg[0] - vp.vbX) / vp.vbW;
  const ry = (anchorSvg[1] - vp.vbY) / vp.vbH;
  return {
    vbX: anchorSvg[0] - rx * nextW,
    vbY: anchorSvg[1] - ry * nextH,
    vbW: nextW,
    vbH: nextH,
  };
}
