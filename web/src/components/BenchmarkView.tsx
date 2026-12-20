import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  BarChart3,
  Download,
  ExternalLink,
  FolderOpen,
  Play,
  Square,
  Upload,
  CheckCircle2,
  AlertTriangle,
} from "lucide-react";
import type { BenchFileRecord, BenchSummary } from "../types/nesting";
import { fetchBenchPreset, runBenchStream, stopBench } from "../lib/api";

interface BenchmarkViewProps {
  datasetCount: number;
  onOpenInStudio: (fileName: string) => void;
}

type SortKey =
  | "file_name"
  | "pieces_per_set"
  | "complete_sets"
  | "n_max"
  | "utilization_pct"
  | "wasted_area_mm2"
  | "elapsed_ms";

export const BenchmarkView: React.FC<BenchmarkViewProps> = ({
  datasetCount,
  onOpenInStudio,
}) => {
  const [stride, setStride] = useState(20);
  const [limit, setLimit] = useState(50);
  const [timeoutMs, setTimeoutMs] = useState(500);
  const [seed, setSeed] = useState(42);
  const [isRunning, setIsRunning] = useState(false);
  const [progressInfo, setProgressInfo] = useState<{ index: number; total: number }>({
    index: 0,
    total: 0,
  });
  const [records, setRecords] = useState<BenchFileRecord[]>([]);
  const [summary, setSummary] = useState<BenchSummary | null>(null);
  const [sourceLabel, setSourceLabel] = useState<string>("No benchmark loaded yet");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [sortKey, setSortKey] = useState<SortKey>("file_name");
  const [sortAsc, setSortAsc] = useState(true);

  const abortRef = useRef<AbortController | null>(null);
  const importRef = useRef<HTMLInputElement | null>(null);

  const loadPreset = useCallback(async (silent = false) => {
    setErrorMsg(null);
    try {
      const preset = await fetchBenchPreset();
      if (preset) {
        setSummary(preset);
        setRecords(preset.records);
        setSourceLabel(
          `Pre-generated docs/bench-1000.json (${preset.files_evaluated} files @ ${preset.timeout_ms} ms)`
        );
      } else if (!silent) {
        setErrorMsg("Preset docs/bench-1000.json not generated yet. Run a live sweep or import a bench.json.");
      }
    } catch (e) {
      if (!silent) {
        setErrorMsg(e instanceof Error ? e.message : "Failed to load preset benchmark");
      }
    }
  }, []);

  useEffect(() => {
    void loadPreset(true);
    return () => {
      abortRef.current?.abort();
    };
  }, [loadPreset]);

  const handleStart = async () => {
    abortRef.current?.abort();
    const ac = new AbortController();
    abortRef.current = ac;

    setIsRunning(true);
    setErrorMsg(null);
    setSummary(null);
    setRecords([]);
    setProgressInfo({ index: 0, total: limit });
    setSourceLabel(`Live SSE Benchmark (stride=${stride}, limit=${limit}, ${timeoutMs} ms/file)`);

    try {
      await runBenchStream(
        {
          stride: Math.max(1, stride),
          limit: Math.min(1000, Math.max(1, limit)),
          timeout_ms: Math.min(5000, Math.max(200, timeoutMs)),
          seed,
        },
        {
          onProgress: ({ index, total, record }) => {
            setProgressInfo({ index, total });
            setRecords((prev) => [...prev, record]);
          },
          onComplete: (sum) => {
            setSummary(sum);
            setRecords(sum.records);
          },
        },
        ac.signal
      );
    } catch (e) {
      if (e instanceof DOMException && e.name === "AbortError") return;
      setErrorMsg(e instanceof Error ? e.message : "Benchmark failed");
    } finally {
      setIsRunning(false);
    }
  };

  const handleStop = async () => {
    try {
      await stopBench();
    } catch {
      abortRef.current?.abort();
    }
  };

  const handleImportJson = async (file: File) => {
    try {
      const text = await file.text();
      const parsed = JSON.parse(text) as BenchSummary;
      if (!Array.isArray(parsed.records)) {
        throw new Error("Missing records array in bench JSON");
      }
      setSummary(parsed);
      setRecords(parsed.records);
      setSourceLabel(`Imported offline: ${file.name} (${parsed.files_evaluated} files)`);
      setErrorMsg(null);
    } catch (e) {
      setErrorMsg(e instanceof Error ? `Invalid bench JSON: ${e.message}` : "Invalid bench JSON");
    }
  };

  const handleExportCsv = () => {
    const header =
      "file_name,piece_types,pieces_per_set,max_vertices,set_area_mm2,n_max,complete_sets,wasted_area_mm2,utilization_pct,elapsed_ms,valid";
    const rows = records.map(
      (r) =>
        `${r.file_name},${r.piece_types},${r.pieces_per_set},${r.max_vertices},${r.set_area_mm2.toFixed(2)},${r.n_max},${r.complete_sets},${r.wasted_area_mm2.toFixed(2)},${r.utilization_pct.toFixed(4)},${r.elapsed_ms},${r.valid}`
    );
    const blob = new Blob([[header, ...rows].join("\n")], { type: "text/csv;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `nesting_bench_${records.length}.csv`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const liveMetrics = useMemo(() => {
    if (summary) return summary;
    const n = records.length;
    if (n === 0) return null;
    const valid_count = records.filter((r) => r.valid).length;
    const total_sets = records.reduce((s, r) => s + r.complete_sets, 0);
    const mean_util = records.reduce((s, r) => s + r.utilization_pct, 0) / n;
    const mean_wa = records.reduce((s, r) => s + r.wasted_area_mm2, 0) / n;
    const utils = [...records.map((r) => r.utilization_pct)].sort((a, b) => a - b);
    const times = [...records.map((r) => r.elapsed_ms)].sort((a, b) => a - b);
    return {
      files_evaluated: n,
      valid_count,
      invalid_count: n - valid_count,
      total_sets,
      mean_sets: total_sets / n,
      mean_utilization_pct: mean_util,
      median_utilization_pct: utils[Math.floor(n / 2)],
      mean_wasted_area_mm2: mean_wa,
      p50_ms: times[Math.floor(((n - 1) * 50) / 100)],
      p95_ms: times[Math.floor(((n - 1) * 95) / 100)],
      max_ms: times[n - 1],
      seed,
      timeout_ms: timeoutMs,
      records,
    };
  }, [records, seed, summary, timeoutMs]);

  // 10-bin Utilization % histogram (0..100%)
  const histBins = useMemo(() => {
    const bins = Array.from({ length: 10 }, (_, i) => ({
      label: `${i * 10}-${(i + 1) * 10}%`,
      count: 0,
    }));
    for (const r of records) {
      const idx = Math.min(9, Math.max(0, Math.floor(r.utilization_pct / 10)));
      bins[idx].count += 1;
    }
    return bins;
  }, [records]);

  const maxBinCount = Math.max(1, ...histBins.map((b) => b.count));

  const sortedRecords = useMemo(() => {
    const copy = [...records];
    copy.sort((a, b) => {
      const av = a[sortKey];
      const bv = b[sortKey];
      if (typeof av === "string" && typeof bv === "string") {
        return sortAsc ? av.localeCompare(bv) : bv.localeCompare(av);
      }
      return sortAsc ? Number(av) - Number(bv) : Number(bv) - Number(av);
    });
    return copy;
  }, [records, sortAsc, sortKey]);

  const toggleSort = (key: SortKey) => {
    if (sortKey === key) setSortAsc((v) => !v);
    else {
      setSortKey(key);
      setSortAsc(key === "file_name");
    }
  };

  // Scatter bounds (Pieces/Set vs Achieved Complete Sets n)
  const scatterBounds = useMemo(() => {
    const maxP = Math.max(10, ...records.map((r) => r.pieces_per_set));
    const maxN = Math.max(5, ...records.map((r) => r.complete_sets));
    return { maxP, maxN };
  }, [records]);

  return (
    <div className="flex-1 min-h-0 overflow-y-auto p-5 space-y-5 bg-slate-950">
      {/* Controls Bar */}
      <div className="bg-slate-900/90 border border-slate-800 rounded-lg p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <BarChart3 className="w-4 h-4 text-cyan-400" />
            <h2 className="text-sm font-semibold text-slate-100">
              1,000-File Dataset Benchmark &amp; Analytics
            </h2>
            <span className="text-xs font-mono-num text-slate-400">
              ({datasetCount} official files available)
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={() => void loadPreset(false)}
              disabled={isRunning}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs text-cyan-300 disabled:opacity-40"
            >
              <FolderOpen className="w-3.5 h-3.5" />
              Load 1000-File Preset
            </button>
            <button
              type="button"
              onClick={() => importRef.current?.click()}
              disabled={isRunning}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-xs text-slate-200 disabled:opacity-40"
            >
              <Upload className="w-3.5 h-3.5" />
              Import bench.json
            </button>
            <input
              ref={importRef}
              type="file"
              accept=".json,application/json"
              className="hidden"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) void handleImportJson(f);
                e.target.value = "";
              }}
            />
            <button
              type="button"
              onClick={handleExportCsv}
              disabled={records.length === 0}
              className="inline-flex items-center gap-1.5 px-2.5 py-1.5 rounded bg-emerald-700 hover:bg-emerald-600 text-xs font-medium text-white disabled:opacity-40"
            >
              <Download className="w-3.5 h-3.5" />
              Export CSV
            </button>
          </div>
        </div>

        <div className="flex flex-wrap items-end gap-3 pt-1">
          <div className="flex gap-1.5">
            <button
              type="button"
              disabled={isRunning}
              onClick={() => {
                setStride(20);
                setLimit(50);
                setTimeoutMs(500);
              }}
              className="px-2.5 py-1.5 rounded bg-slate-950 border border-slate-700 hover:border-cyan-500 text-xs text-slate-200"
            >
              Stratified 50 (500 ms)
            </button>
            <button
              type="button"
              disabled={isRunning}
              onClick={() => {
                setStride(1);
                setLimit(1000);
                setTimeoutMs(200);
              }}
              className="px-2.5 py-1.5 rounded bg-slate-950 border border-slate-700 hover:border-cyan-500 text-xs text-slate-200"
            >
              All 1,000 (200 ms)
            </button>
          </div>

          <label className="space-y-0.5">
            <span className="text-[10px] text-slate-400 block">Stride (≥1)</span>
            <input
              type="number"
              min={1}
              max={1000}
              value={stride}
              disabled={isRunning}
              onChange={(e) => setStride(Math.max(1, Number(e.target.value) || 1))}
              className="w-20 bg-slate-950 border border-slate-700 rounded px-2 py-1 text-xs font-mono-num"
            />
          </label>
          <label className="space-y-0.5">
            <span className="text-[10px] text-slate-400 block">Limit (1..1000)</span>
            <input
              type="number"
              min={1}
              max={1000}
              value={limit}
              disabled={isRunning}
              onChange={(e) => setLimit(Math.min(1000, Math.max(1, Number(e.target.value) || 1)))}
              className="w-24 bg-slate-950 border border-slate-700 rounded px-2 py-1 text-xs font-mono-num"
            />
          </label>
          <label className="space-y-0.5">
            <span className="text-[10px] text-slate-400 block">Budget/File (ms)</span>
            <input
              type="number"
              min={200}
              max={5000}
              step={50}
              value={timeoutMs}
              disabled={isRunning}
              onChange={(e) =>
                setTimeoutMs(Math.min(5000, Math.max(200, Number(e.target.value) || 200)))
              }
              className="w-28 bg-slate-950 border border-slate-700 rounded px-2 py-1 text-xs font-mono-num"
            />
          </label>
          <label className="space-y-0.5">
            <span className="text-[10px] text-slate-400 block">Seed</span>
            <input
              type="number"
              value={seed}
              disabled={isRunning}
              onChange={(e) => setSeed(Number(e.target.value) || 42)}
              className="w-20 bg-slate-950 border border-slate-700 rounded px-2 py-1 text-xs font-mono-num"
            />
          </label>

          {!isRunning ? (
            <button
              type="button"
              onClick={() => void handleStart()}
              disabled={datasetCount === 0}
              className="inline-flex items-center gap-1.5 px-4 py-1.5 rounded bg-cyan-500 hover:bg-cyan-400 text-slate-950 font-semibold text-xs disabled:opacity-40"
            >
              <Play className="w-3.5 h-3.5 fill-current" />
              Run Batch Sweep
            </button>
          ) : (
            <button
              type="button"
              onClick={() => void handleStop()}
              className="inline-flex items-center gap-1.5 px-4 py-1.5 rounded bg-rose-500 hover:bg-rose-400 text-white font-semibold text-xs"
            >
              <Square className="w-3.5 h-3.5 fill-current" />
              Stop Sweep
            </button>
          )}
        </div>

        <div className="flex items-center justify-between text-xs text-slate-400">
          <span>{sourceLabel}</span>
          {isRunning && progressInfo.total > 0 && (
            <span className="font-mono-num text-cyan-300">
              {progressInfo.index} / {progressInfo.total} (
              {((progressInfo.index / progressInfo.total) * 100).toFixed(1)}%)
            </span>
          )}
        </div>

        {isRunning && progressInfo.total > 0 && (
          <div className="w-full h-1.5 bg-slate-800 rounded-full overflow-hidden">
            <div
              className="h-full bg-cyan-400 transition-all"
              style={{ width: `${(progressInfo.index / progressInfo.total) * 100}%` }}
            />
          </div>
        )}

        {errorMsg && (
          <div className="p-2.5 rounded bg-rose-950/70 border border-rose-500/50 text-xs text-rose-200">
            {errorMsg}
          </div>
        )}
      </div>

      {/* KPI Cards */}
      {liveMetrics && (
        <div className="grid grid-cols-2 md:grid-cols-6 gap-3">
          <div className="bg-slate-900 border border-slate-800 rounded-lg p-3">
            <div className="text-[11px] text-slate-400">Files Evaluated</div>
            <div className="text-xl font-bold font-mono-num text-slate-100">
              {liveMetrics.files_evaluated}
            </div>
          </div>
          <div className="bg-slate-900 border border-slate-800 rounded-lg p-3">
            <div className="text-[11px] text-slate-400">Exact Validity</div>
            <div
              className={`text-xl font-bold font-mono-num flex items-center gap-1.5 ${
                liveMetrics.invalid_count === 0 ? "text-emerald-400" : "text-rose-400"
              }`}
            >
              {liveMetrics.invalid_count === 0 ? (
                <CheckCircle2 className="w-4 h-4" />
              ) : (
                <AlertTriangle className="w-4 h-4" />
              )}
              {liveMetrics.valid_count}/{liveMetrics.files_evaluated}
            </div>
          </div>
          <div className="bg-slate-900 border border-slate-800 rounded-lg p-3">
            <div className="text-[11px] text-slate-400">Mean Utilization</div>
            <div className="text-xl font-bold font-mono-num text-cyan-300">
              {liveMetrics.mean_utilization_pct.toFixed(2)}%
            </div>
            <div className="text-[10px] font-mono-num text-slate-500">
              Med {liveMetrics.median_utilization_pct.toFixed(2)}%
            </div>
          </div>
          <div className="bg-slate-900 border border-slate-800 rounded-lg p-3">
            <div className="text-[11px] text-slate-400">Mean Sets (n)</div>
            <div className="text-xl font-bold font-mono-num text-violet-300">
              {liveMetrics.mean_sets.toFixed(2)}
            </div>
            <div className="text-[10px] font-mono-num text-slate-500">
              Total {liveMetrics.total_sets.toLocaleString()}
            </div>
          </div>
          <div className="bg-slate-900 border border-slate-800 rounded-lg p-3">
            <div className="text-[11px] text-slate-400">Mean Wasted Area</div>
            <div className="text-lg font-bold font-mono-num text-amber-300">
              {(liveMetrics.mean_wasted_area_mm2 / 1e6).toFixed(2)}M mm²
            </div>
          </div>
          <div className="bg-slate-900 border border-slate-800 rounded-lg p-3">
            <div className="text-[11px] text-slate-400">Latency (p50 / p95 / max)</div>
            <div className="text-sm font-bold font-mono-num text-slate-200 mt-1">
              {liveMetrics.p50_ms} / {liveMetrics.p95_ms} / {liveMetrics.max_ms} ms
            </div>
          </div>
        </div>
      )}

      {/* Pure-SVG Analytics Charts */}
      {records.length > 0 && (
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
          {/* Histogram: Utilization % */}
          <div className="bg-slate-900 border border-slate-800 rounded-lg p-4">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400 mb-3">
              Fabric Utilization Distribution (%)
            </h3>
            <svg viewBox="0 0 460 180" className="w-full h-44">
              {histBins.map((bin, idx) => {
                const barW = 36;
                const x = 32 + idx * 42;
                const h = (bin.count / maxBinCount) * 125;
                const y = 148 - h;
                return (
                  <g key={bin.label}>
                    <rect
                      x={x}
                      y={y}
                      width={barW}
                      height={h}
                      rx={3}
                      fill="#06b6d4"
                      fillOpacity={0.75}
                    />
                    {bin.count > 0 && (
                      <text
                        x={x + barW / 2}
                        y={y - 4}
                        fill="#cbd5e1"
                        fontSize={9}
                        textAnchor="middle"
                        className="font-mono-num"
                      >
                        {bin.count}
                      </text>
                    )}
                    <text
                      x={x + barW / 2}
                      y={166}
                      fill="#64748b"
                      fontSize={8}
                      textAnchor="middle"
                      className="font-mono-num"
                    >
                      {idx * 10}
                    </text>
                  </g>
                );
              })}
              <line x1={28} y1={148} x2={450} y2={148} stroke="#334155" strokeWidth={1} />
            </svg>
          </div>

          {/* Scatter Plot: Pieces per Set vs Achieved Complete Sets (n) */}
          <div className="bg-slate-900 border border-slate-800 rounded-lg p-4">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400 mb-3">
              Pieces per Set vs Achieved Complete Sets (n)
            </h3>
            <svg viewBox="0 0 460 180" className="w-full h-44">
              <line x1={38} y1={148} x2={445} y2={148} stroke="#334155" strokeWidth={1} />
              <line x1={38} y1={14} x2={38} y2={148} stroke="#334155" strokeWidth={1} />
              <text x={240} y={172} fill="#64748b" fontSize={9} textAnchor="middle">
                Pieces per Set (max {scatterBounds.maxP})
              </text>
              <text
                x={14}
                y={82}
                fill="#64748b"
                fontSize={9}
                textAnchor="middle"
                transform="rotate(-90 14 82)"
              >
                Sets n (max {scatterBounds.maxN})
              </text>
              {records.map((r) => {
                const cx = 44 + (r.pieces_per_set / scatterBounds.maxP) * 392;
                const cy = 144 - (r.complete_sets / scatterBounds.maxN) * 124;
                return (
                  <circle
                    key={r.file_name}
                    cx={cx}
                    cy={cy}
                    r={records.length > 200 ? 2.1 : 3.4}
                    fill={r.valid ? "#34d399" : "#f43f5e"}
                    fillOpacity={0.7}
                  >
                    <title>
                      {r.file_name}: {r.pieces_per_set} pcs/set → n={r.complete_sets} (
                      {r.utilization_pct.toFixed(1)}%)
                    </title>
                  </circle>
                );
              })}
            </svg>
          </div>
        </div>
      )}

      {/* Sortable Per-File Results Table */}
      <div className="bg-slate-900 border border-slate-800 rounded-lg overflow-hidden">
        <div className="max-h-96 overflow-y-auto">
          <table className="w-full text-left text-xs">
            <thead className="bg-slate-900/95 sticky top-0 border-b border-slate-800 text-slate-400">
              <tr>
                {(
                  [
                    ["file_name", "File"],
                    ["pieces_per_set", "Pcs/Set"],
                    ["complete_sets", "Sets (n)"],
                    ["n_max", "n_max"],
                    ["utilization_pct", "Util %"],
                    ["wasted_area_mm2", "WA (mm²)"],
                    ["elapsed_ms", "Time (ms)"],
                  ] as Array<[SortKey, string]>
                ).map(([k, label]) => (
                  <th
                    key={k}
                    onClick={() => toggleSort(k)}
                    className="px-3 py-2 cursor-pointer hover:text-cyan-300 select-none"
                  >
                    {label} {sortKey === k ? (sortAsc ? "▲" : "▼") : ""}
                  </th>
                ))}
                <th className="px-3 py-2">Valid</th>
                <th className="px-3 py-2 text-right">Action</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-800/70 font-mono-num">
              {sortedRecords.slice(0, 250).map((r) => (
                <tr key={r.file_name} className="hover:bg-slate-800/40">
                  <td className="px-3 py-1.5 text-slate-200">{r.file_name}</td>
                  <td className="px-3 py-1.5 text-slate-300">
                    {r.pieces_per_set} ({r.piece_types}t)
                  </td>
                  <td className="px-3 py-1.5 text-cyan-300 font-semibold">{r.complete_sets}</td>
                  <td className="px-3 py-1.5 text-slate-400">{r.n_max}</td>
                  <td className="px-3 py-1.5 text-emerald-300">
                    {r.utilization_pct.toFixed(2)}%
                  </td>
                  <td className="px-3 py-1.5 text-amber-300">
                    {Math.round(r.wasted_area_mm2).toLocaleString()}
                  </td>
                  <td className="px-3 py-1.5 text-slate-300">{r.elapsed_ms}</td>
                  <td className="px-3 py-1.5">
                    <span
                      className={`px-1.5 py-0.5 rounded text-[10px] ${
                        r.valid
                          ? "bg-emerald-500/15 text-emerald-300"
                          : "bg-rose-500/20 text-rose-300"
                      }`}
                    >
                      {r.valid ? "VALID" : "INVALID"}
                    </span>
                  </td>
                  <td className="px-3 py-1.5 text-right">
                    <button
                      type="button"
                      onClick={() => {
                        abortRef.current?.abort();
                        onOpenInStudio(r.file_name);
                      }}
                      className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800 hover:bg-cyan-600 text-slate-200 hover:text-white text-[11px]"
                    >
                      <ExternalLink className="w-3 h-3" />
                      Open in CAD
                    </button>
                  </td>
                </tr>
              ))}
              {sortedRecords.length === 0 && (
                <tr>
                  <td colSpan={9} className="px-3 py-8 text-center text-slate-500 font-sans">
                    Run a batch sweep, load the 1,000-file preset, or import a CLI bench.json file.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
        {sortedRecords.length > 250 && (
          <div className="px-3 py-1.5 text-[11px] text-slate-400 border-t border-slate-800">
            Showing top 250 of {sortedRecords.length} sorted rows (use Export CSV for all records).
          </div>
        )}
      </div>
    </div>
  );
};
