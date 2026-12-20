import React from "react";
import { AlertTriangle, CheckCircle2, Crosshair } from "lucide-react";
import type { Point2D, ValidationReport } from "../types/nesting";

interface ViolationListProps {
  report: ValidationReport | null;
  isValidating?: boolean;
  errorBanner?: string | null;
  onFocusPoint: (pt: Point2D) => void;
}

export const ViolationList: React.FC<ViolationListProps> = ({
  report,
  isValidating = false,
  errorBanner,
  onFocusPoint,
}) => {
  return (
    <div className="flex flex-col flex-1 min-h-0 p-4 gap-3 overflow-y-auto">
      <div className="flex items-center justify-between">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
          IEEE-754 Vector Checker
        </h2>
        <span className="text-[10px] font-mono-num text-slate-500">ε = 1e-6 · g = 1.0 mm</span>
      </div>

      {errorBanner && (
        <div className="p-2.5 rounded-md bg-rose-950/80 border border-rose-500/60 text-xs text-rose-200">
          {errorBanner}
        </div>
      )}

      {isValidating ? (
        <div className="p-3 rounded-md bg-slate-900 border border-slate-700 text-xs text-cyan-300">
          Validating exact geometry via Rust kernel...
        </div>
      ) : report ? (
        report.valid ? (
          <div className="p-3 rounded-md bg-emerald-950/60 border border-emerald-500/50 flex items-start gap-2.5">
            <CheckCircle2 className="w-4 h-4 text-emerald-400 shrink-0 mt-0.5" />
            <div className="text-xs space-y-1">
              <div className="font-semibold text-emerald-200">
                100% Exact IEEE-754 Valid
              </div>
              <div className="text-emerald-300/80 font-mono-num">
                Sets: {report.complete_sets} · Violations: 0
                {report.min_clearance_mm !== null &&
                  ` · Min Gap: ${report.min_clearance_mm.toFixed(4)} mm`}
              </div>
            </div>
          </div>
        ) : (
          <div className="space-y-2">
            <div className="p-2.5 rounded-md bg-rose-950/70 border border-rose-500/50 flex items-center gap-2 text-xs text-rose-200 font-semibold">
              <AlertTriangle className="w-4 h-4 text-rose-400 shrink-0" />
              <span>
                {report.violations.length} violation{report.violations.length === 1 ? "" : "s"}
                {report.truncated ? " (truncated at 256)" : ""}
              </span>
            </div>

            <div className="space-y-1.5">
              {report.violations.map((v, idx) => (
                <button
                  key={idx}
                  type="button"
                  onClick={() => {
                    if (v.witness_a) onFocusPoint(v.witness_a);
                  }}
                  disabled={!v.witness_a}
                  className="w-full text-left p-2.5 rounded-md bg-slate-900/90 hover:bg-slate-800 border border-slate-800 hover:border-rose-500/50 transition disabled:hover:bg-slate-900/90"
                >
                  <div className="flex items-center justify-between gap-2 mb-1">
                    <span className="text-[10px] font-semibold uppercase px-1.5 py-0.5 rounded bg-rose-500/20 text-rose-300 border border-rose-500/30">
                      {v.kind}
                    </span>
                    {v.witness_a && (
                      <span className="inline-flex items-center gap-1 text-[10px] text-cyan-400">
                        <Crosshair className="w-3 h-3" />
                        Focus
                      </span>
                    )}
                  </div>
                  <div className="text-xs text-slate-300 leading-snug">{v.message}</div>
                </button>
              ))}
            </div>
          </div>
        )
      ) : (
        <div className="text-xs text-slate-500">
          Run Auto-Solver or import placements.json to inspect exact geometric compliance.
        </div>
      )}
    </div>
  );
};
