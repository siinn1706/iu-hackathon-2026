import React, {
  useCallback,
  useEffect,
  useId,
  useImperativeHandle,
  useMemo,
  useRef,
  useState,
} from "react";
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
import type { BenchFileRecord, BenchOpenContext, BenchSummary } from "../types/nesting";
import { fetchBenchPreset, runBenchStream, stopBench } from "../lib/api";
import { assertUploadSize, validateUploadedBenchSummary } from "../lib/rigid";
import { summarizeBenchRecords } from "../lib/bench-stats";
import { csvDocument, csvNumberField, csvTextField } from "../lib/csv-export";

/** Imperative handle the App uses to coordinate CAD solves with benchmark sweeps. */
export interface BenchmarkControl {
  /** Cancels a running sweep (no-op when idle). */
  abortSweep: () => void;
}

interface BenchmarkViewProps {
  datasetCount: number;
  /** False while the tab is CSS-hidden; heavy charts/tables stop re-rendering meanwhile. */
  active: boolean;
  onOpenInStudio: (ctx: BenchOpenContext) => void;
  /** Invoked right before a sweep starts so a running CAD solve can be cancelled first. */
  onBeforeStartSweep?: () => void;
  controlRef?: React.Ref<BenchmarkControl>;
}

type SortKey =
  | "file_name"
  | "pieces_per_set"
  | "complete_sets"
  | "n_max"
  | "utilization_pct"
  | "wasted_area_mm2"
  | "elapsed_ms";

type ResultSource = "live" | "preset" | "import";

const PAGE_SIZE = 100;

export const BenchmarkView: React.FC<BenchmarkViewProps> = ({
  datasetCount,
  active,
  onOpenInStudio,
  onBeforeStartSweep,
  controlRef,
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
  const [source, setSource] = useState<ResultSource | null>(null);
  const [liveJobId, setLiveJobId] = useState<number | null>(null);
  /** Seed and per-file budget actually sent for the current live sweep. */
  const [liveRunParams, setLiveRunParams] = useState<{ seed: number; timeoutMs: number } | null>(
    null
  );
  const [sourceLabel, setSourceLabel] = useState<string>("No benchmark loaded yet");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const abortRef = useRef<AbortController | null>(null);
  const sweepSeqRef = useRef(0);
  const importRef = useRef<HTMLInputElement | null>(null);
  const idPrefix = useId();

  const abortSweep = useCallback(() => {
    if (!abortRef.current) return;
    sweepSeqRef.current += 1;
    abortRef.current.abort();
    abortRef.current = null;
    setIsRunning(false);
  }, []);

  useImperativeHandle(controlRef, () => ({ abortSweep }), [abortSweep]);

  const loadPreset = useCallback(async (silent = false) => {
    setErrorMsg(null);
    try {
      const raw = await fetchBenchPreset();
      if (raw) {
        const preset = validateUploadedBenchSummary(raw);
        setSummary(preset);
        setRecords(preset.records);
        setSource("preset");
        setLiveJobId(null);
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
    onBeforeStartSweep?.();
    abortRef.current?.abort();
    const ac = new AbortController();
    abortRef.current = ac;
    const seq = ++sweepSeqRef.current;
    const isCurrent = () => sweepSeqRef.current === seq;

    setIsRunning(true);
    setErrorMsg(null);
    setSummary(null);
    setRecords([]);
    setSource("live");
    setLiveJobId(null);
    setProgressInfo({ index: 0, total: limit });
    const runTimeoutMs = Math.min(5000, Math.max(200, timeoutMs));
    setLiveRunParams({ seed, timeoutMs: runTimeoutMs });
    setSourceLabel(`Live SSE Benchmark (stride=${stride}, limit=${limit}, ${timeoutMs} ms/file)`);

    try {
      await runBenchStream(
        {
          stride: Math.max(1, stride),
          limit: Math.min(1000, Math.max(1, limit)),
          timeout_ms: runTimeoutMs,
          seed,
        },
        {
          onProgress: ({ index, total, record, job_id }) => {
            if (!isCurrent()) return;
            if (typeof job_id === "number" && Number.isSafeInteger(job_id)) setLiveJobId(job_id);
            setProgressInfo({ index, total });
            setRecords((prev) => [...prev, record]);
          },
          onComplete: (sum) => {
            if (!isCurrent()) return;
            if (typeof sum.job_id === "number" && Number.isSafeInteger(sum.job_id)) {
              setLiveJobId(sum.job_id);
            }
            setSummary(sum);
            setRecords(sum.records);
          },
        },
        ac.signal
      );
    } catch (e) {
      if (e instanceof DOMException && e.name === "AbortError") return;
      if (isCurrent()) setErrorMsg(e instanceof Error ? e.message : "Benchmark failed");
    } finally {
      if (isCurrent()) {
        abortRef.current = null;
        setIsRunning(false);
      }
    }
  };

  const handleStop = async () => {
    try {
      const { stopped } = await stopBench();
      if (!stopped) abortSweep();
    } catch {
      abortSweep();
    }
  };

  const handleImportJson = async (file: File) => {
    try {
      assertUploadSize(file);
      const text = await file.text();
      const parsed = validateUploadedBenchSummary(JSON.parse(text) as unknown);
      setSummary(parsed);
      setRecords(parsed.records);
      setSource("import");
      setLiveJobId(null);
      setSourceLabel(`Imported offline: ${file.name} (${parsed.files_evaluated} files)`);
      setErrorMsg(null);
    } catch (e) {
      setErrorMsg(e instanceof Error ? `Invalid bench JSON: ${e.message}` : "Invalid bench JSON");
    }
  };

  const handleExportCsv = () => {
    const header = [
      "file_name",
      "piece_types",
      "pieces_per_set",
      "max_vertices",
      "set_area_mm2",
      "n_max",
      "complete_sets",
      "wasted_area_mm2",
      "utilization_pct",
      "elapsed_ms",
      "valid",
    ].map(csvTextField);
    const rows = records.map((r) => [
      csvTextField(r.file_name),
      csvNumberField(r.piece_types),
      csvNumberField(r.pieces_per_set),
      csvNumberField(r.max_vertices),
      csvNumberField(r.set_area_mm2, 2),
      csvNumberField(r.n_max),
      csvNumberField(r.complete_sets),
      csvNumberField(r.wasted_area_mm2, 2),
      csvNumberField(r.utilization_pct, 4),
      csvNumberField(r.elapsed_ms),
      r.valid ? "true" : "false",
    ]);
    const blob = new Blob([csvDocument([header, ...rows])], { type: "text/csv;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `nesting_bench_${records.length}.csv`;
    a.click();
    URL.revokeObjectURL(url);
  };

  // While the tab is hidden, keep rendering the last visible snapshot so streamed progress
  // frames do not re-render charts and tables nobody can see. Idempotent per render.
  const visibleRecordsRef = useRef(records);
  const visibleSummaryRef = useRef(summary);
  if (active) {
    visibleRecordsRef.current = records;
    visibleSummaryRef.current = summary;
  }
  const viewRecords = visibleRecordsRef.current;
  const viewSummary = visibleSummaryRef.current;

  const liveMetrics = useMemo(
    () => viewSummary ?? summarizeBenchRecords(viewRecords, seed, timeoutMs),
    [viewRecords, seed, viewSummary, timeoutMs]
  );

  // The run parameters of the shown rows: the finished summary when there is one, otherwise
  // what was sent for the live sweep still streaming.
  const runParams = summary
    ? { seed: summary.seed, timeoutMs: summary.timeout_ms }
    : source === "live"
      ? liveRunParams
      : null;
  const openContextRef = useRef({ source, jobId: liveJobId, runParams });
  openContextRef.current = { source, jobId: liveJobId, runParams };
  const handleOpenRow = useCallback(
    (fileName: string) => {
      const ctx = openContextRef.current;
      // Only a live sweep of this server process has a trustworthy per-file result cache.
      onOpenInStudio({
        fileName,
        jobId: ctx.source === "live" ? ctx.jobId : null,
        seed: ctx.runParams?.seed ?? null,
        timeoutMs: ctx.runParams?.timeoutMs ?? null,
      });
    },
    [onOpenInStudio]
  );

  const strideId = `${idPrefix}-stride`;
  const limitId = `${idPrefix}-limit`;
  const budgetId = `${idPrefix}-budget`;
  const seedId = `${idPrefix}-seed`;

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
              aria-label="Import bench.json"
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

          <div className="space-y-0.5">
            <label htmlFor={strideId} className="text-[10px] text-slate-400 block">
              Stride (≥1)
            </label>
            <input
              id={strideId}
              type="number"
              min={1}
              max={1000}
              value={stride}
              disabled={isRunning}
              onChange={(e) => setStride(Math.max(1, Number(e.target.value) || 1))}
              className="w-20 bg-slate-950 border border-slate-700 rounded px-2 py-1 text-xs font-mono-num"
            />
          </div>
          <div className="space-y-0.5">
            <label htmlFor={limitId} className="text-[10px] text-slate-400 block">
              Limit (1..1000)
            </label>
            <input
              id={limitId}
              type="number"
              min={1}
              max={1000}
              value={limit}
              disabled={isRunning}
              onChange={(e) => setLimit(Math.min(1000, Math.max(1, Number(e.target.value) || 1)))}
              className="w-24 bg-slate-950 border border-slate-700 rounded px-2 py-1 text-xs font-mono-num"
            />
          </div>
          <div className="space-y-0.5">
            <label htmlFor={budgetId} className="text-[10px] text-slate-400 block">
              Budget/File (ms)
            </label>
            <input
              id={budgetId}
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
          </div>
          <div className="space-y-0.5">
            <label htmlFor={seedId} className="text-[10px] text-slate-400 block">
              Seed
            </label>
            <input
              id={seedId}
              type="number"
              value={seed}
              disabled={isRunning}
              onChange={(e) => setSeed(Number(e.target.value) || 42)}
              className="w-20 bg-slate-950 border border-slate-700 rounded px-2 py-1 text-xs font-mono-num"
            />
          </div>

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
            <span className="font-mono-num text-cyan-300" aria-live="polite">
              {progressInfo.index} / {progressInfo.total} (
              {((progressInfo.index / progressInfo.total) * 100).toFixed(1)}%)
            </span>
          )}
        </div>

        {isRunning && progressInfo.total > 0 && (
          <div
            className="w-full h-1.5 bg-slate-800 rounded-full overflow-hidden"
            role="progressbar"
            aria-label="Benchmark sweep progress"
            aria-valuemin={0}
            aria-valuemax={progressInfo.total}
            aria-valuenow={progressInfo.index}
          >
            <div
              className="h-full bg-cyan-400 transition-all"
              style={{ width: `${(progressInfo.index / progressInfo.total) * 100}%` }}
            />
          </div>
        )}

        {errorMsg && (
          <div
            role="alert"
            className="p-2.5 rounded bg-rose-950/70 border border-rose-500/50 text-xs text-rose-200"
          >
            {errorMsg}
          </div>
        )}
      </div>

      {liveMetrics && <BenchKpis metrics={liveMetrics} />}

      {viewRecords.length > 0 && <BenchCharts records={viewRecords} />}

      <BenchTable records={viewRecords} onOpen={handleOpenRow} />
    </div>
  );
};

const BenchKpis = React.memo(function BenchKpis({ metrics }: { metrics: BenchSummary }) {
  return (
    <div className="grid grid-cols-2 md:grid-cols-6 gap-3">
      <div className="bg-slate-900 border border-slate-800 rounded-lg p-3">
        <div className="text-[11px] text-slate-400">Files Evaluated</div>
        <div className="text-xl font-bold font-mono-num text-slate-100">
          {metrics.files_evaluated}
        </div>
      </div>
      <div className="bg-slate-900 border border-slate-800 rounded-lg p-3">
        <div className="text-[11px] text-slate-400">Exact Validity</div>
        <div
          className={`text-xl font-bold font-mono-num flex items-center gap-1.5 ${
            metrics.invalid_count === 0 ? "text-emerald-400" : "text-rose-400"
          }`}
        >
          {metrics.invalid_count === 0 ? (
            <CheckCircle2 className="w-4 h-4" />
          ) : (
            <AlertTriangle className="w-4 h-4" />
          )}
          {metrics.valid_count}/{metrics.files_evaluated}
        </div>
      </div>
      <div className="bg-slate-900 border border-slate-800 rounded-lg p-3">
        <div className="text-[11px] text-slate-400">Mean Utilization</div>
        <div className="text-xl font-bold font-mono-num text-cyan-300">
          {metrics.mean_utilization_pct.toFixed(2)}%
        </div>
        <div className="text-[10px] font-mono-num text-slate-500">
          Med {metrics.median_utilization_pct.toFixed(2)}%
        </div>
      </div>
      <div className="bg-slate-900 border border-slate-800 rounded-lg p-3">
        <div className="text-[11px] text-slate-400">Mean Sets (n)</div>
        <div className="text-xl font-bold font-mono-num text-violet-300">
          {metrics.mean_sets.toFixed(2)}
        </div>
        <div className="text-[10px] font-mono-num text-slate-500">
          Total {metrics.total_sets.toLocaleString()}
        </div>
      </div>
      <div className="bg-slate-900 border border-slate-800 rounded-lg p-3">
        <div className="text-[11px] text-slate-400">Mean Wasted Area</div>
        <div className="text-lg font-bold font-mono-num text-amber-300">
          {(metrics.mean_wasted_area_mm2 / 1e6).toFixed(2)}M mm²
        </div>
      </div>
      <div className="bg-slate-900 border border-slate-800 rounded-lg p-3">
        <div className="text-[11px] text-slate-400">Latency (p50 / p95 / max)</div>
        <div className="text-sm font-bold font-mono-num text-slate-200 mt-1">
          {metrics.p50_ms} / {metrics.p95_ms} / {metrics.max_ms} ms
        </div>
      </div>
    </div>
  );
});

const BenchCharts = React.memo(function BenchCharts({ records }: { records: BenchFileRecord[] }) {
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

  // Scatter bounds (Pieces/Set vs Achieved Complete Sets n)
  const scatterBounds = useMemo(() => {
    let maxP = 10;
    let maxN = 5;
    for (const r of records) {
      maxP = Math.max(maxP, r.pieces_per_set);
      maxN = Math.max(maxN, r.complete_sets);
    }
    return { maxP, maxN };
  }, [records]);

  return (
    <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
      {/* Histogram: Utilization % */}
      <div className="bg-slate-900 border border-slate-800 rounded-lg p-4">
        <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400 mb-3">
          Fabric Utilization Distribution (%)
        </h3>
        <svg viewBox="0 0 460 180" className="w-full h-44" role="img" aria-label="Utilization histogram">
          {histBins.map((bin, idx) => {
            const barW = 36;
            const x = 32 + idx * 42;
            const h = (bin.count / maxBinCount) * 125;
            const y = 148 - h;
            return (
              <g key={bin.label}>
                <rect x={x} y={y} width={barW} height={h} rx={3} fill="#06b6d4" fillOpacity={0.75} />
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
        <svg
          viewBox="0 0 460 180"
          className="w-full h-44"
          role="img"
          aria-label="Pieces per set versus complete sets scatter plot"
        >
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
          {records.map((r, idx) => {
            const cx = 44 + (r.pieces_per_set / scatterBounds.maxP) * 392;
            const cy = 144 - (r.complete_sets / scatterBounds.maxN) * 124;
            return (
              <circle
                key={`${r.file_name}-${idx}`}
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
  );
});

const SORT_COLUMNS: Array<[SortKey, string]> = [
  ["file_name", "File"],
  ["pieces_per_set", "Pcs/Set"],
  ["complete_sets", "Sets (n)"],
  ["n_max", "n_max"],
  ["utilization_pct", "Util %"],
  ["wasted_area_mm2", "WA (mm²)"],
  ["elapsed_ms", "Time (ms)"],
];

const BenchTable = React.memo(function BenchTable({
  records,
  onOpen,
}: {
  records: BenchFileRecord[];
  onOpen: (fileName: string) => void;
}) {
  const [sortKey, setSortKey] = useState<SortKey>("file_name");
  const [sortAsc, setSortAsc] = useState(true);
  const [query, setQuery] = useState("");
  const [zeroSetsOnly, setZeroSetsOnly] = useState(false);
  const [page, setPage] = useState(0);
  const idPrefix = useId();

  const filteredSorted = useMemo(() => {
    const q = query.trim().toLowerCase();
    const filtered = records.filter(
      (r) => (!zeroSetsOnly || r.complete_sets === 0) && (!q || r.file_name.toLowerCase().includes(q))
    );
    filtered.sort((a, b) => {
      const av = a[sortKey];
      const bv = b[sortKey];
      if (typeof av === "string" && typeof bv === "string") {
        return sortAsc ? av.localeCompare(bv) : bv.localeCompare(av);
      }
      return sortAsc ? Number(av) - Number(bv) : Number(bv) - Number(av);
    });
    return filtered;
  }, [query, records, sortAsc, sortKey, zeroSetsOnly]);

  const pageCount = Math.max(1, Math.ceil(filteredSorted.length / PAGE_SIZE));
  const safePage = Math.min(page, pageCount - 1);
  const pageRows = filteredSorted.slice(safePage * PAGE_SIZE, (safePage + 1) * PAGE_SIZE);

  const toggleSort = (key: SortKey) => {
    setPage(0);
    if (sortKey === key) setSortAsc((v) => !v);
    else {
      setSortKey(key);
      setSortAsc(key === "file_name");
    }
  };

  const zeroCount = useMemo(() => records.filter((r) => r.complete_sets === 0).length, [records]);

  return (
    <div className="bg-slate-900 border border-slate-800 rounded-lg overflow-hidden">
      <div className="flex flex-wrap items-center gap-3 px-3 py-2 border-b border-slate-800 text-xs">
        <input
          type="search"
          aria-label="Filter benchmark files by name"
          placeholder="Filter file name..."
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setPage(0);
          }}
          className="w-56 bg-slate-950 border border-slate-700 rounded px-2 py-1 text-xs font-mono-num text-slate-200 focus:outline-none focus:border-cyan-500"
        />
        <div className="flex items-center gap-1.5">
          <input
            id={`${idPrefix}-zero`}
            type="checkbox"
            checked={zeroSetsOnly}
            onChange={(e) => {
              setZeroSetsOnly(e.target.checked);
              setPage(0);
            }}
            className="h-3.5 w-3.5 accent-cyan-500"
          />
          <label htmlFor={`${idPrefix}-zero`} className="text-slate-300">
            Only 0-set files ({zeroCount})
          </label>
        </div>
        <span className="ml-auto font-mono-num text-slate-400">
          {filteredSorted.length} of {records.length} rows
        </span>
      </div>
      <div className="max-h-96 overflow-y-auto">
        <table className="w-full text-left text-xs">
          <thead className="bg-slate-900/95 sticky top-0 border-b border-slate-800 text-slate-400">
            <tr>
              {SORT_COLUMNS.map(([k, label]) => (
                <th
                  key={k}
                  scope="col"
                  aria-sort={sortKey === k ? (sortAsc ? "ascending" : "descending") : "none"}
                  className="px-3 py-2"
                >
                  <button
                    type="button"
                    onClick={() => toggleSort(k)}
                    className="inline-flex items-center gap-1 hover:text-cyan-300 select-none"
                  >
                    {label}
                    <span aria-hidden="true">{sortKey === k ? (sortAsc ? "▲" : "▼") : ""}</span>
                  </button>
                </th>
              ))}
              <th scope="col" className="px-3 py-2">
                Valid
              </th>
              <th scope="col" className="px-3 py-2 text-right">
                Action
              </th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-800/70 font-mono-num">
            {pageRows.map((r, idx) => (
              <tr key={`${r.file_name}-${idx}`} className="hover:bg-slate-800/40">
                <td className="px-3 py-1.5 text-slate-200">{r.file_name}</td>
                <td className="px-3 py-1.5 text-slate-300">
                  {r.pieces_per_set} ({r.piece_types}t)
                </td>
                <td className="px-3 py-1.5 text-cyan-300 font-semibold">{r.complete_sets}</td>
                <td className="px-3 py-1.5 text-slate-400">{r.n_max}</td>
                <td className="px-3 py-1.5 text-emerald-300">{r.utilization_pct.toFixed(2)}%</td>
                <td className="px-3 py-1.5 text-amber-300">
                  {Math.round(r.wasted_area_mm2).toLocaleString()}
                </td>
                <td className="px-3 py-1.5 text-slate-300">{r.elapsed_ms}</td>
                <td className="px-3 py-1.5">
                  <span
                    className={`px-1.5 py-0.5 rounded text-[10px] ${
                      r.valid ? "bg-emerald-500/15 text-emerald-300" : "bg-rose-500/20 text-rose-300"
                    }`}
                  >
                    {r.valid ? "VALID" : "INVALID"}
                  </span>
                </td>
                <td className="px-3 py-1.5 text-right">
                  <button
                    type="button"
                    onClick={() => onOpen(r.file_name)}
                    aria-label={`Open ${r.file_name} in CAD Studio`}
                    className="inline-flex items-center gap-1 px-2 py-0.5 rounded bg-slate-800 hover:bg-cyan-600 text-slate-200 hover:text-white text-[11px]"
                  >
                    <ExternalLink className="w-3 h-3" />
                    Open in CAD
                  </button>
                </td>
              </tr>
            ))}
            {pageRows.length === 0 && (
              <tr>
                <td colSpan={9} className="px-3 py-8 text-center text-slate-500 font-sans">
                  {records.length === 0
                    ? "Run a batch sweep, load the 1,000-file preset, or import a CLI bench.json file."
                    : "No rows match the current filter."}
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
      {pageCount > 1 && (
        <nav
          aria-label="Benchmark table pages"
          className="flex items-center justify-between px-3 py-1.5 text-[11px] text-slate-400 border-t border-slate-800"
        >
          <button
            type="button"
            disabled={safePage === 0}
            onClick={() => setPage(safePage - 1)}
            className="px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 disabled:opacity-40"
          >
            Previous
          </button>
          <span className="font-mono-num" aria-live="polite">
            Page {safePage + 1} of {pageCount} · rows {safePage * PAGE_SIZE + 1}–
            {Math.min((safePage + 1) * PAGE_SIZE, filteredSorted.length)}
          </span>
          <button
            type="button"
            disabled={safePage >= pageCount - 1}
            onClick={() => setPage(safePage + 1)}
            className="px-2 py-0.5 rounded bg-slate-800 hover:bg-slate-700 disabled:opacity-40"
          >
            Next
          </button>
        </nav>
      )}
    </div>
  );
});
