import React, { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import {
  Lock,
  Unlock,
  Plus,
  Trash2,
  RotateCcw,
  Undo2,
  Redo2,
  Wand2,
  Circle,
  Pentagon,
} from "lucide-react";
import type { EditorPlacementState, InputSpec, RigidPose } from "../types/nesting";
import { isCirclePiece } from "../types/nesting";
import { signedArea2D } from "../lib/coords";
import { degToRad, radToDeg } from "../lib/rigid";
import { setColor } from "./CadCanvas";

interface PieceInspectorProps {
  input: InputSpec;
  states: EditorPlacementState[];
  selectedInstanceId: string | null;
  isSolving: boolean;
  canUndo: boolean;
  canRedo: boolean;
  onSelectInstance: (instanceId: string | null) => void;
  onCommitPoseEdit: (instanceId: string, nextPose: { cx: number; cy: number; thetaRad: number }) => void;
  onToggleLockPiece: (instanceId: string) => void;
  onToggleLockSet: (setId: number, lockAll: boolean) => void;
  onDeleteSet: (setId: number) => void;
  onAddCompleteSet: () => void;
  onUndo: () => void;
  onRedo: () => void;
  onSolveRemaining: () => void;
  /**
   * Receives an imperative callback that synchronously commits any typed-but-uncommitted
   * pose edit to the instance it was typed for. The parent calls it before changing the
   * selection or starting a canvas interaction, so edits are never lost to unmounts.
   */
  flushPendingEditRef?: React.MutableRefObject<(() => void) | null>;
}

type PoseField = "cx" | "cy" | "deg";
/** Display precision (decimal places) of the numeric pose fields. */
const POSE_DISPLAY_DIGITS = 4;

interface EditBuffer {
  instanceId: string | null;
  values: Record<PoseField, string>;
  dirty: readonly PoseField[];
}

function formatPoseField(pose: RigidPose, field: PoseField): string {
  const v = field === "cx" ? pose.cx : field === "cy" ? pose.cy : radToDeg(pose.thetaRad);
  return v.toFixed(POSE_DISPLAY_DIGITS);
}

function formatPose(pose: RigidPose | null): Record<PoseField, string> {
  return {
    cx: pose ? formatPoseField(pose, "cx") : "",
    cy: pose ? formatPoseField(pose, "cy") : "",
    deg: pose ? formatPoseField(pose, "deg") : "",
  };
}

/** Parses a typed numeric field; blank or non-finite text is rejected (never coerced to 0). */
function parseField(text: string): number | null {
  if (text.trim() === "") return null;
  const n = Number(text);
  return Number.isFinite(n) ? n : null;
}

export const PieceInspector: React.FC<PieceInspectorProps> = ({
  input,
  states,
  selectedInstanceId,
  isSolving,
  canUndo,
  canRedo,
  onSelectInstance,
  onCommitPoseEdit,
  onToggleLockPiece,
  onToggleLockSet,
  onDeleteSet,
  onAddCompleteSet,
  onUndo,
  onRedo,
  onSolveRemaining,
  flushPendingEditRef,
}) => {
  const fieldIdPrefix = useId();
  const pieceMap = useMemo(() => {
    const map = new Map(input.pieces.map((p) => [p.id, p]));
    return map;
  }, [input.pieces]);

  const selectedState = useMemo(
    () => states.find((s) => s.instanceId === selectedInstanceId) ?? null,
    [states, selectedInstanceId]
  );

  const selectedPieceDef = selectedState ? pieceMap.get(selectedState.piece_id) : undefined;
  const selectedIsCircle = selectedPieceDef ? isCirclePiece(selectedPieceDef) : false;

  const [edit, setEditState] = useState<EditBuffer>({
    instanceId: null,
    values: formatPose(null),
    dirty: [],
  });
  // Synchronous mirror of `edit` so the imperative flush sees keystrokes before React re-renders.
  const editRef = useRef(edit);
  const setEdit = useCallback((next: EditBuffer) => {
    editRef.current = next;
    setEditState(next);
  }, []);

  const contextRef = useRef({ state: selectedState, isCircle: selectedIsCircle, isSolving });
  contextRef.current = { state: selectedState, isCircle: selectedIsCircle, isSolving };

  const selectedId = selectedState?.instanceId ?? null;
  const pose = selectedState?.pose ?? null;
  const poseCx = pose?.cx;
  const poseCy = pose?.cy;
  const poseTheta = pose?.thetaRad;

  // Refresh displayed values from the authoritative pose. Fields the user is still editing on
  // the same instance keep their typed text; a selection change discards nothing because the
  // parent flushes pending edits before reselecting.
  useEffect(() => {
    const prev = editRef.current;
    const currentPose = contextRef.current.state?.pose ?? null;
    const keepDirty = prev.instanceId === selectedId && currentPose ? prev.dirty : [];
    const formatted = formatPose(currentPose);
    const values = { ...formatted };
    for (const f of keepDirty) values[f] = prev.values[f];
    setEdit({ instanceId: selectedId, values, dirty: keepDirty });
  }, [selectedId, poseCx, poseCy, poseTheta, setEdit]);

  const commitPendingEdit = useCallback(() => {
    const buf = editRef.current;
    if (buf.dirty.length === 0) return;
    const { state, isCircle, isSolving: solving } = contextRef.current;
    if (!state || state.instanceId !== buf.instanceId || !state.pose || state.locked || solving) {
      setEdit({ ...buf, values: formatPose(state?.pose ?? null), dirty: [] });
      return;
    }
    const base = state.pose;
    const isDirty = (f: PoseField) => buf.dirty.includes(f);
    const cx = isDirty("cx") ? parseField(buf.values.cx) : base.cx;
    const cy = isDirty("cy") ? parseField(buf.values.cy) : base.cy;
    const deg = isDirty("deg") && !isCircle ? parseField(buf.values.deg) : null;
    if (cx === null || cy === null || (isDirty("deg") && !isCircle && deg === null)) {
      setEdit({ ...buf, values: formatPose(base), dirty: [] });
      return;
    }
    // Untouched fields keep the exact pose value, so display rounding never mutates geometry.
    const thetaRad = isCircle ? 0 : deg !== null ? degToRad(deg) : base.thetaRad;
    const next: RigidPose = { cx, cy, thetaRad };
    setEdit({ instanceId: buf.instanceId, values: formatPose(next), dirty: [] });
    if (cx === base.cx && cy === base.cy && thetaRad === base.thetaRad) return;
    onCommitPoseEdit(state.instanceId, next);
  }, [onCommitPoseEdit, setEdit]);

  useEffect(() => {
    if (!flushPendingEditRef) return;
    flushPendingEditRef.current = commitPendingEdit;
    return () => {
      if (flushPendingEditRef.current === commitPendingEdit) flushPendingEditRef.current = null;
    };
  }, [flushPendingEditRef, commitPendingEdit]);

  const handleFieldChange = (field: PoseField, text: string) => {
    const buf = editRef.current;
    setEdit({
      ...buf,
      values: { ...buf.values, [field]: text },
      dirty: buf.dirty.includes(field) ? buf.dirty : [...buf.dirty, field],
    });
  };

  const handleFieldKeyDown = (field: PoseField, e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") {
      commitPendingEdit();
    } else if (e.key === "Escape") {
      const buf = editRef.current;
      const p = contextRef.current.state?.pose ?? null;
      if (!p) return;
      setEdit({
        ...buf,
        values: { ...buf.values, [field]: formatPoseField(p, field) },
        dirty: buf.dirty.filter((f) => f !== field),
      });
    }
  };

  const fieldInputProps = (field: PoseField) => ({
    id: `${fieldIdPrefix}-${field}`,
    type: "number" as const,
    step: "any",
    value: edit.values[field],
    disabled: !selectedState || selectedState.locked || isSolving,
    "aria-invalid": edit.dirty.includes(field) && parseField(edit.values[field]) === null,
    onChange: (e: React.ChangeEvent<HTMLInputElement>) => handleFieldChange(field, e.target.value),
    onBlur: commitPendingEdit,
    onKeyDown: (e: React.KeyboardEvent<HTMLInputElement>) => handleFieldKeyDown(field, e),
    className: `w-full bg-slate-900 border rounded px-2 py-1 text-xs font-mono-num text-slate-100 disabled:opacity-50 ${
      edit.dirty.includes(field) ? "border-cyan-500" : "border-slate-700"
    }`,
  });

  const rotateSelectedBy = (deltaDeg: number) => {
    if (!selectedState || !selectedState.pose || selectedState.locked || selectedIsCircle || isSolving) {
      return;
    }
    const nextDeg = radToDeg(selectedState.pose.thetaRad) + deltaDeg;
    onCommitPoseEdit(selectedState.instanceId, {
      cx: selectedState.pose.cx,
      cy: selectedState.pose.cy,
      thetaRad: degToRad(nextDeg),
    });
  };

  const setsGrouped = useMemo(() => {
    const map = new Map<number, EditorPlacementState[]>();
    for (const s of states) {
      const arr = map.get(s.set_id) ?? [];
      arr.push(s);
      map.set(s.set_id, arr);
    }
    return Array.from(map.entries()).sort((a, b) => a[0] - b[0]);
  }, [states]);

  const totalQtyPerSet = useMemo(
    () => input.pieces.reduce((acc, p) => acc + p.quantity, 0),
    [input.pieces]
  );

  const lockedCount = useMemo(() => states.filter((s) => s.locked).length, [states]);

  return (
    <aside className="w-80 shrink-0 border-r border-slate-800 bg-slate-950 flex flex-col min-h-0">
      {/* Top Action Bar: Undo/Redo & HITL Compaction */}
      <div className="p-3 border-b border-slate-800 space-y-2.5">
        <div className="flex items-center justify-between gap-2">
          <span className="text-xs font-semibold uppercase tracking-wider text-slate-400">
            CAD Editor &amp; HITL
          </span>
          <div className="flex items-center gap-1">
            <button
              type="button"
              disabled={!canUndo || isSolving}
              onClick={onUndo}
              className="p-1.5 rounded bg-slate-900 border border-slate-700 text-slate-300 hover:bg-slate-800 disabled:opacity-35"
              title="Undo (Ctrl+Z)"
            >
              <Undo2 className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              disabled={!canRedo || isSolving}
              onClick={onRedo}
              className="p-1.5 rounded bg-slate-900 border border-slate-700 text-slate-300 hover:bg-slate-800 disabled:opacity-35"
              title="Redo (Ctrl+Y)"
            >
              <Redo2 className="w-3.5 h-3.5" />
            </button>
          </div>
        </div>

        <button
          type="button"
          disabled={isSolving}
          onClick={onSolveRemaining}
          className="w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-md bg-violet-600 hover:bg-violet-500 text-white text-xs font-semibold shadow-sm disabled:opacity-40"
          title="Keep locked pieces immutable and optimize/complete remaining sets"
        >
          <Wand2 className="w-3.5 h-3.5" />
          Solve / Compact Remaining ({lockedCount} locked)
        </button>
      </div>

      {/* Selected Piece Precision Controls */}
      <div className="p-3 border-b border-slate-800 space-y-2.5">
        <div className="flex items-center justify-between">
          <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
            Selected Piece
          </h3>
          {selectedState && (
            <button
              type="button"
              disabled={isSolving}
              onClick={() => onToggleLockPiece(selectedState.instanceId)}
              className={`inline-flex items-center gap-1 px-2 py-0.5 rounded text-[11px] font-medium border ${
                selectedState.locked
                  ? "bg-amber-500/20 border-amber-400/60 text-amber-200"
                  : "bg-slate-900 border-slate-700 text-slate-300 hover:bg-slate-800"
              }`}
              title="Toggle Lock (L)"
            >
              {selectedState.locked ? (
                <>
                  <Lock className="w-3 h-3" /> Locked
                </>
              ) : (
                <>
                  <Unlock className="w-3 h-3" /> Unlocked
                </>
              )}
            </button>
          )}
        </div>

        {selectedState ? (
          selectedState.pose ? (
            <div className="space-y-2">
              <div className="text-xs font-mono-num text-cyan-300">
                Set {selectedState.set_id} · {selectedState.piece_id}{" "}
                <span className="text-slate-500">
                  ({selectedIsCircle ? "Circle" : "Polygon"})
                </span>
              </div>

              <div className="grid grid-cols-2 gap-2">
                <div className="space-y-0.5">
                  <label htmlFor={`${fieldIdPrefix}-cx`} className="text-[10px] text-slate-400">
                    Centroid X (mm)
                  </label>
                  <input {...fieldInputProps("cx")} />
                </div>
                <div className="space-y-0.5">
                  <label htmlFor={`${fieldIdPrefix}-cy`} className="text-[10px] text-slate-400">
                    Centroid Y (mm)
                  </label>
                  <input {...fieldInputProps("cy")} />
                </div>
              </div>

              {!selectedIsCircle && (
                <div className="space-y-1.5">
                  <div className="flex items-end gap-2">
                    <div className="flex-1 space-y-0.5">
                      <label htmlFor={`${fieldIdPrefix}-deg`} className="text-[10px] text-slate-400">
                        Angle θ (0°..360° CCW)
                      </label>
                      <input {...fieldInputProps("deg")} />
                    </div>
                    <button
                      type="button"
                      disabled={selectedState.locked || isSolving}
                      onClick={() => rotateSelectedBy(90)}
                      className="px-2 py-1 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-[11px] font-mono-num text-slate-200 disabled:opacity-40"
                      title="Rotate +90° CCW (R)"
                    >
                      <RotateCcw className="w-3 h-3 inline mr-0.5" />
                      +90°
                    </button>
                    <button
                      type="button"
                      disabled={selectedState.locked || isSolving}
                      onClick={() => rotateSelectedBy(180)}
                      className="px-2 py-1 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-[11px] font-mono-num text-slate-200 disabled:opacity-40"
                      title="Rotate 180°"
                    >
                      180°
                    </button>
                  </div>
                </div>
              )}
            </div>
          ) : (
            <div className="text-xs text-amber-300/90 bg-amber-950/50 border border-amber-500/40 rounded p-2">
              Read-only diagnostic placement (rigid pose could not be recovered from external file).
            </div>
          )
        ) : (
          <div className="text-xs text-slate-500">
            Click a piece on the canvas to drag, rotate (CCW), lock (`L`), nudge (arrow keys:
            1 mm, Shift 10 mm, Alt 0.1 mm), turn (`[` / `]`), or edit coordinates.
          </div>
        )}
      </div>

      {/* Placed Sets Manager */}
      <div className="flex-1 min-h-0 overflow-y-auto p-3 space-y-4">
        <div className="space-y-2">
          <div className="flex items-center justify-between">
            <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
              Placed Sets ({setsGrouped.length})
            </h3>
            <button
              type="button"
              disabled={isSolving}
              onClick={onAddCompleteSet}
              className="inline-flex items-center gap-1 px-2 py-1 rounded bg-slate-800 hover:bg-slate-700 border border-slate-700 text-[11px] font-medium text-cyan-300 disabled:opacity-40"
            >
              <Plus className="w-3 h-3" />
              Add Set
            </button>
          </div>

          {setsGrouped.length === 0 ? (
            <div className="text-xs text-slate-500">No sets placed yet.</div>
          ) : (
            <div className="space-y-1.5">
              {setsGrouped.map(([setId, items]) => {
                const palette = setColor(setId);
                const allLocked = items.every((i) => i.locked);
                const complete = items.length === totalQtyPerSet;
                return (
                  <div
                    key={setId}
                    className="rounded-md bg-slate-900/80 border border-slate-800 p-2 space-y-1.5"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-1.5">
                        <span
                          className="w-2.5 h-2.5 rounded-full shrink-0"
                          style={{ backgroundColor: palette.stroke }}
                        />
                        <span className="text-xs font-semibold font-mono-num text-slate-200">
                          Set #{setId}
                        </span>
                        <span
                          className={`text-[10px] font-mono-num px-1.5 py-0.2 rounded ${
                            complete
                              ? "bg-emerald-500/15 text-emerald-300"
                              : "bg-amber-500/20 text-amber-300"
                          }`}
                        >
                          {items.length}/{totalQtyPerSet}
                        </span>
                      </div>
                      <div className="flex items-center gap-1">
                        <button
                          type="button"
                          disabled={isSolving}
                          onClick={() => onToggleLockSet(setId, !allLocked)}
                          className={`p-1 rounded hover:bg-slate-800 ${
                            allLocked ? "text-amber-300" : "text-slate-400"
                          }`}
                          title={allLocked ? "Unlock Set" : "Lock Entire Set"}
                        >
                          {allLocked ? (
                            <Lock className="w-3.5 h-3.5" />
                          ) : (
                            <Unlock className="w-3.5 h-3.5" />
                          )}
                        </button>
                        <button
                          type="button"
                          disabled={isSolving}
                          onClick={() => onDeleteSet(setId)}
                          className="p-1 rounded hover:bg-slate-800 text-slate-400 hover:text-rose-400"
                          title="Delete Set"
                        >
                          <Trash2 className="w-3.5 h-3.5" />
                        </button>
                      </div>
                    </div>

                    <div className="flex flex-wrap gap-1">
                      {items.map((item) => {
                        const isSel = item.instanceId === selectedInstanceId;
                        return (
                          <button
                            key={item.instanceId}
                            type="button"
                            onClick={() => onSelectInstance(item.instanceId)}
                            className={`px-1.5 py-0.5 rounded text-[10px] font-mono-num border transition flex items-center gap-1 ${
                              isSel
                                ? "bg-cyan-500/25 border-cyan-400 text-cyan-100"
                                : "bg-slate-950 border-slate-800 text-slate-300 hover:border-slate-600"
                            }`}
                          >
                            {item.locked && <Lock className="w-2.5 h-2.5 text-amber-300" />}
                            {item.piece_id}
                          </button>
                        );
                      })}
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Piece Catalog */}
        <div className="space-y-1.5">
          <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
            Pattern Catalog ({input.pieces.length} types · {totalQtyPerSet}/set)
          </h3>
          <div className="space-y-1">
            {input.pieces.map((p) => {
              const circle = isCirclePiece(p);
              const area = circle
                ? Math.PI * p.radius * p.radius
                : Math.abs(signedArea2D(p.vertices));
              return (
                <div
                  key={p.id}
                  className="flex items-center justify-between px-2 py-1.5 rounded bg-slate-900/60 border border-slate-800/80 text-[11px]"
                >
                  <div className="flex items-center gap-1.5 min-w-0">
                    {circle ? (
                      <Circle className="w-3 h-3 text-cyan-400 shrink-0" />
                    ) : (
                      <Pentagon className="w-3 h-3 text-emerald-400 shrink-0" />
                    )}
                    <span className="font-mono-num text-slate-200 truncate">{p.id}</span>
                  </div>
                  <div className="font-mono-num text-slate-400 shrink-0">
                    ×{p.quantity} · {Math.round(area).toLocaleString()} mm²
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </div>
    </aside>
  );
};
