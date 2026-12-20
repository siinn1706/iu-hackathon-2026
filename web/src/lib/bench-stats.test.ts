import { describe, expect, it } from "vitest";
import {
  DEFAULT_BENCH_SEED,
  DEFAULT_BENCH_TIMEOUT_MS,
  benchResolveConfig,
  medianOfSorted,
  percentileOfSorted,
  summarizeBenchRecords,
} from "./bench-stats";
import type { BenchFileRecord } from "../types/nesting";

function rec(file_name: string, utilization_pct: number, elapsed_ms: number): BenchFileRecord {
  return {
    file_name,
    piece_types: 2,
    pieces_per_set: 4,
    max_vertices: 8,
    set_area_mm2: 100,
    n_max: 5,
    complete_sets: 3,
    wasted_area_mm2: 10,
    utilization_pct,
    elapsed_ms,
    valid: true,
  };
}

describe("benchmark live statistics", () => {
  it("uses the exact mean of the two middle values for an even count", () => {
    expect(medianOfSorted([1, 2, 3, 4])).toBe(2.5);
    expect(medianOfSorted([1, 2, 3])).toBe(2);
    expect(medianOfSorted([])).toBe(0);
  });

  it("uses nearest-rank percentiles matching the server summary", () => {
    const sorted = Array.from({ length: 10 }, (_, i) => i * 10);
    expect(percentileOfSorted(sorted, 50)).toBe(40);
    expect(percentileOfSorted(sorted, 95)).toBe(80);
  });

  it("summarizes streamed records", () => {
    const s = summarizeBenchRecords([rec("a", 60, 100), rec("b", 70, 300)], 42, 250);
    expect(s).not.toBeNull();
    expect(s!.median_utilization_pct).toBe(65);
    expect(s!.max_ms).toBe(300);
    expect(summarizeBenchRecords([], 42, 250)).toBeNull();
  });
});

describe("benchmark row re-solve config", () => {
  it("reuses the run's seed and per-file budget", () => {
    expect(benchResolveConfig({ seed: 7, timeoutMs: 1200 })).toEqual({
      preset: "Custom",
      timeout_ms: 1200,
      seed: 7,
      early_stop: true,
      locked_placements: [],
    });
  });

  it("falls back to the sweep defaults when the run parameters are unknown or unusable", () => {
    for (const ctx of [
      { seed: null, timeoutMs: null },
      { seed: -1, timeoutMs: 0 },
      { seed: 1.5, timeoutMs: Number.NaN },
    ]) {
      const cfg = benchResolveConfig(ctx);
      expect(cfg.seed).toBe(DEFAULT_BENCH_SEED);
      expect(cfg.timeout_ms).toBe(DEFAULT_BENCH_TIMEOUT_MS);
    }
  });
});
