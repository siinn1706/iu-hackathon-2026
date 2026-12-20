import type {
  EditorPlacementState,
  InputSpec,
  OutputSpec,
  PieceDef,
  Placement,
  Point2D,
  ProvenanceStats,
  RigidPose,
} from "../types/nesting";
import { isCirclePiece, isCirclePlacement } from "../types/nesting";

const TWO_PI = Math.PI * 2;
let instanceSeq = 1;

export function nextInstanceId(): string {
  return `inst_${instanceSeq++}`;
}

export function normalizeAngleRad(theta: number): number {
  if (!Number.isFinite(theta)) return 0;
  let a = theta % TWO_PI;
  if (a < 0) a += TWO_PI;
  if (Math.abs(a - TWO_PI) < 1e-12) a = 0;
  return Object.is(a, -0) ? 0 : a;
}

export function radToDeg(rad: number): number {
  return (normalizeAngleRad(rad) * 180) / Math.PI;
}

export function degToRad(deg: number): number {
  return normalizeAngleRad((deg * Math.PI) / 180);
}

/**
 * Finite-guarded 12-decimal rounding using toFixed(12) to prevent IEEE-754 2^53 overflow
 * on large sheet coordinates (e.g. L = 12,000 mm).
 */
export function round12(v: number): number {
  if (!Number.isFinite(v)) {
    throw new Error(`Non-finite coordinate: ${v}`);
  }
  if (Math.abs(v) < 0.5e-12) return 0;
  const n = Number(v.toFixed(12));
  return Object.is(n, -0) ? 0 : n;
}

export function formatCoord12String(v: number): string {
  if (!Number.isFinite(v)) {
    throw new Error(`Non-finite coordinate: ${v}`);
  }
  const clean = Math.abs(v) < 0.5e-12 ? 0 : v;
  const s = clean.toFixed(12);
  return s === "-0.000000000000" ? "0.000000000000" : s;
}

export function vertexCentroid(vertices: Point2D[]): Point2D {
  if (vertices.length === 0) return [0, 0];
  let sx = 0;
  let sy = 0;
  for (const [x, y] of vertices) {
    sx += x;
    sy += y;
  }
  return [sx / vertices.length, sy / vertices.length];
}

/**
 * Recovers canonical centroid-anchored SO(2) rigid pose { cx, cy, thetaRad }
 * matching the Rust exact checker. Returns null on unknown shape / mismatched vertex count /
 * non-finite coords / degenerate reflection so external files remain viewable diagnostically.
 */
export function extractRigidPose(
  pieceDef: PieceDef | undefined,
  placement: Placement
): RigidPose | null {
  if (!pieceDef) return null;

  if (isCirclePiece(pieceDef)) {
    if (!isCirclePlacement(placement)) return null;
    const [cx, cy] = placement.center;
    if (!Number.isFinite(cx) || !Number.isFinite(cy)) return null;
    return { cx, cy, thetaRad: 0 };
  }

  if (isCirclePlacement(placement)) return null;
  const p = pieceDef.vertices;
  const q = placement.vertices;
  if (!Array.isArray(q) || q.length !== p.length || p.length < 3) return null;

  for (const [x, y] of q) {
    if (!Number.isFinite(x) || !Number.isFinite(y)) return null;
  }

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
  if (!Number.isFinite(r) || r <= 1e-15) return null;

  return {
    cx: qBar[0],
    cy: qBar[1],
    thetaRad: normalizeAngleRad(Math.atan2(s, c)),
  };
}

/**
 * Synthesizes exact SO(2) (det = +1) coordinates freshly from canonical input P_i
 * around vertex centroid P_bar, eliminating cumulative floating-point drift.
 */
export function applyRigidPose(
  pieceDef: PieceDef | undefined,
  state: EditorPlacementState
): Placement {
  if (state.rawOverride) {
    return state.rawOverride;
  }
  if (!pieceDef || !state.pose) {
    throw new Error(`Cannot synthesize placement for '${state.piece_id}' without pose or definition`);
  }

  const { cx, cy, thetaRad } = state.pose;
  if (isCirclePiece(pieceDef)) {
    return {
      set_id: state.set_id,
      piece_id: state.piece_id,
      center: [round12(cx), round12(cy)],
    };
  }

  const pBar = vertexCentroid(pieceDef.vertices);
  const cos = Math.cos(thetaRad);
  const sin = Math.sin(thetaRad);
  const vertices: Point2D[] = pieceDef.vertices.map(([px, py]) => {
    const dx = px - pBar[0];
    const dy = py - pBar[1];
    return [round12(cx + cos * dx - sin * dy), round12(cy + sin * dx + cos * dy)];
  });

  return {
    set_id: state.set_id,
    piece_id: state.piece_id,
    vertices,
  };
}

export function buildEditorStatesFromOutput(
  input: InputSpec,
  output: OutputSpec,
  lockedTargets?: Placement[]
): EditorPlacementState[] {
  const pieceMap = new Map<string, PieceDef>();
  for (const p of input.pieces) {
    pieceMap.set(p.id, p);
  }

  const usedLocked = new Set<number>();
  const matchesLocked = (pl: Placement): boolean => {
    if (!lockedTargets || lockedTargets.length === 0) return false;
    for (let i = 0; i < lockedTargets.length; i++) {
      if (usedLocked.has(i)) continue;
      const lt = lockedTargets[i];
      if (lt.set_id !== pl.set_id || lt.piece_id !== pl.piece_id) continue;
      if (isCirclePlacement(lt) && isCirclePlacement(pl)) {
        if (
          Math.hypot(lt.center[0] - pl.center[0], lt.center[1] - pl.center[1]) <= 1e-5
        ) {
          usedLocked.add(i);
          return true;
        }
      } else if (!isCirclePlacement(lt) && !isCirclePlacement(pl)) {
        if (lt.vertices.length === pl.vertices.length && lt.vertices.length > 0) {
          const d0 = Math.hypot(
            lt.vertices[0][0] - pl.vertices[0][0],
            lt.vertices[0][1] - pl.vertices[0][1]
          );
          if (d0 <= 1e-5) {
            usedLocked.add(i);
            return true;
          }
        }
      }
    }
    return false;
  };

  return output.placements.map((pl) => {
    const def = pieceMap.get(pl.piece_id);
    const pose = extractRigidPose(def, pl);
    return {
      instanceId: nextInstanceId(),
      set_id: pl.set_id,
      piece_id: pl.piece_id,
      pose,
      locked: matchesLocked(pl),
      rawOverride: pl,
    };
  });
}

export function editorStatesToOutput(
  input: InputSpec,
  states: EditorPlacementState[]
): OutputSpec {
  const pieceMap = new Map<string, PieceDef>();
  for (const p of input.pieces) {
    pieceMap.set(p.id, p);
  }
  const placements: Placement[] = states.map((s) =>
    applyRigidPose(pieceMap.get(s.piece_id), s)
  );
  return { placements };
}

/**
 * Formats OutputSpec into competition-compliant JSON with exact 12-decimal numeric tokens.
 */
export function formatPlacementsJson12(output: OutputSpec): string {
  const lines: string[] = ['{', '  "placements": ['];
  output.placements.forEach((pl, idx) => {
    const comma = idx + 1 < output.placements.length ? "," : "";
    const idJson = JSON.stringify(pl.piece_id);
    if (isCirclePlacement(pl)) {
      const cx = formatCoord12String(pl.center[0]);
      const cy = formatCoord12String(pl.center[1]);
      lines.push(
        `    {"set_id": ${pl.set_id}, "piece_id": ${idJson}, "center": [${cx}, ${cy}]}${comma}`
      );
    } else {
      const verts = pl.vertices
        .map(([x, y]) => `[${formatCoord12String(x)}, ${formatCoord12String(y)}]`)
        .join(", ");
      lines.push(
        `    {"set_id": ${pl.set_id}, "piece_id": ${idJson}, "vertices": [${verts}]}${comma}`
      );
    }
  });
  lines.push("  ]", "}");
  return lines.join("\n");
}

/**
 * Creates a brand-new complete set staged inside the right/top margin of the sheet
 * for manual interactive arrangement.
 */
export function createNewCompleteSet(
  input: InputSpec,
  existing: EditorPlacementState[]
): EditorPlacementState[] {
  const maxSetId = existing.reduce((acc, s) => Math.max(acc, s.set_id), 0);
  const nextSetId = maxSetId + 1;
  const added: EditorPlacementState[] = [];

  let cursorX = Math.max(50, input.L * 0.65);
  let cursorY = Math.max(50, input.W * 0.2);

  for (const piece of input.pieces) {
    let w = 80;
    let h = 80;
    if (isCirclePiece(piece)) {
      w = piece.radius * 2;
      h = piece.radius * 2;
    } else {
      let minX = Infinity;
      let maxX = -Infinity;
      let minY = Infinity;
      let maxY = -Infinity;
      for (const [x, y] of piece.vertices) {
        if (x < minX) minX = x;
        if (x > maxX) maxX = x;
        if (y < minY) minY = y;
        if (y > maxY) maxY = y;
      }
      w = Math.max(maxX - minX, 10);
      h = Math.max(maxY - minY, 10);
    }

    for (let copy = 0; copy < piece.quantity; copy++) {
      if (cursorX + w > input.L - 10) {
        cursorX = Math.max(20, input.L * 0.5);
        cursorY += h + 15;
      }
      if (cursorY + h > input.W - 10) {
        cursorY = Math.min(Math.max(h * 0.5 + 5, 20), input.W - h * 0.5 - 5);
      }
      const cx = Math.min(Math.max(cursorX + w * 0.5, w * 0.5 + 2), input.L - w * 0.5 - 2);
      const cy = Math.min(Math.max(cursorY + h * 0.5, h * 0.5 + 2), input.W - h * 0.5 - 2);

      added.push({
        instanceId: nextInstanceId(),
        set_id: nextSetId,
        piece_id: piece.id,
        pose: { cx, cy, thetaRad: 0 },
        locked: false,
      });
      cursorX += w + 15;
    }
  }

  return added;
}

export function createInitialProvenance(detail = "Loaded sample pattern fixture"): ProvenanceStats {
  return {
    mode: "AI Auto-Nested",
    manualEdits: 0,
    events: [
      {
        timestamp: new Date().toISOString(),
        actor: "AI",
        action: "Session Initialized",
        detail,
      },
    ],
  };
}

export function recordProvenanceEvent(
  prev: ProvenanceStats,
  actor: "AI" | "Human" | "Import",
  action: string,
  detail: string
): ProvenanceStats {
  const nextManualEdits = actor === "Human" ? prev.manualEdits + 1 : prev.manualEdits;
  const nextMode =
    actor === "Human"
      ? "Human-Guided HITL"
      : actor === "Import"
        ? "External Import"
        : nextManualEdits > 0
          ? "Human-Guided HITL"
          : "AI Auto-Nested";

  const nextEvents = [
    {
      timestamp: new Date().toISOString(),
      actor,
      action,
      detail,
    },
    ...prev.events,
  ].slice(0, 60);

  return {
    mode: nextMode,
    manualEdits: nextManualEdits,
    events: nextEvents,
  };
}
