import React, { useId, useRef } from "react";
import { Download, Play, Square, Upload, FileJson, Sparkles } from "lucide-react";
import type { BudgetPreset, ValidationReport } from "../types/nesting";

interface SolverPanelProps {
  preset: BudgetPreset;
  customSeconds: number;
  isSolving: boolean;
  elapsedMs: number;
  report: ValidationReport | null;
  datasetFiles: string[];
  selectedDataset: string;
  onPresetChange: (preset: BudgetPreset) => void;
  onCustomSecondsChange: (sec: number) => void;
  onStartSolve: () => void;
  onStopSolve: () => void;
  onLoadSample: () => void;
  onSelectDataset: (name: string) => void;
  onUploadInput: (file: File) => void;
  onUploadPlacements: (file: File) => void;
  onExportPlacements: () => void;
  normalizeSetIds: boolean;
  onNormalizeSetIdsChange: (value: boolean) => void;
}

export const SolverPanel: React.FC<SolverPanelProps> = ({
  preset,
  customSeconds,
  isSolving,
  elapsedMs,
  report,
  datasetFiles,
  selectedDataset,
  onPresetChange,
  onCustomSecondsChange,
  onStartSolve,
  onStopSolve,
  onLoadSample,
  onSelectDataset,
  onUploadInput,
  onUploadPlacements,
  onExportPlacements,
  normalizeSetIds,
  onNormalizeSetIdsChange,
}) => {
  const idPrefix = useId();
  const datasetSelectId = `${idPrefix}-dataset`;
  const customSecondsId = `${idPrefix}-custom-seconds`;
  const normalizeId = `${idPrefix}-normalize`;
  const inputFileRef = useRef<HTMLInputElement | null>(null);
  const outputFileRef = useRef<HTMLInputElement | null>(null);

  return (
    <div className="flex flex-col gap-4 p-4 border-b border-slate-800">
      {/* Input / Output File Controls */}
      <div className="space-y-2">
        <div className="flex items-center justify-between">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
            Pattern Input &amp; Export
          </h2>
          <button
            type="button"
            onClick={onLoadSample}
            disabled={isSolving}
            className="inline-flex items-center gap-1 text-xs text-cyan-400 hover:text-cyan-300 disabled:opacity-40"
          >
            <Sparkles className="w-3.5 h-3.5" />
            Sample Fixture
          </button>
        </div>

        <div className="grid grid-cols-2 gap-2">
          <button
            type="button"
            disabled={isSolving}
            onClick={() => inputFileRef.current?.click()}
            className="flex items-center justify-center gap-1.5 px-2.5 py-2 rounded-md bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 border border-slate-700 disabled:opacity-40"
          >
            <Upload className="w-3.5 h-3.5" />
            Load input.json
          </button>
          <button
            type="button"
            disabled={isSolving}
            onClick={() => outputFileRef.current?.click()}
            className="flex items-center justify-center gap-1.5 px-2.5 py-2 rounded-md bg-slate-800 hover:bg-slate-700 text-xs font-medium text-slate-200 border border-slate-700 disabled:opacity-40"
          >
            <FileJson className="w-3.5 h-3.5" />
            Inspect JSON
          </button>
        </div>
        <input
          ref={inputFileRef}
          type="file"
          accept=".json,application/json"
          className="hidden"
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (f) onUploadInput(f);
            e.target.value = "";
          }}
        />
        <input
          ref={outputFileRef}
          type="file"
          accept=".json,application/json"
          className="hidden"
          onChange={(e) => {
            const f = e.target.files?.[0];
            if (f) onUploadPlacements(f);
            e.target.value = "";
          }}
        />

        {datasetFiles.length > 0 && (
          <div className="space-y-1">
            <label htmlFor={datasetSelectId} className="text-[11px] text-slate-400">
              Official Dataset ({datasetFiles.length} files)
            </label>
            <select
              id={datasetSelectId}
              value={selectedDataset}
              disabled={isSolving}
              onChange={(e) => {
                if (e.target.value) onSelectDataset(e.target.value);
              }}
              className="w-full bg-slate-900 border border-slate-700 rounded-md px-2.5 py-1.5 text-xs text-slate-200 font-mono-num focus:outline-none focus:border-cyan-500"
            >
              <option value="">-- Select set_XXXXXX.json --</option>
              {datasetFiles.map((f) => (
                <option key={f} value={f}>
                  {f}
                </option>
              ))}
            </select>
          </div>
        )}
      </div>

      {/* Runtime Budget Presets */}
      <div className="space-y-2">
        <div className="flex items-center justify-between">
          <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
            Auto-Solver Budget (≤ 115s)
          </h2>
          <span className="text-[11px] font-mono-num text-slate-400">
            {(elapsedMs / 1000).toFixed(2)}s
          </span>
        </div>

        <div className="grid grid-cols-4 gap-1.5">
          {(
            [
              { id: "Fast5s", label: "Fast 5s" },
              { id: "Balanced30s", label: "30s" },
              { id: "Max115s", label: "Max 115s" },
              { id: "Custom", label: "Custom" },
            ] as const
          ).map((item) => (
            <button
              key={item.id}
              type="button"
              disabled={isSolving}
              aria-pressed={preset === item.id}
              onClick={() => onPresetChange(item.id)}
              className={`px-2 py-1.5 rounded text-xs font-medium border transition ${
                preset === item.id
                  ? "bg-cyan-500/20 border-cyan-400 text-cyan-200"
                  : "bg-slate-900 border-slate-700 text-slate-300 hover:bg-slate-800"
              }`}
            >
              {item.label}
            </button>
          ))}
        </div>

        {preset === "Custom" && (
          <div className="flex items-center gap-2">
            <input
              id={customSecondsId}
              type="number"
              min={1}
              max={115}
              value={customSeconds}
              disabled={isSolving}
              onChange={(e) =>
                onCustomSecondsChange(Math.min(115, Math.max(1, Number(e.target.value) || 1)))
              }
              className="w-24 bg-slate-900 border border-slate-700 rounded px-2 py-1 text-xs font-mono-num text-slate-100"
            />
            <label htmlFor={customSecondsId} className="text-xs text-slate-400">
              seconds (1..115)
            </label>
          </div>
        )}

        <div className="flex gap-2 pt-1">
          {!isSolving ? (
            <button
              type="button"
              onClick={onStartSolve}
              className="flex-1 flex items-center justify-center gap-1.5 px-3 py-2 rounded-md bg-cyan-500 hover:bg-cyan-400 text-slate-950 font-semibold text-xs shadow-sm"
            >
              <Play className="w-3.5 h-3.5 fill-current" />
              Run Auto-Solver
            </button>
          ) : (
            <button
              type="button"
              onClick={onStopSolve}
              className="flex-1 flex items-center justify-center gap-1.5 px-3 py-2 rounded-md bg-rose-500 hover:bg-rose-400 text-white font-semibold text-xs"
            >
              <Square className="w-3.5 h-3.5 fill-current" />
              Stop Solver
            </button>
          )}
          <button
            type="button"
            onClick={onExportPlacements}
            disabled={isSolving}
            className="flex items-center justify-center gap-1.5 px-3 py-2 rounded-md bg-emerald-600 hover:bg-emerald-500 text-white font-semibold text-xs disabled:opacity-40"
            title="Export 12-decimal placements.json"
          >
            <Download className="w-3.5 h-3.5" />
            Export
          </button>
        </div>

        <div className="flex items-center gap-2 pt-0.5">
          <input
            id={normalizeId}
            type="checkbox"
            checked={normalizeSetIds}
            disabled={isSolving}
            onChange={(e) => onNormalizeSetIdsChange(e.target.checked)}
            className="h-3.5 w-3.5 accent-cyan-500"
          />
          <label htmlFor={normalizeId} className="text-[11px] text-slate-300">
            Normalize set_id (1..n) on export
          </label>
        </div>
      </div>

      {/* Live Telemetry Cards */}
      <div className="grid grid-cols-2 gap-2">
        <div className="bg-slate-900/90 border border-slate-800 rounded-md p-2.5">
          <div className="text-[11px] text-slate-400">Complete Sets (n)</div>
          <div className="text-lg font-bold font-mono-num text-cyan-300">
            {report ? report.complete_sets : 0}
            <span className="text-xs font-normal text-slate-500">
              {" "}
              / {report ? report.n_max : "—"}
            </span>
          </div>
        </div>
        <div className="bg-slate-900/90 border border-slate-800 rounded-md p-2.5">
          <div className="text-[11px] text-slate-400">Utilization</div>
          <div className="text-lg font-bold font-mono-num text-emerald-300">
            {report ? `${report.utilization_pct.toFixed(2)}%` : "0.00%"}
          </div>
        </div>
        <div className="bg-slate-900/90 border border-slate-800 rounded-md p-2.5 col-span-2">
          <div className="flex items-center justify-between">
            <span className="text-[11px] text-slate-400">Wasted Area (WA)</span>
            <span className="text-xs font-mono-num text-amber-300">
              {report ? `${Math.round(report.wasted_area_mm2).toLocaleString()} mm²` : "—"}
            </span>
          </div>
        </div>
      </div>
    </div>
  );
};
