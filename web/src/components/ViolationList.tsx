import React, { useMemo } from "react";
import { AlertTriangle, CheckCircle2, Crosshair, Magnet } from "lucide-react";
import type {
  EditorPlacementState,
  InputSpec,
  ValidationReport,
  Violation,
} from "../types/nesting";
import { planViolationSnap, SNAP_TARGET_CLEARANCE_MM } from "../lib/violation-snap";

interface ViolationListProps {
  report: ValidationReport | null;
  input: InputSpec;
  states: EditorPlacementState[];
  isSolving: boolean;
  isValidating: boolean;
  errorBanner?: string | null;
  validationError?: string | null;
  onFocusViolation: (v: Violation) => void;
  onSnapViolation: (v: Violation) => void;
}

const KIND_BADGE: Partial<Record<Violation["kind"], string>> = {
  ForbiddenZoneViolation: "bg-red-500/20 text-red-300 border-red-500/40",
  AngleConstraintViolation: "bg-fuchsia-500/20 text-fuchsia-300 border-fuchsia-500/40",
  RigidFitError: "bg-fuchsia-500/20 text-fuchsia-300 border-fuchsia-500/40",
};

export const ViolationList: React.FC<ViolationListProps> = ({
  report,
  input,
  states,
  isSolving,
  isValidating,
  errorBanner,
  validationError,
  onFocusViolation,
  onSnapViolation,
}) => {
  const busy = isValidating || isSolving;

  // Snap plans are only meaningful while the report matches the current layout revision.
  const snapPlans = useMemo(() => {
    if (!report || report.valid || busy) return null;
    return report.violations.map((v) => planViolationSnap(v, input, states));
  }, [busy, input, report, states]);

  return (
    <div className="flex flex-col flex-1 min-h-0 p-4 gap-3 overflow-y-auto">
      <div className="flex items-center justify-between">
        <h2 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
          IEEE-754 Vector Checker
        </h2>
        <span className="text-[10px] font-mono-num text-slate-500">ε = 1e-6 · g = 1.0 mm</span>
      </div>

      {errorBanner && (
        <div
          role="alert"
          className="p-2.5 rounded-md bg-rose-950/80 border border-rose-500/60 text-xs text-rose-200"
        >
          {errorBanner}
        </div>
      )}

      {validationError && (
        <div
          role="status"
          className="p-2.5 rounded-md bg-amber-950/70 border border-amber-500/60 text-xs text-amber-200"
        >
          Checker unavailable for the current revision: {validationError}
        </div>
      )}

      {isValidating ? (
        <div
          role="status"
          className="p-3 rounded-md bg-slate-900 border border-slate-700 text-xs text-cyan-300"
        >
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

            <ul className="space-y-1.5">
              {report.violations.map((v, idx) => {
                const plan = snapPlans?.[idx] ?? null;
                const canSnap = !busy && plan !== null && plan.ok;
                const snapTitle = busy
                  ? "Wait for validation to finish"
                  : plan && !plan.ok
                    ? plan.reason
                    : `Move the unlocked piece to ${SNAP_TARGET_CLEARANCE_MM} mm clearance / inside the sheet`;
                const canFocus = !busy && (v.witness_a !== null || v.placement_index_a !== null);
                const showSnap = v.kind === "ClearanceViolation" || v.kind === "OutOfBounds";
                return (
                  <li
                    key={idx}
                    className="p-2.5 rounded-md bg-slate-900/90 border border-slate-800"
                  >
                    <div className="flex items-center justify-between gap-2 mb-1">
                      <span
                        className={`text-[10px] font-semibold uppercase px-1.5 py-0.5 rounded border ${
                          KIND_BADGE[v.kind] ?? "bg-rose-500/20 text-rose-300 border-rose-500/30"
                        }`}
                      >
                        {v.kind}
                      </span>
                      <div className="flex items-center gap-1">
                        <button
                          type="button"
                          disabled={!canFocus}
                          onClick={() => onFocusViolation(v)}
                          className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] text-cyan-300 hover:bg-slate-800 disabled:opacity-40 disabled:hover:bg-transparent"
                          aria-label={`Focus ${v.kind} ${idx + 1}`}
                        >
                          <Crosshair className="w-3 h-3" />
                          Focus
                        </button>
                        {showSnap && (
                          <button
                            type="button"
                            disabled={!canSnap}
                            onClick={() => onSnapViolation(v)}
                            title={snapTitle}
                            className="inline-flex items-center gap-1 px-1.5 py-0.5 rounded text-[10px] text-amber-300 hover:bg-slate-800 disabled:opacity-40 disabled:hover:bg-transparent"
                            aria-label={`Snap ${v.kind} ${idx + 1}: ${snapTitle}`}
                          >
                            <Magnet className="w-3 h-3" />
                            Snap
                          </button>
                        )}
                      </div>
                    </div>
                    <div className="text-xs text-slate-300 leading-snug">{v.message}</div>
                  </li>
                );
              })}
            </ul>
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
