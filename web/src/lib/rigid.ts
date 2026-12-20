import type {
  AngleWindowDeg,
  BenchFileRecord,
  BenchSummary,
  EditorPlacementState,
  InputSpec,
  ObstacleZone,
  OutputSpec,
  PieceDef,
  Placement,
  Point2D,
  ProvenanceStats,
  RigidPose,
} from "../types/nesting";
import { isCirclePiece, isCirclePlacement } from "../types/nesting";
import { signedArea2D } from "./coords";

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
 * non-finite coords / mirrored (CW) or degenerate placements so external files remain viewable diagnostically.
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
  // A proper rotation preserves CCW orientation; a mirrored (CW) or degenerate placement
  // can never be a valid SO(2) image, matching the Rust checker's orientation guard.
  if (!(signedArea2D(q) > 0)) return null;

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

/** Max per-vertex deviation (mm) for a solver placement to be recognised as a locked target. */
const LOCK_MATCH_TOL_MM = 1e-5;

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
          Math.hypot(lt.center[0] - pl.center[0], lt.center[1] - pl.center[1]) <=
          LOCK_MATCH_TOL_MM
        ) {
          usedLocked.add(i);
          return true;
        }
      } else if (!isCirclePlacement(lt) && !isCirclePlacement(pl)) {
        if (
          lt.vertices.length === pl.vertices.length &&
          lt.vertices.length > 0 &&
          lt.vertices.every(
            (v, k) =>
              Math.hypot(v[0] - pl.vertices[k][0], v[1] - pl.vertices[k][1]) <= LOCK_MATCH_TOL_MM
          )
        ) {
          usedLocked.add(i);
          return true;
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
 * for manual interactive arrangement. Poses are vertex-centroid anchored, so the
 * clamp accounts for the centroid's offset inside the piece's bounding box: an
 * asymmetric piece is kept fully on the sheet whenever it fits at all.
 */
export function createNewCompleteSet(
  input: InputSpec,
  existing: EditorPlacementState[]
): EditorPlacementState[] {
  const maxSetId = existing.reduce((acc, s) => Math.max(acc, s.set_id), 0);
  const nextSetId = maxSetId + 1;
  const added: EditorPlacementState[] = [];
  const margin = 2;

  let cursorX = Math.max(50, input.L * 0.65);
  let cursorY = Math.max(50, input.W * 0.2);

  for (const piece of input.pieces) {
    // Extents of the piece's bounding box measured from its pose anchor (vertex centroid).
    let left: number;
    let right: number;
    let below: number;
    let above: number;
    if (isCirclePiece(piece)) {
      left = right = below = above = piece.radius;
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
      const [pcx, pcy] = vertexCentroid(piece.vertices);
      left = pcx - minX;
      right = maxX - pcx;
      below = pcy - minY;
      above = maxY - pcy;
    }
    const w = Math.max(left + right, 10);
    const h = Math.max(below + above, 10);

    for (let copy = 0; copy < piece.quantity; copy++) {
      if (cursorX + w > input.L - 10) {
        cursorX = Math.max(20, input.L * 0.5);
        cursorY += h + 15;
      }
      if (cursorY + h > input.W - 10) {
        cursorY = 20;
      }
      const cx = clampAnchor(cursorX + left, left, right, input.L, margin);
      const cy = clampAnchor(cursorY + below, below, above, input.W, margin);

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

/**
 * Clamps a pose anchor so `[anchor - before, anchor + after]` lies within `[margin, dim - margin]`
 * (or within `[0, dim]` when the margin does not fit). Pieces larger than the sheet are centred.
 */
function clampAnchor(
  desired: number,
  before: number,
  after: number,
  dim: number,
  margin: number
): number {
  const extent = before + after;
  const m = extent + 2 * margin <= dim ? margin : Math.max(0, (dim - extent) / 2);
  const lo = before + m;
  const hi = dim - after - m;
  if (lo > hi) return (dim - extent) / 2 + before;
  return Math.min(Math.max(desired, lo), hi);
}

/**
 * Renumbers positive `set_id`s to the contiguous range `1..=n`, preserving their relative
 * order. Non-positive IDs are left untouched so the checker still reports them as invalid
 * instead of having them silently masked. Returns the original array when nothing changes.
 */
export function renumberSetIdsContiguous<T extends { set_id: number }>(items: T[]): T[] {
  const positive = Array.from(new Set(items.map((s) => s.set_id).filter((id) => id >= 1))).sort(
    (a, b) => a - b
  );
  const remap = new Map<number, number>();
  positive.forEach((id, idx) => remap.set(id, idx + 1));
  let changed = false;
  const next = items.map((item) => {
    const mapped = remap.get(item.set_id);
    if (mapped === undefined || mapped === item.set_id) return item;
    changed = true;
    return { ...item, set_id: mapped };
  });
  return changed ? next : items;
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

/* ------------------------------------------------------------------------------------------ */
/* Upload boundary validation                                                                  */
/* ------------------------------------------------------------------------------------------ */

/** Maximum accepted size of any user-uploaded JSON file. */
export const MAX_UPLOAD_BYTES = 10 * 1024 * 1024;

/**
 * Structural limits mirrored from the Rust model so malformed files are rejected before they
 * reach React state. Geometric validity (simplicity, clearance, rigid fit) stays with the Rust
 * checker behind `POST /api/validate`.
 */
export const INPUT_LIMITS = {
  maxSheetDim: 1_000_000,
  maxPieceTypes: 30,
  maxTotalQty: 40,
  minPolyVertices: 3,
  maxPolyVertices: 256,
  maxCoordAbs: 1e7,
  maxRadius: 500_000,
  maxForbiddenZones: 64,
  maxAngleWindows: 16,
  minAngleDeg: -360,
  maxAngleDeg: 720,
} as const;

const MAX_PLACEMENTS = 100_000;
const MAX_PLACEMENT_VERTICES = 4_096;
const MAX_BENCH_RECORDS = 100_000;
const MAX_FILE_NAME_LEN = 512;

/** Rejects a file whose size exceeds {@link MAX_UPLOAD_BYTES} before it is read into memory. */
export function assertUploadSize(file: { size: number; name: string }): void {
  if (!Number.isFinite(file.size) || file.size > MAX_UPLOAD_BYTES) {
    const mb = (file.size / (1024 * 1024)).toFixed(1);
    throw new Error(`${file.name} is ${mb} MB; uploads are limited to 10 MB`);
  }
}

class UploadSchemaError extends Error {
  constructor(path: string, message: string) {
    super(`${path}: ${message}`);
    this.name = "UploadSchemaError";
  }
}

function isRecord(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

function readObject(v: unknown, path: string): Record<string, unknown> {
  if (!isRecord(v)) throw new UploadSchemaError(path, "expected an object");
  return v;
}

function readArray(v: unknown, path: string, min: number, max: number): unknown[] {
  if (!Array.isArray(v)) throw new UploadSchemaError(path, "expected an array");
  if (v.length < min || v.length > max) {
    throw new UploadSchemaError(path, `expected ${min}..=${max} entries, got ${v.length}`);
  }
  return v;
}

function readFinite(v: unknown, path: string, min = -Infinity, max = Infinity): number {
  if (typeof v !== "number" || !Number.isFinite(v)) {
    throw new UploadSchemaError(path, "expected a finite number");
  }
  if (v < min || v > max) {
    throw new UploadSchemaError(path, `value ${v} outside [${min}, ${max}]`);
  }
  return v;
}

function readInteger(v: unknown, path: string, min: number, max: number): number {
  const n = readFinite(v, path, min, max);
  if (!Number.isSafeInteger(n)) throw new UploadSchemaError(path, "expected an integer");
  return n;
}

function readString(v: unknown, path: string, maxLen: number): string {
  if (typeof v !== "string") throw new UploadSchemaError(path, "expected a string");
  if (v.length > maxLen) throw new UploadSchemaError(path, `string longer than ${maxLen}`);
  return v;
}

function readPoint(v: unknown, path: string): Point2D {
  const arr = readArray(v, path, 2, 2);
  const lim = INPUT_LIMITS.maxCoordAbs;
  return [readFinite(arr[0], `${path}[0]`, -lim, lim), readFinite(arr[1], `${path}[1]`, -lim, lim)];
}

function readPointList(v: unknown, path: string, min: number, max: number): Point2D[] {
  return readArray(v, path, min, max).map((p, i) => readPoint(p, `${path}[${i}]`));
}

function readAngleWindows(v: unknown, path: string): AngleWindowDeg[] {
  const { maxAngleWindows, minAngleDeg, maxAngleDeg } = INPUT_LIMITS;
  return readArray(v, path, 1, maxAngleWindows).map((w, i) => {
    const wp = `${path}[${i}]`;
    const arr = readArray(w, wp, 2, 2);
    const lo = readFinite(arr[0], `${wp}[0]`, minAngleDeg, maxAngleDeg);
    const hi = readFinite(arr[1], `${wp}[1]`, minAngleDeg, maxAngleDeg);
    // `hi < lo` wraps through 0° (e.g. [357, 3]); the normalized span must stay within one turn.
    const span = hi < lo ? hi + 360 - lo : hi - lo;
    if (!(span >= 0 && span <= 360)) {
      throw new UploadSchemaError(wp, `window span ${span}° outside [0, 360]`);
    }
    return [lo, hi];
  });
}

function readObstacleZone(v: unknown, path: string): ObstacleZone {
  const o = readObject(v, path);
  const hasVertices = o.vertices !== undefined;
  const hasCircle = o.center !== undefined || o.radius !== undefined;
  if (hasVertices === hasCircle) {
    throw new UploadSchemaError(path, "expected exactly one of `vertices` or `center` + `radius`");
  }
  if (hasVertices) {
    const { minPolyVertices, maxPolyVertices } = INPUT_LIMITS;
    return { vertices: readPointList(o.vertices, `${path}.vertices`, minPolyVertices, maxPolyVertices) };
  }
  const center = readPoint(o.center, `${path}.center`);
  const radius = readFinite(o.radius, `${path}.radius`, 0, INPUT_LIMITS.maxRadius);
  if (radius <= 0) throw new UploadSchemaError(`${path}.radius`, "must be > 0");
  return { center, radius };
}

/**
 * Deep structural validation of an uploaded `input.json`. Returns a freshly-built `InputSpec`
 * containing only known fields; throws with a JSON-path message on the first defect.
 */
export function validateUploadedInputSpec(raw: unknown): InputSpec {
  const L = INPUT_LIMITS;
  const o = readObject(raw, "input");
  const sheetL = readFinite(o.L, "input.L", 1, L.maxSheetDim);
  const sheetW = readFinite(o.W, "input.W", 1, L.maxSheetDim);
  const rawPieces = readArray(o.pieces, "input.pieces", 1, L.maxPieceTypes);

  const seen = new Set<string>();
  let totalQty = 0;
  const pieces: PieceDef[] = rawPieces.map((rp, i) => {
    const path = `input.pieces[${i}]`;
    const p = readObject(rp, path);
    const id = readString(p.id, `${path}.id`, MAX_FILE_NAME_LEN);
    if (id.trim().length === 0) throw new UploadSchemaError(`${path}.id`, "must be non-empty");
    if (seen.has(id)) throw new UploadSchemaError(`${path}.id`, `duplicate piece id '${id}'`);
    seen.add(id);
    const quantity = readInteger(p.quantity, `${path}.quantity`, 1, L.maxTotalQty);
    totalQty += quantity;
    if (totalQty > L.maxTotalQty) {
      throw new UploadSchemaError(`${path}.quantity`, `total quantity per set exceeds ${L.maxTotalQty}`);
    }
    const hasVertices = p.vertices !== undefined;
    const hasRadius = p.radius !== undefined;
    if (hasVertices === hasRadius) {
      throw new UploadSchemaError(path, "expected exactly one of `vertices` or `radius`");
    }
    const allowed =
      p.allowed_angles_deg === undefined || p.allowed_angles_deg === null
        ? undefined
        : readAngleWindows(p.allowed_angles_deg, `${path}.allowed_angles_deg`);
    if (hasVertices) {
      const vertices = readPointList(p.vertices, `${path}.vertices`, L.minPolyVertices, L.maxPolyVertices);
      return allowed ? { id, quantity, vertices, allowed_angles_deg: allowed } : { id, quantity, vertices };
    }
    const radius = readFinite(p.radius, `${path}.radius`, 0, L.maxRadius);
    if (radius <= 0) throw new UploadSchemaError(`${path}.radius`, "must be > 0");
    return allowed ? { id, quantity, radius, allowed_angles_deg: allowed } : { id, quantity, radius };
  });

  const spec: InputSpec = { L: sheetL, W: sheetW, pieces };
  if (o.forbidden_zones !== undefined && o.forbidden_zones !== null) {
    const zones = readArray(o.forbidden_zones, "input.forbidden_zones", 0, L.maxForbiddenZones).map(
      (z, i) => readObstacleZone(z, `input.forbidden_zones[${i}]`)
    );
    if (zones.length > 0) spec.forbidden_zones = zones;
  }
  return spec;
}

/**
 * Structural validation of an uploaded `placements.json`. Positive or non-positive integer
 * `set_id`s are passed through unchanged so the Rust checker can report invalid IDs.
 */
export function validateUploadedOutputSpec(raw: unknown): OutputSpec {
  const o = readObject(raw, "output");
  const rawPlacements = readArray(o.placements, "output.placements", 0, MAX_PLACEMENTS);
  const placements: Placement[] = rawPlacements.map((rp, i) => {
    const path = `output.placements[${i}]`;
    const p = readObject(rp, path);
    const set_id = readInteger(p.set_id, `${path}.set_id`, -Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER);
    const piece_id = readString(p.piece_id, `${path}.piece_id`, MAX_FILE_NAME_LEN);
    const hasVertices = p.vertices !== undefined;
    const hasCenter = p.center !== undefined;
    if (hasVertices === hasCenter) {
      throw new UploadSchemaError(path, "expected exactly one of `vertices` or `center`");
    }
    if (hasVertices) {
      return {
        set_id,
        piece_id,
        vertices: readPointList(p.vertices, `${path}.vertices`, 1, MAX_PLACEMENT_VERTICES),
      };
    }
    return { set_id, piece_id, center: readPoint(p.center, `${path}.center`) };
  });
  return { placements };
}

function readBenchRecord(v: unknown, path: string): BenchFileRecord {
  const r = readObject(v, path);
  const num = (key: string) => readFinite(r[key], `${path}.${key}`);
  if (typeof r.valid !== "boolean") throw new UploadSchemaError(`${path}.valid`, "expected a boolean");
  return {
    file_name: readString(r.file_name, `${path}.file_name`, MAX_FILE_NAME_LEN),
    piece_types: num("piece_types"),
    pieces_per_set: num("pieces_per_set"),
    max_vertices: num("max_vertices"),
    set_area_mm2: num("set_area_mm2"),
    n_max: num("n_max"),
    complete_sets: num("complete_sets"),
    wasted_area_mm2: num("wasted_area_mm2"),
    utilization_pct: num("utilization_pct"),
    elapsed_ms: num("elapsed_ms"),
    valid: r.valid,
  };
}

/** Deep validation of an imported benchmark summary (CLI `bench.json` or exported preset). */
export function validateUploadedBenchSummary(raw: unknown): BenchSummary {
  const o = readObject(raw, "bench");
  const num = (key: string) => readFinite(o[key], `bench.${key}`);
  const records = readArray(o.records, "bench.records", 0, MAX_BENCH_RECORDS).map((r, i) =>
    readBenchRecord(r, `bench.records[${i}]`)
  );
  const summary: BenchSummary = {
    files_evaluated: num("files_evaluated"),
    valid_count: num("valid_count"),
    invalid_count: num("invalid_count"),
    total_sets: num("total_sets"),
    mean_sets: num("mean_sets"),
    mean_utilization_pct: num("mean_utilization_pct"),
    median_utilization_pct: num("median_utilization_pct"),
    mean_wasted_area_mm2: num("mean_wasted_area_mm2"),
    p50_ms: num("p50_ms"),
    p95_ms: num("p95_ms"),
    max_ms: num("max_ms"),
    seed: num("seed"),
    timeout_ms: num("timeout_ms"),
    records,
  };
  if (o.job_id !== undefined && o.job_id !== null) {
    summary.job_id = readInteger(o.job_id, "bench.job_id", 0, Number.MAX_SAFE_INTEGER);
  }
  return summary;
}
