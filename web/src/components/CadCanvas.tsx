import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Maximize2, ZoomIn, ZoomOut } from "lucide-react";
import type {
  EditorPlacementState,
  InputSpec,
  OutputSpec,
  Point2D,
  RigidPose,
  ValidationReport,
  Violation,
} from "../types/nesting";
import { isCirclePlacement, isCirclePiece } from "../types/nesting";
import {
  computeFitViewport,
  mathToSvg,
  polygonToSvgPoints,
  svgToMath,
  zoomViewportAroundPoint,
  type ViewportState,
} from "../lib/coords";
import { normalizeAngleRad } from "../lib/rigid";

const SET_PALETTE = [
  { fill: "rgba(56, 189, 248, 0.28)", stroke: "#38bdf8" },
  { fill: "rgba(52, 211, 153, 0.28)", stroke: "#34d399" },
  { fill: "rgba(251, 191, 36, 0.28)", stroke: "#fbbf24" },
  { fill: "rgba(167, 139, 250, 0.28)", stroke: "#a78bfa" },
  { fill: "rgba(244, 114, 182, 0.28)", stroke: "#f472b6" },
  { fill: "rgba(96, 165, 250, 0.28)", stroke: "#60a5fa" },
  { fill: "rgba(163, 230, 53, 0.28)", stroke: "#a3e635" },
  { fill: "rgba(251, 146, 60, 0.28)", stroke: "#fb923c" },
];

export function setColor(setId: number) {
  return SET_PALETTE[(Math.max(setId, 1) - 1) % SET_PALETTE.length];
}

interface CadCanvasProps {
  input: InputSpec;
  states: EditorPlacementState[];
  output: OutputSpec;
  report: ValidationReport | null;
  selectedInstanceId: string | null;
  isSolving: boolean;
  focusPoint: Point2D | null;
  onFocusHandled?: () => void;
  onSelectInstance: (instanceId: string | null) => void;
  onBeginInteraction?: () => void;
  onPreviewPose: (instanceId: string, nextPose: RigidPose) => void;
  onCommitDragOrRotate: (instanceId: string, actionLabel: string, finalPose: RigidPose) => void;
}

type InteractionMode =
  | {
      kind: "pan";
      clientX: number;
      clientY: number;
      vbX: number;
      vbY: number;
    }
  | {
      kind: "drag";
      instanceId: string;
      startMath: Point2D;
      startPose: RigidPose;
      latestPose: RigidPose;
      moved: boolean;
    }
  | {
      kind: "rotate";
      instanceId: string;
      startMouseAngle: number;
      startPose: RigidPose;
      latestPose: RigidPose;
      moved: boolean;
    };

export const CadCanvas: React.FC<CadCanvasProps> = ({
  input,
  states,
  output,
  report,
  selectedInstanceId,
  isSolving,
  focusPoint,
  onFocusHandled,
  onSelectInstance,
  onBeginInteraction,
  onPreviewPose,
  onCommitDragOrRotate,
}) => {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const svgRef = useRef<SVGSVGElement | null>(null);
  const [viewport, setViewport] = useState<ViewportState>(() =>
    computeFitViewport(input.L, input.W, 960, 520)
  );
  const [cursorMode, setCursorMode] = useState<"default" | "pan" | "drag" | "rotate">("default");
  const interactionRef = useRef<InteractionMode | null>(null);
  const spaceDownRef = useRef(false);

  const pieceRadiusMap = useMemo(() => {
    const map = new Map<string, number>();
    for (const p of input.pieces) {
      if (isCirclePiece(p)) {
        map.set(p.id, p.radius);
      }
    }
    return map;
  }, [input.pieces]);

  const fitSheet = useCallback(() => {
    const rect = containerRef.current?.getBoundingClientRect();
    setViewport(
      computeFitViewport(input.L, input.W, rect?.width ?? 960, rect?.height ?? 520)
    );
  }, [input.L, input.W]);

  useEffect(() => {
    fitSheet();
  }, [fitSheet]);

  useEffect(() => {
    if (!focusPoint) return;
    const [sx, sy] = mathToSvg(focusPoint, input.W);
    const rect = containerRef.current?.getBoundingClientRect();
    const aspect = (rect?.width ?? 960) / Math.max(rect?.height ?? 520, 1);
    const spanH = Math.max(120, Math.min(input.W * 0.25, 320));
    const spanW = spanH * aspect;
    setViewport({
      vbX: sx - spanW * 0.5,
      vbY: sy - spanH * 0.5,
      vbW: spanW,
      vbH: spanH,
    });
    onFocusHandled?.();
  }, [focusPoint, input.W, onFocusHandled]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.code === "Space") spaceDownRef.current = true;
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space") spaceDownRef.current = false;
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
    };
  }, []);

  const clientToSvg = useCallback(
    (clientX: number, clientY: number): Point2D => {
      const svg = svgRef.current;
      if (svg) {
        const ctm = svg.getScreenCTM();
        if (ctm) {
          const pt = svg.createSVGPoint();
          pt.x = clientX;
          pt.y = clientY;
          const res = pt.matrixTransform(ctm.inverse());
          return [res.x, res.y];
        }
      }
      const rect = containerRef.current?.getBoundingClientRect();
      if (!rect || rect.width <= 0 || rect.height <= 0) return [0, 0];
      const rx = (clientX - rect.left) / rect.width;
      const ry = (clientY - rect.top) / rect.height;
      return [viewport.vbX + rx * viewport.vbW, viewport.vbY + ry * viewport.vbH];
    },
    [viewport]
  );

  const handleWheel = useCallback(
    (e: React.WheelEvent<SVGSVGElement>) => {
      e.preventDefault();
      const anchor = clientToSvg(e.clientX, e.clientY);
      const factor = e.deltaY > 0 ? 1.15 : 1 / 1.15;
      setViewport((vp) => zoomViewportAroundPoint(vp, anchor, factor, input.L, input.W));
    },
    [clientToSvg, input.L, input.W]
  );

  const handleBgPointerDown = useCallback(
    (e: React.PointerEvent<SVGSVGElement>) => {
      if (e.button === 1 || (e.button === 0 && spaceDownRef.current)) {
        e.currentTarget.setPointerCapture(e.pointerId);
        interactionRef.current = {
          kind: "pan",
          clientX: e.clientX,
          clientY: e.clientY,
          vbX: viewport.vbX,
          vbY: viewport.vbY,
        };
        setCursorMode("pan");
        return;
      }
      if (e.button === 0 && (e.target === svgRef.current || (e.target as Element).getAttribute("data-canvas-bg") === "1")) {
        onSelectInstance(null);
        e.currentTarget.setPointerCapture(e.pointerId);
        interactionRef.current = {
          kind: "pan",
          clientX: e.clientX,
          clientY: e.clientY,
          vbX: viewport.vbX,
          vbY: viewport.vbY,
        };
        setCursorMode("pan");
      }
    },
    [viewport, onSelectInstance]
  );

  const handlePiecePointerDown = useCallback(
    (e: React.PointerEvent, state: EditorPlacementState) => {
      if (e.button !== 0 || spaceDownRef.current) return;
      e.stopPropagation();
      onSelectInstance(state.instanceId);
      if (isSolving || state.locked || !state.pose) return;

      svgRef.current?.setPointerCapture(e.pointerId);
      onBeginInteraction?.();
      const svgPt = clientToSvg(e.clientX, e.clientY);
      const startMath = svgToMath(svgPt, input.W);
      interactionRef.current = {
        kind: "drag",
        instanceId: state.instanceId,
        startMath,
        startPose: { ...state.pose },
        latestPose: { ...state.pose },
        moved: false,
      };
      setCursorMode("drag");
    },
    [clientToSvg, input.W, isSolving, onBeginInteraction, onSelectInstance]
  );

  const handleRotateHandlePointerDown = useCallback(
    (e: React.PointerEvent, state: EditorPlacementState) => {
      if (e.button !== 0 || isSolving || state.locked || !state.pose) return;
      e.stopPropagation();
      svgRef.current?.setPointerCapture(e.pointerId);
      onBeginInteraction?.();
      const svgPt = clientToSvg(e.clientX, e.clientY);
      const mathPt = svgToMath(svgPt, input.W);
      const startMouseAngle = Math.atan2(
        mathPt[1] - state.pose.cy,
        mathPt[0] - state.pose.cx
      );
      interactionRef.current = {
        kind: "rotate",
        instanceId: state.instanceId,
        startMouseAngle,
        startPose: { ...state.pose },
        latestPose: { ...state.pose },
        moved: false,
      };
      setCursorMode("rotate");
    },
    [clientToSvg, input.W, isSolving, onBeginInteraction]
  );

  const handlePointerMove = useCallback(
    (e: React.PointerEvent<SVGSVGElement>) => {
      const mode = interactionRef.current;
      if (!mode) return;

      if (mode.kind === "pan") {
        const rect = containerRef.current?.getBoundingClientRect();
        if (!rect || rect.width <= 0 || rect.height <= 0) return;
        const dxSvg = ((e.clientX - mode.clientX) / rect.width) * viewport.vbW;
        const dySvg = ((e.clientY - mode.clientY) / rect.height) * viewport.vbH;
        setViewport((vp) => ({
          ...vp,
          vbX: mode.vbX - dxSvg,
          vbY: mode.vbY - dySvg,
        }));
        return;
      }

      if (mode.kind === "drag") {
        const svgPt = clientToSvg(e.clientX, e.clientY);
        const curMath = svgToMath(svgPt, input.W);
        const dx = curMath[0] - mode.startMath[0];
        const dy = curMath[1] - mode.startMath[1];
        if (Math.hypot(dx, dy) > 0.05) mode.moved = true;
        const nextPose: RigidPose = {
          cx: mode.startPose.cx + dx,
          cy: mode.startPose.cy + dy,
          thetaRad: mode.startPose.thetaRad,
        };
        mode.latestPose = nextPose;
        onPreviewPose(mode.instanceId, nextPose);
        return;
      }

      if (mode.kind === "rotate") {
        const svgPt = clientToSvg(e.clientX, e.clientY);
        const curMath = svgToMath(svgPt, input.W);
        const curMouseAngle = Math.atan2(
          curMath[1] - mode.startPose.cy,
          curMath[0] - mode.startPose.cx
        );
        let nextTheta = normalizeAngleRad(
          mode.startPose.thetaRad + (curMouseAngle - mode.startMouseAngle)
        );
        if (e.shiftKey) {
          const step = Math.PI / 12; // 15-degree snap
          nextTheta = normalizeAngleRad(Math.round(nextTheta / step) * step);
        }
        mode.moved = true;
        const nextPose: RigidPose = {
          cx: mode.startPose.cx,
          cy: mode.startPose.cy,
          thetaRad: nextTheta,
        };
        mode.latestPose = nextPose;
        onPreviewPose(mode.instanceId, nextPose);
      }
    },
    [clientToSvg, input.W, onPreviewPose, viewport.vbH, viewport.vbW]
  );

  const handlePointerUp = useCallback(() => {
    const mode = interactionRef.current;
    interactionRef.current = null;
    setCursorMode("default");
    if (!mode || mode.kind === "pan") return;
    if (mode.moved) {
      onCommitDragOrRotate(
        mode.instanceId,
        mode.kind === "drag" ? "Manual Drag" : "Manual Rotation",
        mode.latestPose
      );
    }
  }, [onCommitDragOrRotate]);

  const selectedState = useMemo(
    () => states.find((s) => s.instanceId === selectedInstanceId) ?? null,
    [states, selectedInstanceId]
  );
  const selectedSetId = selectedState?.set_id ?? null;

  const violatingIndices = useMemo(() => {
    const map = new Map<number, Violation["kind"]>();
    if (!report) return map;
    for (const v of report.violations) {
      if (v.placement_index_a !== null) map.set(v.placement_index_a, v.kind);
      if (v.placement_index_b !== null) map.set(v.placement_index_b, v.kind);
    }
    return map;
  }, [report]);

  const gridStep = useMemo(() => {
    const target = viewport.vbW / 12;
    const steps = [10, 25, 50, 100, 250, 500, 1000, 2500];
    return steps.find((s) => s >= target) ?? 2500;
  }, [viewport.vbW]);

  const strokeUnit = Math.max(viewport.vbW / 900, 0.5);

  const xTicks = useMemo(() => {
    const list: number[] = [];
    for (let x = 0; x <= input.L; x += gridStep) list.push(x);
    if (list[list.length - 1] !== input.L) list.push(input.L);
    return list;
  }, [input.L, gridStep]);

  const yTicks = useMemo(() => {
    const list: number[] = [];
    for (let y = 0; y <= input.W; y += gridStep) list.push(y);
    if (list[list.length - 1] !== input.W) list.push(input.W);
    return list;
  }, [input.W, gridStep]);

  // Rotation handle position for selected unlocked polygon
  const rotationHandle = useMemo(() => {
    if (!selectedState || selectedState.locked || !selectedState.pose || isSolving) return null;
    if (pieceRadiusMap.has(selectedState.piece_id)) return null;
    const { cx, cy, thetaRad } = selectedState.pose;
    const armLen = Math.max(45, strokeUnit * 42);
    const tipMath: Point2D = [
      cx + Math.cos(thetaRad) * armLen,
      cy + Math.sin(thetaRad) * armLen,
    ];
    return {
      centerSvg: mathToSvg([cx, cy], input.W),
      tipSvg: mathToSvg(tipMath, input.W),
      state: selectedState,
    };
  }, [selectedState, isSolving, pieceRadiusMap, strokeUnit, input.W]);

  return (
    <div
      ref={containerRef}
      className="relative flex-1 h-full bg-slate-950 overflow-hidden select-none"
    >
      {/* Floating Zoom Controls */}
      <div className="absolute top-3 right-3 z-10 flex items-center gap-1.5 bg-slate-900/90 border border-slate-700/80 rounded-lg px-2 py-1.5 backdrop-blur-sm">
        <button
          type="button"
          onClick={() =>
            setViewport((vp) =>
              zoomViewportAroundPoint(
                vp,
                [vp.vbX + vp.vbW * 0.5, vp.vbY + vp.vbH * 0.5],
                1 / 1.25,
                input.L,
                input.W
              )
            )
          }
          className="p-1.5 rounded hover:bg-slate-800 text-slate-300 hover:text-white"
          title="Zoom In"
        >
          <ZoomIn className="w-4 h-4" />
        </button>
        <button
          type="button"
          onClick={() =>
            setViewport((vp) =>
              zoomViewportAroundPoint(
                vp,
                [vp.vbX + vp.vbW * 0.5, vp.vbY + vp.vbH * 0.5],
                1.25,
                input.L,
                input.W
              )
            )
          }
          className="p-1.5 rounded hover:bg-slate-800 text-slate-300 hover:text-white"
          title="Zoom Out"
        >
          <ZoomOut className="w-4 h-4" />
        </button>
        <button
          type="button"
          onClick={fitSheet}
          className="flex items-center gap-1 px-2 py-1 rounded hover:bg-slate-800 text-xs font-medium text-slate-300 hover:text-white"
          title="Fit Sheet"
        >
          <Maximize2 className="w-3.5 h-3.5" />
          Fit
        </button>
      </div>

      {/* Coordinate & Shortcut Legend */}
      <div className="absolute bottom-3 left-3 z-10 text-[11px] font-mono-num text-slate-400 bg-slate-900/85 border border-slate-800 rounded px-2.5 py-1">
        Sheet: {input.L} × {input.W} mm · +Y Up · Drag piece to move · Handle + Shift (15°) to rotate · L lock · R +90°
      </div>

      <svg
        ref={svgRef}
        className={`w-full h-full ${
          cursorMode === "pan"
            ? "cursor-grabbing"
            : cursorMode === "drag"
              ? "cursor-move"
              : cursorMode === "rotate"
                ? "cursor-crosshair"
                : "cursor-default"
        }`}
        viewBox={`${viewport.vbX} ${viewport.vbY} ${viewport.vbW} ${viewport.vbH}`}
        preserveAspectRatio="xMidYMid meet"
        onWheel={handleWheel}
        onPointerDown={handleBgPointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={handlePointerUp}
      >
        {/* Sheet background */}
        <rect
          data-canvas-bg="1"
          x={0}
          y={0}
          width={input.L}
          height={input.W}
          fill="#0f172a"
          stroke="#475569"
          strokeWidth={strokeUnit * 1.8}
        />

        {/* Grid & rulers */}
        {xTicks.map((x) => (
          <g key={`gx-${x}`} className="pointer-events-none">
            <line
              x1={x}
              y1={0}
              x2={x}
              y2={input.W}
              stroke="#1e293b"
              strokeWidth={strokeUnit * 0.7}
            />
            <text
              x={x}
              y={input.W + strokeUnit * 14}
              fill="#64748b"
              fontSize={strokeUnit * 11}
              textAnchor="middle"
              className="font-mono-num"
            >
              {x}
            </text>
          </g>
        ))}

        {yTicks.map((y) => {
          const [, sy] = mathToSvg([0, y], input.W);
          return (
            <g key={`gy-${y}`} className="pointer-events-none">
              <line
                x1={0}
                y1={sy}
                x2={input.L}
                y2={sy}
                stroke="#1e293b"
                strokeWidth={strokeUnit * 0.7}
              />
              <text
                x={-strokeUnit * 8}
                y={sy + strokeUnit * 4}
                fill="#64748b"
                fontSize={strokeUnit * 11}
                textAnchor="end"
                className="font-mono-num"
              >
                {y}
              </text>
            </g>
          );
        })}

        {/* Placed pieces */}
        {output.placements.map((pl, idx) => {
          const st = states[idx];
          if (!st) return null;
          const palette = setColor(pl.set_id);
          const vKind = violatingIndices.get(idx);
          const isSelected = st.instanceId === selectedInstanceId;
          const isSibling = !isSelected && selectedSetId !== null && st.set_id === selectedSetId;

          const strokeColor =
            vKind === "RigidFitError"
              ? "#e879f9"
              : vKind === "OutOfBounds" || vKind === "ClearanceViolation"
                ? "#ef4444"
                : isSelected
                  ? "#ffffff"
                  : st.locked
                    ? "#fbbf24"
                    : palette.stroke;
          const strokeWidth = isSelected
            ? strokeUnit * 2.8
            : vKind
              ? strokeUnit * 2.4
              : isSibling
                ? strokeUnit * 2.0
                : strokeUnit * 1.3;
          const cls = vKind ? "violation-pulse" : undefined;

          if (isCirclePlacement(pl)) {
            const radius = pieceRadiusMap.get(pl.piece_id) ?? 10;
            const [cx, cy] = mathToSvg(pl.center, input.W);
            return (
              <g
                key={st.instanceId}
                onPointerDown={(e) => handlePiecePointerDown(e, st)}
                className={st.locked || isSolving ? "cursor-pointer" : "cursor-move"}
              >
                <circle
                  cx={cx}
                  cy={cy}
                  r={radius}
                  fill={palette.fill}
                  stroke={strokeColor}
                  strokeWidth={strokeWidth}
                  strokeDasharray={st.locked ? `${strokeUnit * 4} ${strokeUnit * 2}` : undefined}
                  className={cls}
                />
                {radius > strokeUnit * 12 && (
                  <text
                    x={cx}
                    y={cy + strokeUnit * 3.5}
                    fill="#e2e8f0"
                    fontSize={Math.min(radius * 0.42, strokeUnit * 10.5)}
                    textAnchor="middle"
                    className="pointer-events-none font-mono-num"
                  >
                    {st.locked ? "🔒 " : ""}S{pl.set_id}:{pl.piece_id}
                  </text>
                )}
              </g>
            );
          }

          if (!Array.isArray(pl.vertices)) return null;
          const ptsStr = polygonToSvgPoints(pl.vertices, input.W);
          let sumX = 0;
          let sumY = 0;
          for (const v of pl.vertices) {
            sumX += v[0];
            sumY += v[1];
          }
          const cMath: Point2D =
            pl.vertices.length > 0
              ? [sumX / pl.vertices.length, sumY / pl.vertices.length]
              : [0, 0];
          const [cx, cy] = mathToSvg(cMath, input.W);

          return (
            <g
              key={st.instanceId}
              onPointerDown={(e) => handlePiecePointerDown(e, st)}
              className={st.locked || isSolving ? "cursor-pointer" : "cursor-move"}
            >
              <polygon
                points={ptsStr}
                fill={palette.fill}
                stroke={strokeColor}
                strokeWidth={strokeWidth}
                strokeLinejoin="round"
                strokeDasharray={st.locked ? `${strokeUnit * 4} ${strokeUnit * 2}` : undefined}
                className={cls}
              />
              <text
                x={cx}
                y={cy + strokeUnit * 3.5}
                fill="#f8fafc"
                fontSize={strokeUnit * 9.5}
                textAnchor="middle"
                className="pointer-events-none font-mono-num"
              >
                {st.locked ? "🔒 " : ""}S{pl.set_id}:{pl.piece_id}
              </text>
            </g>
          );
        })}

        {/* Centroid Delta-Rotation Handle (Polygons only, unlocked, not solving) */}
        {rotationHandle && (
          <g>
            <line
              x1={rotationHandle.centerSvg[0]}
              y1={rotationHandle.centerSvg[1]}
              x2={rotationHandle.tipSvg[0]}
              y2={rotationHandle.tipSvg[1]}
              stroke="#22d3ee"
              strokeWidth={strokeUnit * 2}
              strokeDasharray={`${strokeUnit * 3} ${strokeUnit * 2}`}
              className="pointer-events-none"
            />
            <circle
              cx={rotationHandle.centerSvg[0]}
              cy={rotationHandle.centerSvg[1]}
              r={strokeUnit * 3.2}
              fill="#22d3ee"
              className="pointer-events-none"
            />
            <circle
              cx={rotationHandle.tipSvg[0]}
              cy={rotationHandle.tipSvg[1]}
              r={strokeUnit * 7}
              fill="#0891b2"
              stroke="#ecfeff"
              strokeWidth={strokeUnit * 2}
              className="cursor-grab"
              onPointerDown={(e) => handleRotateHandlePointerDown(e, rotationHandle.state)}
            />
          </g>
        )}

        {/* IEEE-754 Violation Witness Overlays */}
        {report?.violations.map((v, idx) => {
          if (!v.witness_a) return null;
          const [ax, ay] = mathToSvg(v.witness_a, input.W);
          const wb = v.witness_b ? mathToSvg(v.witness_b, input.W) : null;
          return (
            <g key={`viol-${idx}`} className="pointer-events-none">
              {wb && (
                <line
                  x1={ax}
                  y1={ay}
                  x2={wb[0]}
                  y2={wb[1]}
                  stroke="#f43f5e"
                  strokeWidth={strokeUnit * 2.6}
                  strokeDasharray={`${strokeUnit * 4} ${strokeUnit * 2}`}
                />
              )}
              <circle
                cx={ax}
                cy={ay}
                r={strokeUnit * 4.2}
                fill="#f43f5e"
                stroke="#fff"
                strokeWidth={strokeUnit}
              />
              {wb && (
                <circle
                  cx={wb[0]}
                  cy={wb[1]}
                  r={strokeUnit * 4.2}
                  fill="#f43f5e"
                  stroke="#fff"
                  strokeWidth={strokeUnit}
                />
              )}
              {v.distance_mm !== null && (
                <g
                  transform={`translate(${wb ? (ax + wb[0]) * 0.5 : ax}, ${(wb ? (ay + wb[1]) * 0.5 : ay) - strokeUnit * 10})`}
                >
                  <rect
                    x={-strokeUnit * 36}
                    y={-strokeUnit * 11}
                    width={strokeUnit * 72}
                    height={strokeUnit * 16}
                    rx={strokeUnit * 4}
                    fill="#9f1239"
                    stroke="#fda4af"
                    strokeWidth={strokeUnit * 0.9}
                  />
                  <text
                    x={0}
                    y={strokeUnit * 0.5}
                    fill="#fff"
                    fontSize={strokeUnit * 9.5}
                    textAnchor="middle"
                    className="font-mono-num"
                  >
                    {v.distance_mm.toFixed(3)} mm
                  </text>
                </g>
              )}
            </g>
          );
        })}
      </svg>
    </div>
  );
};
