import type {
  BenchFileRecord,
  BenchOpenContext,
  BenchSummary,
  SolverConfig,
} from "../types/nesting";

/** Seed used to re-solve a benchmark row whose run parameters are unknown. */
export const DEFAULT_BENCH_SEED = 42;
/** Per-file budget used to re-solve a benchmark row whose run parameters are unknown. */
export const DEFAULT_BENCH_TIMEOUT_MS = 500;

/**
 * Solver config that reproduces a benchmark row when its cached layout is unavailable: the
 * same seed and per-file budget the sweep used (the server's bench runs `Custom` with early
 * stop), falling back to the sweep form's defaults when the row's run parameters are unknown.
 */
export function benchResolveConfig(ctx: Pick<BenchOpenContext, "seed" | "timeoutMs">): SolverConfig {
  const seed =
    ctx.seed !== null && Number.isSafeInteger(ctx.seed) && ctx.seed >= 0 ? ctx.seed : DEFAULT_BENCH_SEED;
  const timeout_ms =
    ctx.timeoutMs !== null && Number.isFinite(ctx.timeoutMs) && ctx.timeoutMs > 0
      ? Math.round(ctx.timeoutMs)
      : DEFAULT_BENCH_TIMEOUT_MS;
  return { preset: "Custom", timeout_ms, seed, early_stop: true, locked_placements: [] };
}

/** Exact median of an ascending-sorted array (mean of the two middle values for even `n`). */
export function medianOfSorted(sorted: readonly number[]): number {
  const n = sorted.length;
  if (n === 0) return 0;
  const mid = Math.floor(n / 2);
  return n % 2 === 1 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
}

/** Nearest-rank percentile (`p` in 0..=100) of an ascending-sorted array, matching the server. */
export function percentileOfSorted(sorted: readonly number[], p: number): number {
  const n = sorted.length;
  if (n === 0) return 0;
  return sorted[Math.floor(((n - 1) * p) / 100)];
}

/** Aggregates streamed per-file records into a provisional summary while a sweep is running. */
export function summarizeBenchRecords(
  records: BenchFileRecord[],
  seed: number,
  timeoutMs: number
): BenchSummary | null {
  const n = records.length;
  if (n === 0) return null;
  const valid_count = records.filter((r) => r.valid).length;
  const total_sets = records.reduce((s, r) => s + r.complete_sets, 0);
  const utils = records.map((r) => r.utilization_pct).sort((a, b) => a - b);
  const times = records.map((r) => r.elapsed_ms).sort((a, b) => a - b);
  return {
    files_evaluated: n,
    valid_count,
    invalid_count: n - valid_count,
    total_sets,
    mean_sets: total_sets / n,
    mean_utilization_pct: records.reduce((s, r) => s + r.utilization_pct, 0) / n,
    median_utilization_pct: medianOfSorted(utils),
    mean_wasted_area_mm2: records.reduce((s, r) => s + r.wasted_area_mm2, 0) / n,
    p50_ms: percentileOfSorted(times, 50),
    p95_ms: percentileOfSorted(times, 95),
    max_ms: times[n - 1],
    seed,
    timeout_ms: timeoutMs,
    records,
  };
}
