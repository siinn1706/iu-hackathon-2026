import React, { useEffect, useMemo, useState } from "react";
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
import type { EditorPlacementState, InputSpec } from "../types/nesting";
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
}) => {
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

  const [cxInput, setCxInput] = useState("");
  const [cyInput, setCyInput] = useState("");
  const [degInput, setDegInput] = useState("");

  useEffect(() => {
    if (selectedState?.pose) {
      setCxInput(selectedState.pose.cx.toFixed(2));
      setCyInput(selectedState.pose.cy.toFixed(2));
      setDegInput(radToDeg(selectedState.pose.thetaRad).toFixed(2));
    } else {
      setCxInput("");
      setCyInput("");
      setDegInput("");
    }
  }, [selectedState?.instanceId, selectedState?.pose?.cx, selectedState?.pose?.cy, selectedState?.pose?.thetaRad]);

  const commitNumericInputs = () => {
    if (!selectedState || !selectedState.pose || selectedState.locked || isSolving) return;
    const cx = Number(cxInput);
    const cy = Number(cyInput);
    const deg = selectedIsCircle ? 0 : Number(degInput);
    if (!Number.isFinite(cx) || !Number.isFinite(cy) || !Number.isFinite(deg)) {
      setCxInput(selectedState.pose.cx.toFixed(2));
      setCyInput(selectedState.pose.cy.toFixed(2));
      setDegInput(radToDeg(selectedState.pose.thetaRad).toFixed(2));
      return;
    }
    const nextTheta = selectedIsCircle ? 0 : degToRad(deg);
    if (
      Math.abs(cx - selectedState.pose.cx) < 1e-6 &&
      Math.abs(cy - selectedState.pose.cy) < 1e-6 &&
      Math.abs(nextTheta - selectedState.pose.thetaRad) < 1e-6
    ) {
      return;
    }
    onCommitPoseEdit(selectedState.instanceId, { cx, cy, thetaRad: nextTheta });
  };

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
                <label className="space-y-0.5">
                  <span className="text-[10px] text-slate-400">Centroid X (mm)</span>
                  <input
                    type="number"
                    step="1"
                    value={cxInput}
                    disabled={selectedState.locked || isSolving}
                    onChange={(e) => setCxInput(e.target.value)}
                    onBlur={commitNumericInputs}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") commitNumericInputs();
                    }}
                    className="w-full bg-slate-900 border border-slate-700 rounded px-2 py-1 text-xs font-mono-num text-slate-100 disabled:opacity-50"
                  />
                </label>
                <label className="space-y-0.5">
                  <span className="text-[10px] text-slate-400">Centroid Y (mm)</span>
                  <input
                    type="number"
                    step="1"
                    value={cyInput}
                    disabled={selectedState.locked || isSolving}
                    onChange={(e) => setCyInput(e.target.value)}
                    onBlur={commitNumericInputs}
                    onKeyDown={(e) => {
                      if (e.key === "Enter") commitNumericInputs();
                    }}
                    className="w-full bg-slate-900 border border-slate-700 rounded px-2 py-1 text-xs font-mono-num text-slate-100 disabled:opacity-50"
                  />
                </label>
              </div>

              {!selectedIsCircle && (
                <div className="space-y-1.5">
                  <div className="flex items-end gap-2">
                    <label className="flex-1 space-y-0.5">
                      <span className="text-[10px] text-slate-400">Angle θ (0°..360° CCW)</span>
                      <input
                        type="number"
                        step="1"
                        value={degInput}
                        disabled={selectedState.locked || isSolving}
                        onChange={(e) => setDegInput(e.target.value)}
                        onBlur={commitNumericInputs}
                        onKeyDown={(e) => {
                          if (e.key === "Enter") commitNumericInputs();
                        }}
                        className="w-full bg-slate-900 border border-slate-700 rounded px-2 py-1 text-xs font-mono-num text-slate-100 disabled:opacity-50"
                      />
                    </label>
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
            Click a piece on the canvas to drag, rotate (CCW), lock (`L`), or edit coordinates.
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
