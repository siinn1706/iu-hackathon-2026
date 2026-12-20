import React, { useCallback, useEffect, useId, useMemo, useRef, useState } from "react";
import { Maximize2, ZoomIn, ZoomOut } from "lucide-react";
import type {
  EditorPlacementState,
  InputSpec,
  OutputSpec,
  Placement,
  Point2D,
  RigidPose,
  ValidationReport,
  Violation,
} from "../types/nesting";
import { isCirclePlacement, isCirclePiece, isCircleZone } from "../types/nesting";
import {
  computeFitViewport,
  mathToSvg,
  polygonLabelPoint,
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

/** Stroke colour per violation kind; Điều 9 constraint violations get distinct red / magenta. */
const VIOLATION_STROKE: Record<Violation["kind"], string> = {
  SchemaError: "#ef4444",
  IncompleteSet: "#ef4444",
  RigidFitError: "#e879f9",
  OutOfBounds: "#ef4444",
  ClearanceViolation: "#ef4444",
  ForbiddenZoneViolation: "#dc2626",
  AngleConstraintViolation: "#d946ef",
};

/** Higher wins when several violations reference the same placement. */
const VIOLATION_PRIORITY: Record<Violation["kind"], number> = {
  SchemaError: 0,
  IncompleteSet: 1,
  ClearanceViolation: 2,
  OutOfBounds: 3,
  AngleConstraintViolation: 4,
  ForbiddenZoneViolation: 5,
  RigidFitError: 6,
};

/** Above this many placements, piece labels are not drawn at all (dense-sheet culling). */
const MAX_LABELLED_PLACEMENTS = 600;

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
  /**
   * Called when a drag/rotate gesture starts on `instanceId`. Returns the piece's current
   * authoritative pose when it may be moved, or `null` to cancel the gesture.
   */
  onBeginInteraction: (instanceId: string) => RigidPose | null;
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
      /** Linear part of the inverse screen CTM captured at gesture start (client px -> SVG units). */
      inv: { a: number; b: number; c: number; d: number };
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

function isKeyboardInteractiveTarget(el: EventTarget | Element | null): boolean {
  if (!(el instanceof HTMLElement)) return false;
  const tag = el.tagName;
  return (
    tag === "INPUT" ||
    tag === "TEXTAREA" ||
    tag === "SELECT" ||
    tag === "BUTTON" ||
    tag === "A" ||
    tag === "SUMMARY" ||
    el.isContentEditable ||
    el.getAttribute("role") === "button" ||
    el.getAttribute("role") === "tab"
  );
}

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
  const hatchId = `forbidden-hatch-${useId().replace(/:/g, "")}`;
  const [viewport, setViewport] = useState<ViewportState>(() =>
    computeFitViewport(input.L, input.W, 960, 520)
  );
  const [cursorMode, setCursorMode] = useState<"default" | "pan" | "drag" | "rotate">("default");
  const interactionRef = useRef<InteractionMode | null>(null);
  const spaceDownRef = useRef(false);

  const viewportRef = useRef(viewport);
  viewportRef.current = viewport;
  const sheetRef = useRef({ L: input.L, W: input.W });
  sheetRef.current = { L: input.L, W: input.W };
  const isSolvingRef = useRef(isSolving);
  isSolvingRef.current = isSolving;

  const pieceDefMap = useMemo(() => new Map(input.pieces.map((p) => [p.id, p])), [input.pieces]);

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

  /** Maps client pixels to SVG user units using the live screen CTM (read at event time). */
  const clientToSvg = useCallback((clientX: number, clientY: number): Point2D => {
    const svg = svgRef.current;
    const ctm = svg?.getScreenCTM();
    if (svg && ctm) {
      const pt = svg.createSVGPoint();
      pt.x = clientX;
      pt.y = clientY;
      const res = pt.matrixTransform(ctm.inverse());
      return [res.x, res.y];
    }
    const vp = viewportRef.current;
    const rect = containerRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || rect.height <= 0) return [vp.vbX, vp.vbY];
    const rx = (clientX - rect.left) / rect.width;
    const ry = (clientY - rect.top) / rect.height;
    return [vp.vbX + rx * vp.vbW, vp.vbY + ry * vp.vbH];
  }, []);

  /** Ends the active gesture (pointer up/cancel/capture loss); moved previews are always committed. */
  const finishInteraction = useCallback(() => {
    const mode = interactionRef.current;
    interactionRef.current = null;
    setCursorMode("default");
    if (!mode || mode.kind === "pan") return;
    // Previews are only emitted after movement starts, so an unmoved click needs no commit.
    if (mode.moved) {
      onCommitDragOrRotate(
        mode.instanceId,
        mode.kind === "drag" ? "Manual Drag" : "Manual Rotation",
        mode.latestPose
      );
    }
  }, [onCommitDragOrRotate]);

  const finishInteractionRef = useRef(finishInteraction);
  finishInteractionRef.current = finishInteraction;

  // Space-to-pan: ignored while focus is on a text field or a control Space would activate.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.code !== "Space") return;
      if (isKeyboardInteractiveTarget(e.target) || isKeyboardInteractiveTarget(document.activeElement)) {
        return;
      }
      spaceDownRef.current = true;
      if (containerRef.current?.offsetParent !== null) e.preventDefault();
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space") spaceDownRef.current = false;
    };
    const onWindowBlur = () => {
      spaceDownRef.current = false;
      if (interactionRef.current?.kind === "pan") finishInteractionRef.current();
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onWindowBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", onWindowBlur);
    };
  }, []);

  // Native non-passive wheel listener: React's synthetic onWheel is passive, so its
  // preventDefault() cannot stop the page from scrolling while zooming.
  useEffect(() => {
    const svg = svgRef.current;
    if (!svg) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const anchor = clientToSvg(e.clientX, e.clientY);
      const factor = e.deltaY > 0 ? 1.15 : 1 / 1.15;
      const { L, W } = sheetRef.current;
      setViewport((vp) => zoomViewportAroundPoint(vp, anchor, factor, L, W));
    };
    svg.addEventListener("wheel", onWheel, { passive: false });
    return () => svg.removeEventListener("wheel", onWheel);
  }, [clientToSvg]);

  const startPan = useCallback((e: React.PointerEvent<SVGSVGElement>) => {
    const ctm = svgRef.current?.getScreenCTM();
    if (!ctm) return;
    const inv = ctm.inverse();
    e.currentTarget.setPointerCapture(e.pointerId);
    interactionRef.current = {
      kind: "pan",
      clientX: e.clientX,
      clientY: e.clientY,
      vbX: viewportRef.current.vbX,
      vbY: viewportRef.current.vbY,
      inv: { a: inv.a, b: inv.b, c: inv.c, d: inv.d },
    };
    setCursorMode("pan");
  }, []);

  const handleBgPointerDown = useCallback(
    (e: React.PointerEvent<SVGSVGElement>) => {
      if (interactionRef.current) return;
      if (e.button === 1 || (e.button === 0 && spaceDownRef.current)) {
        e.preventDefault();
        startPan(e);
        return;
      }
      if (
        e.button === 0 &&
        (e.target === svgRef.current || (e.target as Element).getAttribute("data-canvas-bg") === "1")
      ) {
        onSelectInstance(null);
        startPan(e);
      }
    },
    [onSelectInstance, startPan]
  );

  const beginPieceGesture = useCallback(
    (e: React.PointerEvent, instanceId: string, kind: "drag" | "rotate") => {
      if (isSolvingRef.current) return;
      const pose = onBeginInteraction(instanceId);
      if (!pose) return;
      svgRef.current?.setPointerCapture(e.pointerId);
      const mathPt = svgToMath(clientToSvg(e.clientX, e.clientY), sheetRef.current.W);
      if (kind === "drag") {
        interactionRef.current = {
          kind: "drag",
          instanceId,
          startMath: mathPt,
          startPose: { ...pose },
          latestPose: { ...pose },
          moved: false,
        };
      } else {
        interactionRef.current = {
          kind: "rotate",
          instanceId,
          startMouseAngle: Math.atan2(mathPt[1] - pose.cy, mathPt[0] - pose.cx),
          startPose: { ...pose },
          latestPose: { ...pose },
          moved: false,
        };
      }
      setCursorMode(kind);
    },
    [clientToSvg, onBeginInteraction]
  );

  const handlePiecePointerDown = useCallback(
    (e: React.PointerEvent, instanceId: string) => {
      // Middle button and Space+drag bubble to the SVG background handler to pan.
      if (e.button !== 0 || spaceDownRef.current || interactionRef.current) return;
      e.stopPropagation();
      onSelectInstance(instanceId);
      beginPieceGesture(e, instanceId, "drag");
    },
    [beginPieceGesture, onSelectInstance]
  );

  const handleRotateHandlePointerDown = useCallback(
    (e: React.PointerEvent, instanceId: string) => {
      if (e.button !== 0 || spaceDownRef.current || interactionRef.current) return;
      e.stopPropagation();
      beginPieceGesture(e, instanceId, "rotate");
    },
    [beginPieceGesture]
  );

  const handlePointerMove = useCallback(
    (e: React.PointerEvent<SVGSVGElement>) => {
      const mode = interactionRef.current;
      if (!mode) return;

      if (mode.kind === "pan") {
        const dx = e.clientX - mode.clientX;
        const dy = e.clientY - mode.clientY;
        const dsx = mode.inv.a * dx + mode.inv.c * dy;
        const dsy = mode.inv.b * dx + mode.inv.d * dy;
        setViewport((vp) => ({ ...vp, vbX: mode.vbX - dsx, vbY: mode.vbY - dsy }));
        return;
      }

      const curMath = svgToMath(clientToSvg(e.clientX, e.clientY), input.W);

      if (mode.kind === "drag") {
        const dx = curMath[0] - mode.startMath[0];
        const dy = curMath[1] - mode.startMath[1];
        if (Math.hypot(dx, dy) > 0.05) mode.moved = true;
        if (!mode.moved) return;
        const nextPose: RigidPose = {
          cx: mode.startPose.cx + dx,
          cy: mode.startPose.cy + dy,
          thetaRad: mode.startPose.thetaRad,
        };
        mode.latestPose = nextPose;
        onPreviewPose(mode.instanceId, nextPose);
        return;
      }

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
    },
    [clientToSvg, input.W, onPreviewPose]
  );

  const selectedState = useMemo(
    () => states.find((s) => s.instanceId === selectedInstanceId) ?? null,
    [states, selectedInstanceId]
  );
  const selectedSetId = selectedState?.set_id ?? null;

  const violatingIndices = useMemo(() => {
    const map = new Map<number, Violation["kind"]>();
    if (!report) return map;
    const mark = (idx: number | null, kind: Violation["kind"]) => {
      if (idx === null) return;
      const prev = map.get(idx);
      if (prev === undefined || VIOLATION_PRIORITY[kind] > VIOLATION_PRIORITY[prev]) {
        map.set(idx, kind);
      }
    };
    for (const v of report.violations) {
      mark(v.placement_index_a, v.kind);
      mark(v.placement_index_b, v.kind);
    }
    return map;
  }, [report]);

  const gridStep = useMemo(() => {
    const target = viewport.vbW / 12;
    const steps = [10, 25, 50, 100, 250, 500, 1000, 2500, 5000, 10000, 25000, 50000, 100000];
    return steps.find((s) => s >= target) ?? 100000;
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
    const def = pieceDefMap.get(selectedState.piece_id);
    if (!def || isCirclePiece(def)) return null;
    const { cx, cy, thetaRad } = selectedState.pose;
    const armLen = Math.max(45, strokeUnit * 42);
    const tipMath: Point2D = [
      cx + Math.cos(thetaRad) * armLen,
      cy + Math.sin(thetaRad) * armLen,
    ];
    return {
      centerSvg: mathToSvg([cx, cy], input.W),
      tipSvg: mathToSvg(tipMath, input.W),
      instanceId: selectedState.instanceId,
    };
  }, [selectedState, isSolving, pieceDefMap, strokeUnit, input.W]);

  const forbiddenZones = input.forbidden_zones ?? [];
  const showLabels = output.placements.length <= MAX_LABELLED_PLACEMENTS;
  const labelFontSize = strokeUnit * 9.5;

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
          aria-label="Zoom in"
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
          aria-label="Zoom out"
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
        Sheet: {input.L} × {input.W} mm · +Y Up · Drag to move · Handle + Shift (15°) to rotate ·
        Arrows nudge (Shift 10, Alt 0.1 mm) · [ ] turn 1° · L lock · R +90° · Space/middle-drag pan
        {forbiddenZones.length > 0 ? ` · ${forbiddenZones.length} forbidden zone(s)` : ""}
      </div>

      <svg
        ref={svgRef}
        role="application"
        aria-label={`Nesting sheet ${input.L} by ${input.W} millimetres with ${output.placements.length} placed pieces`}
        className={`w-full h-full touch-none ${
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
        onPointerDown={handleBgPointerDown}
        onPointerMove={handlePointerMove}
        onPointerUp={finishInteraction}
        onPointerCancel={finishInteraction}
        onLostPointerCapture={finishInteraction}
      >
        <defs>
          <pattern
            id={hatchId}
            patternUnits="userSpaceOnUse"
            width={strokeUnit * 8}
            height={strokeUnit * 8}
            patternTransform="rotate(45)"
          >
            <line
              x1={0}
              y1={0}
              x2={0}
              y2={strokeUnit * 8}
              stroke="#f87171"
              strokeWidth={strokeUnit * 1.4}
              strokeOpacity={0.75}
            />
          </pattern>
        </defs>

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

        {/* Read-only forbidden zones (fabric defects) */}
        {forbiddenZones.length > 0 && (
          <g className="pointer-events-none" aria-hidden="true">
            {forbiddenZones.map((z, idx) => {
              if (isCircleZone(z)) {
                const [zx, zy] = mathToSvg(z.center, input.W);
                return (
                  <circle
                    key={`fz-${idx}`}
                    cx={zx}
                    cy={zy}
                    r={z.radius}
                    fill={`url(#${hatchId})`}
                    stroke="#ef4444"
                    strokeWidth={strokeUnit * 1.4}
                    strokeDasharray={`${strokeUnit * 5} ${strokeUnit * 3}`}
                  />
                );
              }
              return (
                <polygon
                  key={`fz-${idx}`}
                  points={polygonToSvgPoints(z.vertices, input.W)}
                  fill={`url(#${hatchId})`}
                  stroke="#ef4444"
                  strokeWidth={strokeUnit * 1.4}
                  strokeDasharray={`${strokeUnit * 5} ${strokeUnit * 3}`}
                  strokeLinejoin="round"
                />
              );
            })}
          </g>
        )}

        {/* Placed pieces */}
        {output.placements.map((pl, idx) => {
          const st = states[idx];
          if (!st) return null;
          const palette = setColor(pl.set_id);
          const vKind = violatingIndices.get(idx);
          const isSelected = st.instanceId === selectedInstanceId;
          const isSibling = !isSelected && selectedSetId !== null && st.set_id === selectedSetId;
          const def = pieceDefMap.get(pl.piece_id);

          const strokeColor = vKind
            ? VIOLATION_STROKE[vKind]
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

          return (
            <PlacedPieceGlyph
              key={st.instanceId}
              state={st}
              placement={pl}
              radius={def && isCirclePiece(def) ? def.radius : 10}
              sheetW={input.W}
              fill={palette.fill}
              strokeColor={strokeColor}
              strokeWidth={strokeWidth}
              dashArray={st.locked ? `${strokeUnit * 4} ${strokeUnit * 2}` : undefined}
              pulse={vKind !== undefined}
              interactive={!st.locked && !isSolving}
              showLabel={showLabels}
              labelFontSize={labelFontSize}
              onPiecePointerDown={handlePiecePointerDown}
            />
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
              onPointerDown={(e) => handleRotateHandlePointerDown(e, rotationHandle.instanceId)}
            />
          </g>
        )}

        {/* IEEE-754 Violation Witness Overlays */}
        {report?.violations.map((v, idx) => {
          if (!v.witness_a) return null;
          const [ax, ay] = mathToSvg(v.witness_a, input.W);
          const wb = v.witness_b ? mathToSvg(v.witness_b, input.W) : null;
          const color =
            v.kind === "AngleConstraintViolation" ? VIOLATION_STROKE.AngleConstraintViolation : "#f43f5e";
          return (
            <g key={`viol-${idx}`} className="pointer-events-none">
              {wb && (
                <line
                  x1={ax}
                  y1={ay}
                  x2={wb[0]}
                  y2={wb[1]}
                  stroke={color}
                  strokeWidth={strokeUnit * 2.6}
                  strokeDasharray={`${strokeUnit * 4} ${strokeUnit * 2}`}
                />
              )}
              <circle
                cx={ax}
                cy={ay}
                r={strokeUnit * 4.2}
                fill={color}
                stroke="#fff"
                strokeWidth={strokeUnit}
              />
              {wb && (
                <circle
                  cx={wb[0]}
                  cy={wb[1]}
                  r={strokeUnit * 4.2}
                  fill={color}
                  stroke="#fff"
                  strokeWidth={strokeUnit}
                />
              )}
              {v.distance_mm !== null && Number.isFinite(v.distance_mm) && (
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

interface PlacedPieceGlyphProps {
  /** Identity-stable editor state; drives memoization (the placement is derived from it). */
  state: EditorPlacementState;
  placement: Placement;
  radius: number;
  sheetW: number;
  fill: string;
  strokeColor: string;
  strokeWidth: number;
  dashArray: string | undefined;
  pulse: boolean;
  interactive: boolean;
  showLabel: boolean;
  labelFontSize: number;
  onPiecePointerDown: (e: React.PointerEvent, instanceId: string) => void;
}

function glyphPropsEqual(prev: PlacedPieceGlyphProps, next: PlacedPieceGlyphProps): boolean {
  // `placement` is a pure function of (piece definition, state) that the parent recomputes every
  // render; comparing the identity-stable state instead lets unchanged pieces skip re-rendering.
  return (
    prev.state === next.state &&
    prev.radius === next.radius &&
    prev.sheetW === next.sheetW &&
    prev.fill === next.fill &&
    prev.strokeColor === next.strokeColor &&
    prev.strokeWidth === next.strokeWidth &&
    prev.dashArray === next.dashArray &&
    prev.pulse === next.pulse &&
    prev.interactive === next.interactive &&
    prev.showLabel === next.showLabel &&
    prev.labelFontSize === next.labelFontSize &&
    prev.onPiecePointerDown === next.onPiecePointerDown
  );
}

const PlacedPieceGlyph = React.memo(function PlacedPieceGlyph({
  state,
  placement,
  radius,
  sheetW,
  fill,
  strokeColor,
  strokeWidth,
  dashArray,
  pulse,
  interactive,
  showLabel,
  labelFontSize,
  onPiecePointerDown,
}: PlacedPieceGlyphProps) {
  const label = `${state.locked ? "🔒 " : ""}S${placement.set_id}:${placement.piece_id}`;
  const cls = pulse ? "violation-pulse" : undefined;

  const geometry = useMemo(() => {
    if (isCirclePlacement(placement)) return null;
    const verts = Array.isArray(placement.vertices) ? placement.vertices : [];
    let minX = Infinity;
    let maxX = -Infinity;
    let minY = Infinity;
    let maxY = -Infinity;
    for (const [x, y] of verts) {
      minX = Math.min(minX, x);
      maxX = Math.max(maxX, x);
      minY = Math.min(minY, y);
      maxY = Math.max(maxY, y);
    }
    return {
      points: polygonToSvgPoints(verts, sheetW),
      labelAt: mathToSvg(polygonLabelPoint(verts), sheetW),
      width: maxX - minX,
      height: maxY - minY,
    };
  }, [placement, sheetW]);

  const cursorClass = interactive ? "cursor-move" : "cursor-pointer";

  if (isCirclePlacement(placement)) {
    const [cx, cy] = mathToSvg(placement.center, sheetW);
    const fontSize = Math.min(radius * 0.42, labelFontSize * 1.1);
    const fits = showLabel && radius * 2 > label.length * fontSize * 0.55;
    return (
      <g onPointerDown={(e) => onPiecePointerDown(e, state.instanceId)} className={cursorClass}>
        <circle
          cx={cx}
          cy={cy}
          r={radius}
          fill={fill}
          stroke={strokeColor}
          strokeWidth={strokeWidth}
          strokeDasharray={dashArray}
          className={cls}
        />
        {fits && (
          <text
            x={cx}
            y={cy + fontSize * 0.35}
            fill="#e2e8f0"
            fontSize={fontSize}
            textAnchor="middle"
            className="pointer-events-none font-mono-num"
          >
            {label}
          </text>
        )}
      </g>
    );
  }

  if (!geometry) return null;
  // Cull labels that would overflow the piece (dense sheets / zoomed-out views).
  const fits =
    showLabel &&
    geometry.width > label.length * labelFontSize * 0.55 &&
    geometry.height > labelFontSize * 1.3;

  return (
    <g onPointerDown={(e) => onPiecePointerDown(e, state.instanceId)} className={cursorClass}>
      <polygon
        points={geometry.points}
        fill={fill}
        stroke={strokeColor}
        strokeWidth={strokeWidth}
        strokeLinejoin="round"
        strokeDasharray={dashArray}
        className={cls}
      />
      {fits && (
        <text
          x={geometry.labelAt[0]}
          y={geometry.labelAt[1] + labelFontSize * 0.35}
          fill="#f8fafc"
          fontSize={labelFontSize}
          textAnchor="middle"
          className="pointer-events-none font-mono-num"
        >
          {label}
        </text>
      )}
    </g>
  );
}, glyphPropsEqual);
