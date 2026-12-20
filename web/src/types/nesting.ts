export type Point2D = [number, number];

/** Inclusive `[lo_deg, hi_deg]` rotation window; `hi < lo` wraps through 0° (e.g. `[357, 3]`). */
export type AngleWindowDeg = [number, number];

export interface PolygonPieceDef {
  id: string;
  quantity: number;
  vertices: Point2D[];
  radius?: undefined;
  /** Optional grainline rotation windows (1..=16). Ignored by the checker for circles. */
  allowed_angles_deg?: AngleWindowDeg[];
}

export interface CirclePieceDef {
  id: string;
  quantity: number;
  radius: number;
  vertices?: undefined;
  allowed_angles_deg?: AngleWindowDeg[];
}

export type PieceDef = PolygonPieceDef | CirclePieceDef;

export interface PolygonObstacleZone {
  vertices: Point2D[];
  center?: undefined;
  radius?: undefined;
}

export interface CircleObstacleZone {
  center: Point2D;
  radius: number;
  vertices?: undefined;
}

/** Fabric defect / forbidden region: exactly one of polygon `vertices` or `center` + `radius`. */
export type ObstacleZone = PolygonObstacleZone | CircleObstacleZone;

export interface InputSpec {
  L: number;
  W: number;
  pieces: PieceDef[];
  /** Optional forbidden zones (at most 64) every placed piece must clear. */
  forbidden_zones?: ObstacleZone[];
}

export interface PolygonPlacement {
  set_id: number;
  piece_id: string;
  vertices: Point2D[];
  center?: undefined;
}

export interface CirclePlacement {
  set_id: number;
  piece_id: string;
  center: Point2D;
  vertices?: undefined;
}

export type Placement = PolygonPlacement | CirclePlacement;
export type LockedPlacement = Placement;

export interface OutputSpec {
  placements: Placement[];
}

export type BudgetPreset = "Fast5s" | "Balanced30s" | "Max115s" | "Custom";

export interface SolverConfig {
  preset: BudgetPreset;
  timeout_ms?: number | null;
  seed: number;
  early_stop: boolean;
  locked_placements: LockedPlacement[];
}

export type ViolationKind =
  | "SchemaError"
  | "IncompleteSet"
  | "RigidFitError"
  | "OutOfBounds"
  | "ClearanceViolation"
  | "ForbiddenZoneViolation"
  | "AngleConstraintViolation";

export interface Violation {
  kind: ViolationKind;
  message: string;
  placement_index_a: number | null;
  placement_index_b: number | null;
  set_id_a: number | null;
  piece_id_a: string | null;
  set_id_b: number | null;
  piece_id_b: string | null;
  witness_a: Point2D | null;
  witness_b: Point2D | null;
  distance_mm: number | null;
}

export interface ValidationReport {
  valid: boolean;
  complete_sets: number;
  n_max: number;
  sheet_area_mm2: number;
  set_area_mm2: number;
  wasted_area_mm2: number;
  utilization_pct: number;
  min_clearance_mm: number | null;
  truncated: boolean;
  violations: Violation[];
}

export interface SolveProgress {
  complete_sets: number;
  n_max: number;
  wasted_area_mm2: number;
  utilization_pct: number;
  elapsed_ms: number;
  strip_length_mm: number;
  best_output: OutputSpec;
  validation_report: ValidationReport;
}

export interface SolveOutcome {
  output: OutputSpec;
  report: ValidationReport;
  elapsed_ms: number;
}

export interface HealthResponse {
  status: string;
  version: string;
  dataset_available: boolean;
  dataset_count: number;
}

export interface DatasetListResponse {
  available: boolean;
  count: number;
  files: string[];
}

export interface RigidPose {
  cx: number;
  cy: number;
  thetaRad: number;
}

export interface EditorPlacementState {
  instanceId: string;
  set_id: number;
  piece_id: string;
  pose: RigidPose | null;
  locked: boolean;
  rawOverride?: Placement;
}

export type ProvenanceMode = "AI Auto-Nested" | "Human-Guided HITL" | "External Import";

export interface ProvenanceEvent {
  timestamp: string;
  actor: "AI" | "Human" | "Import";
  action: string;
  detail: string;
}

export interface ProvenanceStats {
  mode: ProvenanceMode;
  manualEdits: number;
  events: ProvenanceEvent[];
}

export interface BenchRequest {
  stride: number;
  limit: number;
  timeout_ms: number;
  seed: number;
}

export interface BenchFileRecord {
  file_name: string;
  piece_types: number;
  pieces_per_set: number;
  max_vertices: number;
  set_area_mm2: number;
  n_max: number;
  complete_sets: number;
  wasted_area_mm2: number;
  utilization_pct: number;
  elapsed_ms: number;
  valid: boolean;
}

export interface BenchSummary {
  files_evaluated: number;
  valid_count: number;
  invalid_count: number;
  total_sets: number;
  mean_sets: number;
  mean_utilization_pct: number;
  median_utilization_pct: number;
  mean_wasted_area_mm2: number;
  p50_ms: number;
  p95_ms: number;
  max_ms: number;
  seed: number;
  timeout_ms: number;
  records: BenchFileRecord[];
  /** Server bench job that produced (and cached) these records, when known. */
  job_id?: number;
}

export interface BenchProgressEvent {
  index: number;
  total: number;
  record: BenchFileRecord;
  job_id?: number;
}

/**
 * Identifies a benchmark row opened in the CAD Studio. `jobId` is set only for live
 * sweeps whose per-file results are cached by the running server; `null` means no
 * server-side cache can be trusted and the file must be re-solved.
 */
export interface BenchOpenContext {
  fileName: string;
  jobId: number | null;
  /** Seed of the benchmark run the row came from, when known. */
  seed: number | null;
  /** Per-file time budget (ms) of the benchmark run the row came from, when known. */
  timeoutMs: number | null;
}

export function isCirclePiece(piece: PieceDef): piece is CirclePieceDef {
  return typeof piece.radius === "number";
}

export function isCircleZone(zone: ObstacleZone): zone is CircleObstacleZone {
  return Array.isArray(zone.center);
}

export function isCirclePlacement(placement: Placement): placement is CirclePlacement {
  return Array.isArray(placement.center);
}
