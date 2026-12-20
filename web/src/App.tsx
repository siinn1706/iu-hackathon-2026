import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { BarChart3, Layers, ShieldCheck } from "lucide-react";
import type {
  BenchOpenContext,
  BudgetPreset,
  EditorPlacementState,
  InputSpec,
  OutputSpec,
  Placement,
  Point2D,
  ProvenanceStats,
  RigidPose,
  SolveOutcome,
  SolverConfig,
  ValidationReport,
  Violation,
} from "./types/nesting";
import { isCirclePiece } from "./types/nesting";
import {
  ApiConflictError,
  SAMPLE_TROUSER_AND_CIRCLE,
  fetchBenchResult,
  fetchDatasetFile,
  fetchDatasetList,
  fetchHealth,
  runSolveStream,
  stopSolve,
  validateLayout,
} from "./lib/api";
import {
  assertUploadSize,
  buildEditorStatesFromOutput,
  createInitialProvenance,
  createNewCompleteSet,
  degToRad,
  editorStatesToOutput,
  formatPlacementsJson12,
  radToDeg,
  recordProvenanceEvent,
  renumberSetIdsContiguous,
  validateUploadedInputSpec,
  validateUploadedOutputSpec,
} from "./lib/rigid";
import { benchResolveConfig } from "./lib/bench-stats";
import {
  describeLockConflict,
  planViolationSnap,
  resolveViolationPlacement,
} from "./lib/violation-snap";
import { BenchmarkView, type BenchmarkControl } from "./components/BenchmarkView";
import { CadCanvas } from "./components/CadCanvas";
import { ComplianceDrawer } from "./components/ComplianceDrawer";
import { PieceInspector } from "./components/PieceInspector";
import { SolverPanel } from "./components/SolverPanel";
import { ViolationList } from "./components/ViolationList";

const MAX_UNDO_HISTORY = 50;

type Actor = "AI" | "Human" | "Import";

interface CommitOptions {
  /** Push the pre-mutation layout onto the undo stack (default true). */
  recordUndo?: boolean;
  /** Snapshot to restore on undo instead of the current layout (e.g. pre-drag state). */
  previous?: EditorPlacementState[];
  /** Trigger a checker round-trip for the new revision (default true). */
  validate?: boolean;
}

function isTypingTarget(el: Element | null): boolean {
  if (!el) return false;
  const tag = el.tagName;
  return (
    tag === "INPUT" ||
    tag === "TEXTAREA" ||
    tag === "SELECT" ||
    (el as HTMLElement).isContentEditable
  );
}

function isAbortError(e: unknown): boolean {
  return e instanceof DOMException && e.name === "AbortError";
}

export default function App() {
  const [input, setInput] = useState<InputSpec>(SAMPLE_TROUSER_AND_CIRCLE);
  const [editorStates, setEditorStates] = useState<EditorPlacementState[]>([]);
  const [selectedInstanceId, setSelectedInstanceId] = useState<string | null>(null);

  const [historyPast, setHistoryPast] = useState<EditorPlacementState[][]>([]);
  const [historyFuture, setHistoryFuture] = useState<EditorPlacementState[][]>([]);

  const [report, setReport] = useState<ValidationReport | null>(null);
  const [layoutRevision, setLayoutRevision] = useState(1);
  const [validatedRevision, setValidatedRevision] = useState(0);
  const [validationError, setValidationError] = useState<string | null>(null);

  const [preset, setPreset] = useState<BudgetPreset>("Fast5s");
  const [customSeconds, setCustomSeconds] = useState<number>(10);
  const [isSolving, setIsSolving] = useState(false);
  const [elapsedMs, setElapsedMs] = useState(0);
  const [errorBanner, setErrorBanner] = useState<string | null>(null);
  /** Set while the layout is a fresh re-solve of a benchmark row rather than its cached result. */
  const [benchReSolveNotice, setBenchReSolveNotice] = useState<string | null>(null);
  const [focusPoint, setFocusPoint] = useState<Point2D | null>(null);
  const [datasetFiles, setDatasetFiles] = useState<string[]>([]);
  const [selectedDataset, setSelectedDataset] = useState("");
  const [activeTab, setActiveTab] = useState<"studio" | "benchmark">("studio");
  const [complianceOpen, setComplianceOpen] = useState(false);
  const [normalizeSetIds, setNormalizeSetIds] = useState(false);
  const [serverStatus, setServerStatus] = useState<string>("Connecting...");
  const [provenance, setProvenance] = useState<ProvenanceStats>(() =>
    createInitialProvenance("Loaded sample trouser + circle fixture")
  );

  const solveAbortRef = useRef<AbortController | null>(null);
  const solveSessionIdRef = useRef(0);
  const inputDocIdRef = useRef(1);
  const loadAbortRef = useRef<AbortController | null>(null);

  const validateAbortRef = useRef<AbortController | null>(null);
  const validateSeqRef = useRef(0);
  const throttleTimerRef = useRef<number | null>(null);
  const layoutRevisionRef = useRef(1);
  const validatedRevisionRef = useRef(0);
  const reportRef = useRef<ValidationReport | null>(null);
  const latestStatesRef = useRef<EditorPlacementState[]>(editorStates);
  const preInteractionSnapshotRef = useRef<EditorPlacementState[] | null>(null);
  /** Document a canvas drag/rotate began on; a gesture outliving a document load is dropped. */
  const interactionDocIdRef = useRef<number | null>(null);
  const flushPendingInspectorEditRef = useRef<(() => void) | null>(null);
  const benchControlRef = useRef<BenchmarkControl | null>(null);
  const inputRef = useRef(input);
  const isSolvingRef = useRef(isSolving);
  latestStatesRef.current = editorStates;
  inputRef.current = input;
  isSolvingRef.current = isSolving;

  const bumpRevision = useCallback(() => {
    const r = ++layoutRevisionRef.current;
    setLayoutRevision(r);
    return r;
  }, []);

  /** Records a checker report as authoritative for layout revision `rev`. */
  const applyValidatedReport = useCallback((rep: ValidationReport, rev: number) => {
    reportRef.current = rep;
    validatedRevisionRef.current = rev;
    setReport(rep);
    setValidatedRevision(rev);
    setValidationError(null);
  }, []);

  const output: OutputSpec = useMemo(
    () => editorStatesToOutput(input, editorStates),
    [input, editorStates]
  );

  useEffect(() => {
    fetchHealth()
      .then((h) => {
        setServerStatus(
          `Rust Engine v${h.version} · ${h.dataset_available ? `${h.dataset_count} dataset files` : "Local mode"}`
        );
      })
      .catch(() => setServerStatus("Server offline (start nesting-server on 127.0.0.1:3001)"));

    fetchDatasetList()
      .then((d) => {
        if (d.available) setDatasetFiles(d.files);
      })
      .catch(() => {});
  }, []);

  /** Aborts any in-flight or throttled checker request without scheduling a new one. */
  const cancelPendingValidation = useCallback(() => {
    if (throttleTimerRef.current !== null) {
      window.clearTimeout(throttleTimerRef.current);
      throttleTimerRef.current = null;
    }
    validateAbortRef.current?.abort();
    validateAbortRef.current = null;
    validateSeqRef.current += 1;
  }, []);

  const runValidationNow = useCallback(
    async (spec: InputSpec, out: OutputSpec, targetRev: number): Promise<ValidationReport | null> => {
      validateAbortRef.current?.abort();
      const ac = new AbortController();
      validateAbortRef.current = ac;
      const seq = ++validateSeqRef.current;
      setValidationError(null);

      try {
        const rep = await validateLayout(spec, out, ac.signal);
        if (validateSeqRef.current === seq) {
          applyValidatedReport(rep, targetRev);
        }
        return rep;
      } catch (e) {
        if (isAbortError(e)) return null;
        if (validateSeqRef.current === seq) {
          setValidationError(e instanceof Error ? e.message : "Validation failed");
        }
        return null;
      } finally {
        if (validateAbortRef.current === ac) validateAbortRef.current = null;
      }
    },
    [applyValidatedReport]
  );

  /** Re-validates the current layout if no report covers the current revision. */
  const revalidateIfStale = useCallback(() => {
    if (validatedRevisionRef.current === layoutRevisionRef.current) return;
    const spec = inputRef.current;
    void runValidationNow(
      spec,
      editorStatesToOutput(spec, latestStatesRef.current),
      layoutRevisionRef.current
    );
  }, [runValidationNow]);

  const scheduleThrottledValidation = useCallback(() => {
    if (throttleTimerRef.current !== null) return;
    throttleTimerRef.current = window.setTimeout(() => {
      throttleTimerRef.current = null;
      const spec = inputRef.current;
      const out = editorStatesToOutput(spec, latestStatesRef.current);
      void runValidationNow(spec, out, layoutRevisionRef.current);
    }, 40);
  }, [runValidationNow]);

  // Initial validation on mount; cancel everything on unmount (e.g. ErrorBoundary session reset).
  useEffect(() => {
    void runValidationNow(
      inputRef.current,
      editorStatesToOutput(inputRef.current, latestStatesRef.current),
      layoutRevisionRef.current
    );
    return () => {
      cancelPendingValidation();
      solveAbortRef.current?.abort();
      loadAbortRef.current?.abort();
    };
  }, [cancelPendingValidation, runValidationNow]);

  const commitEditorMutation = useCallback(
    (
      nextStates: EditorPlacementState[],
      actor: Actor,
      action: string,
      detail: string,
      options: CommitOptions = {}
    ): number => {
      const { recordUndo = true, previous, validate = true } = options;
      if (recordUndo) {
        const undoSnapshot = previous ?? latestStatesRef.current;
        setHistoryPast((prev) => [...prev.slice(-(MAX_UNDO_HISTORY - 1)), undoSnapshot]);
        setHistoryFuture([]);
      }
      latestStatesRef.current = nextStates;
      setEditorStates(nextStates);
      const nextRev = bumpRevision();
      setErrorBanner(null);
      setProvenance((p) => recordProvenanceEvent(p, actor, action, detail));
      if (validate) {
        const spec = inputRef.current;
        void runValidationNow(spec, editorStatesToOutput(spec, nextStates), nextRev);
      }
      return nextRev;
    },
    [bumpRevision, runValidationNow]
  );

  /** Cancels a running CAD solve stream and releases the Studio's solving lock. */
  const abortCadSolve = useCallback(() => {
    if (!solveAbortRef.current) return;
    solveAbortRef.current.abort();
    solveAbortRef.current = null;
    solveSessionIdRef.current += 1;
    setIsSolving(false);
  }, []);

  const loadNewInput = useCallback(
    (nextInput: InputSpec, datasetName = "") => {
      loadAbortRef.current?.abort();
      loadAbortRef.current = null;
      abortCadSolve();
      cancelPendingValidation();
      preInteractionSnapshotRef.current = null;
      interactionDocIdRef.current = null;
      inputDocIdRef.current += 1;
      inputRef.current = nextInput;
      setInput(nextInput);
      latestStatesRef.current = [];
      setEditorStates([]);
      setSelectedInstanceId(null);
      setHistoryPast([]);
      setHistoryFuture([]);
      setElapsedMs(0);
      setSelectedDataset(datasetName);
      setErrorBanner(null);
      setBenchReSolveNotice(null);
      const nextRev = bumpRevision();
      setProvenance(
        createInitialProvenance(
          datasetName ? `Loaded dataset ${datasetName}` : `Loaded input (${nextInput.L}x${nextInput.W} mm)`
        )
      );
      void runValidationNow(nextInput, { placements: [] }, nextRev);
    },
    [abortCadSolve, bumpRevision, cancelPendingValidation, runValidationNow]
  );

  /**
   * Streams one solver session into the editor. The first progress frame pushes the pre-solve
   * layout onto the undo stack, so even a solve that is stopped early can be undone.
   */
  const runSolveSession = useCallback(
    async (
      spec: InputSpec,
      config: SolverConfig,
      lockedPlacements: Placement[],
      describe: (outcome: SolveOutcome) => { actor: Actor; action: string; detail: string }
    ) => {
      // A CAD solve and a benchmark sweep share the server's single job slot.
      benchControlRef.current?.abortSweep();
      cancelPendingValidation();
      solveAbortRef.current?.abort();
      const ac = new AbortController();
      solveAbortRef.current = ac;
      const sessionId = ++solveSessionIdRef.current;
      const docId = inputDocIdRef.current;
      const isCurrent = () =>
        solveSessionIdRef.current === sessionId && inputDocIdRef.current === docId;

      const preSolveSnapshot = latestStatesRef.current;
      let undoPushed = false;
      const pushUndoOnce = () => {
        if (undoPushed) return;
        undoPushed = true;
        setHistoryPast((prev) => [...prev.slice(-(MAX_UNDO_HISTORY - 1)), preSolveSnapshot]);
        setHistoryFuture([]);
      };
      const applySolverLayout = (out: OutputSpec, rep: ValidationReport, ms: number) => {
        pushUndoOnce();
        const nextStates = buildEditorStatesFromOutput(spec, out, lockedPlacements);
        latestStatesRef.current = nextStates;
        setEditorStates(nextStates);
        applyValidatedReport(rep, bumpRevision());
        setElapsedMs(ms);
      };

      setIsSolving(true);
      setElapsedMs(0);
      setErrorBanner(null);

      try {
        await runSolveStream(
          spec,
          config,
          {
            onHeartbeat: (ms) => {
              if (isCurrent()) setElapsedMs(ms);
            },
            onProgress: (p) => {
              if (isCurrent()) applySolverLayout(p.best_output, p.validation_report, p.elapsed_ms);
            },
            onComplete: (outcome) => {
              if (!isCurrent()) return;
              applySolverLayout(outcome.output, outcome.report, outcome.elapsed_ms);
              const { actor, action, detail } = describe(outcome);
              setProvenance((p) => recordProvenanceEvent(p, actor, action, detail));
            },
            onErrorEvent: (err) => {
              if (!isCurrent()) return;
              setErrorBanner(describeLockConflict(err.error, err.report));
            },
          },
          ac.signal
        );
      } catch (e) {
        if (isAbortError(e) || !isCurrent()) return;
        if (e instanceof ApiConflictError) {
          setErrorBanner(describeLockConflict(e.message, e.report));
        } else {
          setErrorBanner(e instanceof Error ? e.message : "Solve stream failed");
        }
      } finally {
        if (solveSessionIdRef.current === sessionId) {
          solveAbortRef.current = null;
          setIsSolving(false);
          revalidateIfStale();
        }
      }
    },
    [applyValidatedReport, bumpRevision, cancelPendingValidation, revalidateIfStale]
  );

  const startSolveWithLocks = useCallback(
    async (useLockedPieces: boolean) => {
      flushPendingInspectorEditRef.current?.();
      const current = latestStatesRef.current;
      const lockedStates = useLockedPieces ? current.filter((s) => s.locked) : [];
      if (!useLockedPieces) {
        const lockedCount = current.filter((s) => s.locked).length;
        if (
          lockedCount > 0 &&
          !window.confirm(
            `Run Auto-Solver replaces the whole layout and clears ${lockedCount} locked piece(s).\n\nUse "Solve / Compact Remaining" to keep them. Continue anyway?`
          )
        ) {
          return;
        }
      }
      const spec = inputRef.current;
      const lockedOutput = editorStatesToOutput(spec, lockedStates);
      const config: SolverConfig = {
        preset,
        timeout_ms: preset === "Custom" ? customSeconds * 1000 : null,
        seed: 42,
        early_stop: true,
        locked_placements: lockedOutput.placements,
      };
      const hitl = useLockedPieces && lockedStates.length > 0;
      setBenchReSolveNotice(null);
      await runSolveSession(spec, config, lockedOutput.placements, (outcome) => ({
        actor: hitl ? "Human" : "AI",
        action: hitl ? "HITL Solve / Compact Remaining" : "Auto-Solver Completed",
        detail: `${outcome.report.complete_sets} sets (${outcome.report.utilization_pct.toFixed(2)}%) in ${outcome.elapsed_ms} ms`,
      }));
    },
    [customSeconds, preset, runSolveSession]
  );

  const handleStopSolve = useCallback(async () => {
    try {
      const { stopped } = await stopSolve();
      // Nothing was running server-side: release the client stream instead of waiting.
      if (!stopped) abortCadSolve();
    } catch {
      abortCadSolve();
    }
  }, [abortCadSolve]);

  /** Selection changes first commit any typed-but-uncommitted inspector edit to its own piece. */
  const handleSelectInstance = useCallback((instanceId: string | null) => {
    flushPendingInspectorEditRef.current?.();
    setSelectedInstanceId(instanceId);
  }, []);

  const handleBeginInteraction = useCallback((instanceId: string): RigidPose | null => {
    // Flush before snapshotting so the undo entry and the gesture both start from typed edits.
    flushPendingInspectorEditRef.current?.();
    if (isSolvingRef.current) return null;
    const st = latestStatesRef.current.find((s) => s.instanceId === instanceId);
    if (!st || st.locked || !st.pose) return null;
    preInteractionSnapshotRef.current = latestStatesRef.current;
    interactionDocIdRef.current = inputDocIdRef.current;
    return st.pose;
  }, []);

  const handlePreviewPose = useCallback(
    (instanceId: string, nextPose: RigidPose) => {
      if (interactionDocIdRef.current !== inputDocIdRef.current) return;
      const next = latestStatesRef.current.map((s) =>
        s.instanceId === instanceId
          ? { ...s, pose: nextPose, rawOverride: undefined }
          : s
      );
      latestStatesRef.current = next;
      setEditorStates(next);
      bumpRevision();
      scheduleThrottledValidation();
    },
    [bumpRevision, scheduleThrottledValidation]
  );

  const handleCommitDragOrRotate = useCallback(
    (instanceId: string, actionLabel: string, finalPose: RigidPose) => {
      const gestureDocId = interactionDocIdRef.current;
      interactionDocIdRef.current = null;
      // A document load during the gesture already reset the editor; nothing to commit.
      if (gestureDocId !== inputDocIdRef.current) return;
      if (!latestStatesRef.current.some((s) => s.instanceId === instanceId)) {
        preInteractionSnapshotRef.current = null;
        return;
      }
      if (throttleTimerRef.current !== null) {
        window.clearTimeout(throttleTimerRef.current);
        throttleTimerRef.current = null;
      }
      const prevSnap = preInteractionSnapshotRef.current ?? latestStatesRef.current;
      preInteractionSnapshotRef.current = null;
      const nextStates = latestStatesRef.current.map((s) =>
        s.instanceId === instanceId
          ? { ...s, pose: finalPose, rawOverride: undefined }
          : s
      );
      const item = nextStates.find((s) => s.instanceId === instanceId);
      commitEditorMutation(
        nextStates,
        "Human",
        actionLabel,
        item
          ? `Set ${item.set_id} ${item.piece_id} -> (${finalPose.cx.toFixed(1)}, ${finalPose.cy.toFixed(1)}) @ ${radToDeg(finalPose.thetaRad).toFixed(1)}°`
          : actionLabel,
        { previous: prevSnap }
      );
    },
    [commitEditorMutation]
  );

  /** Commits a new pose for one unlocked piece as a single undoable step. */
  const commitPose = useCallback(
    (instanceId: string, nextPose: RigidPose, action = "Numeric Pose Edit", detail?: string) => {
      if (isSolvingRef.current) return;
      if (!Number.isFinite(nextPose.cx) || !Number.isFinite(nextPose.cy) || !Number.isFinite(nextPose.thetaRad)) {
        return;
      }
      const target = latestStatesRef.current.find((s) => s.instanceId === instanceId);
      if (!target || target.locked || !target.pose) return;
      const nextStates = latestStatesRef.current.map((s) =>
        s.instanceId === instanceId
          ? { ...s, pose: nextPose, rawOverride: undefined }
          : s
      );
      commitEditorMutation(
        nextStates,
        "Human",
        action,
        detail ??
          `Set ${target.set_id} ${target.piece_id} -> (${nextPose.cx.toFixed(4)}, ${nextPose.cy.toFixed(4)}) @ ${radToDeg(nextPose.thetaRad).toFixed(4)}°`
      );
    },
    [commitEditorMutation]
  );

  const handleCommitNumericPose = useCallback(
    (instanceId: string, nextPose: RigidPose) => commitPose(instanceId, nextPose),
    [commitPose]
  );

  const handleToggleLockPiece = useCallback(
    (instanceId: string) => {
      const target = latestStatesRef.current.find((s) => s.instanceId === instanceId);
      if (!target) return;
      const nextLocked = !target.locked;
      const nextStates = latestStatesRef.current.map((s) =>
        s.instanceId === instanceId ? { ...s, locked: nextLocked } : s
      );
      commitEditorMutation(
        nextStates,
        "Human",
        nextLocked ? "Lock Piece" : "Unlock Piece",
        `Set ${target.set_id} ${target.piece_id}`
      );
    },
    [commitEditorMutation]
  );

  const handleToggleLockSet = useCallback(
    (setId: number, lockAll: boolean) => {
      const nextStates = latestStatesRef.current.map((s) =>
        s.set_id === setId ? { ...s, locked: lockAll } : s
      );
      commitEditorMutation(
        nextStates,
        "Human",
        lockAll ? "Lock Set" : "Unlock Set",
        `Set #${setId}`
      );
    },
    [commitEditorMutation]
  );

  const handleDeleteSet = useCallback(
    (setId: number) => {
      flushPendingInspectorEditRef.current?.();
      const nextStates = latestStatesRef.current.filter((s) => s.set_id !== setId);
      if (selectedInstanceId && !nextStates.some((s) => s.instanceId === selectedInstanceId)) {
        setSelectedInstanceId(null);
      }
      commitEditorMutation(nextStates, "Human", "Delete Set", `Removed Set #${setId}`);
    },
    [commitEditorMutation, selectedInstanceId]
  );

  const handleAddCompleteSet = useCallback(() => {
    const added = createNewCompleteSet(inputRef.current, latestStatesRef.current);
    const nextStates = [...latestStatesRef.current, ...added];
    const newSetId = added[0]?.set_id ?? 1;
    commitEditorMutation(
      nextStates,
      "Human",
      "Add Complete Set",
      `Staged Set #${newSetId} (${added.length} pieces)`
    );
  }, [commitEditorMutation]);

  const restoreHistoryState = useCallback(
    (states: EditorPlacementState[]) => {
      latestStatesRef.current = states;
      setEditorStates(states);
      const nextRev = bumpRevision();
      const spec = inputRef.current;
      void runValidationNow(spec, editorStatesToOutput(spec, states), nextRev);
    },
    [bumpRevision, runValidationNow]
  );

  const handleUndo = useCallback(() => {
    if (historyPast.length === 0 || isSolving) return;
    const previous = historyPast[historyPast.length - 1];
    setHistoryPast((p) => p.slice(0, -1));
    setHistoryFuture((f) => [latestStatesRef.current, ...f.slice(0, MAX_UNDO_HISTORY - 1)]);
    restoreHistoryState(previous);
  }, [historyPast, isSolving, restoreHistoryState]);

  const handleRedo = useCallback(() => {
    if (historyFuture.length === 0 || isSolving) return;
    const next = historyFuture[0];
    setHistoryFuture((f) => f.slice(1));
    setHistoryPast((p) => [...p.slice(-(MAX_UNDO_HISTORY - 1)), latestStatesRef.current]);
    restoreHistoryState(next);
  }, [historyFuture, isSolving, restoreHistoryState]);

  /** Translates (mm) and/or rotates (degrees, CCW) the selected unlocked piece by a small step. */
  const nudgeSelected = useCallback(
    (dx: number, dy: number, dDeg: number, action: string) => {
      if (!selectedInstanceId) return;
      const sel = latestStatesRef.current.find((s) => s.instanceId === selectedInstanceId);
      if (!sel || !sel.pose || sel.locked) return;
      const def = inputRef.current.pieces.find((p) => p.id === sel.piece_id);
      if (dDeg !== 0 && (!def || isCirclePiece(def))) return;
      commitPose(
        sel.instanceId,
        {
          cx: sel.pose.cx + dx,
          cy: sel.pose.cy + dy,
          thetaRad: dDeg !== 0 ? degToRad(radToDeg(sel.pose.thetaRad) + dDeg) : sel.pose.thetaRad,
        },
        action
      );
    },
    [commitPose, selectedInstanceId]
  );

  // Global CAD shortcuts. Escape closes the compliance dialog with top priority; every CAD
  // shortcut is suppressed while the Studio tab is hidden or the dialog is open, while typing,
  // and while the solver owns the layout.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (complianceOpen) {
        if (e.key === "Escape") setComplianceOpen(false);
        return;
      }
      if (activeTab !== "studio") return;
      if (isTypingTarget(document.activeElement) || isSolving) return;

      const mod = e.ctrlKey || e.metaKey;
      const key = e.key.toLowerCase();
      if (mod && key === "z" && !e.shiftKey) {
        e.preventDefault();
        handleUndo();
        return;
      }
      if (mod && (key === "y" || (e.shiftKey && key === "z"))) {
        e.preventDefault();
        handleRedo();
        return;
      }
      if (e.key === "Escape") {
        handleSelectInstance(null);
        return;
      }
      if (!selectedInstanceId || mod) return;

      if (e.key.startsWith("Arrow")) {
        const step = e.shiftKey ? 10 : e.altKey ? 0.1 : 1;
        const dx = e.key === "ArrowLeft" ? -step : e.key === "ArrowRight" ? step : 0;
        const dy = e.key === "ArrowDown" ? -step : e.key === "ArrowUp" ? step : 0;
        if (dx !== 0 || dy !== 0) {
          e.preventDefault();
          nudgeSelected(dx, dy, 0, `Arrow Nudge ${step} mm`);
        }
        return;
      }
      if (e.code === "BracketLeft" || e.code === "BracketRight") {
        e.preventDefault();
        const step = e.shiftKey ? 15 : e.altKey ? 0.1 : 1;
        const dDeg = e.code === "BracketLeft" ? step : -step;
        nudgeSelected(0, 0, dDeg, `Rotate ${dDeg > 0 ? "+" : ""}${dDeg}°`);
        return;
      }
      if (e.altKey) return;
      if (key === "l") {
        e.preventDefault();
        handleToggleLockPiece(selectedInstanceId);
        return;
      }
      if (key === "r") {
        e.preventDefault();
        nudgeSelected(0, 0, 90, "Rotate +90°");
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    activeTab,
    complianceOpen,
    handleRedo,
    handleSelectInstance,
    handleToggleLockPiece,
    handleUndo,
    isSolving,
    nudgeSelected,
    selectedInstanceId,
  ]);

  const handleUploadInput = useCallback(
    async (file: File) => {
      const docId = inputDocIdRef.current;
      try {
        assertUploadSize(file);
        const text = await file.text();
        if (docId !== inputDocIdRef.current) return;
        const spec = validateUploadedInputSpec(JSON.parse(text) as unknown);
        loadNewInput(spec, "");
      } catch (e) {
        setErrorBanner(
          e instanceof Error ? `Invalid input JSON: ${e.message}` : "Invalid input JSON"
        );
      }
    },
    [loadNewInput]
  );

  const handleUploadPlacements = useCallback(
    async (file: File) => {
      const docId = inputDocIdRef.current;
      try {
        assertUploadSize(file);
        const text = await file.text();
        if (docId !== inputDocIdRef.current) return;
        const parsed = validateUploadedOutputSpec(JSON.parse(text) as unknown);
        flushPendingInspectorEditRef.current?.();
        const states = buildEditorStatesFromOutput(inputRef.current, parsed);
        setSelectedInstanceId(null);
        commitEditorMutation(
          states,
          "Import",
          "Imported placements.json",
          `${file.name} (${parsed.placements.length} placements)`
        );
      } catch (e) {
        setErrorBanner(
          e instanceof Error ? `Invalid placements JSON: ${e.message}` : "Invalid placements JSON"
        );
      }
    },
    [commitEditorMutation]
  );

  /** Starts a cancellable dataset/bench fetch, superseding any earlier one. */
  const beginLoad = useCallback(() => {
    loadAbortRef.current?.abort();
    const ac = new AbortController();
    loadAbortRef.current = ac;
    return ac;
  }, []);

  const handleSelectDataset = useCallback(
    async (name: string) => {
      const ac = beginLoad();
      const docId = inputDocIdRef.current;
      try {
        const spec = await fetchDatasetFile(name, ac.signal);
        if (ac.signal.aborted || docId !== inputDocIdRef.current) return;
        loadNewInput(spec, name);
      } catch (e) {
        if (isAbortError(e) || docId !== inputDocIdRef.current) return;
        setErrorBanner(e instanceof Error ? e.message : "Failed to load dataset file");
      }
    },
    [beginLoad, loadNewInput]
  );

  const handleOpenBenchFileInStudio = useCallback(
    async (ctx: BenchOpenContext) => {
      const { fileName, jobId } = ctx;
      setActiveTab("studio");
      const ac = beginLoad();
      const startDocId = inputDocIdRef.current;
      try {
        const spec = await fetchDatasetFile(fileName, ac.signal);
        if (ac.signal.aborted || startDocId !== inputDocIdRef.current) return;
        loadNewInput(spec, fileName);
        const docId = inputDocIdRef.current;

        let cached: OutputSpec | null = null;
        if (jobId !== null) {
          const resultLoad = beginLoad();
          cached = await fetchBenchResult(fileName, { jobId, signal: resultLoad.signal });
          if (resultLoad.signal.aborted) return;
        }
        if (docId !== inputDocIdRef.current) return;

        if (cached) {
          const states = buildEditorStatesFromOutput(spec, validateUploadedOutputSpec(cached));
          commitEditorMutation(
            states,
            "AI",
            "Loaded Bench Result",
            `${fileName} (${cached.placements.length} placements, sweep #${jobId})`,
            { recordUndo: false }
          );
          return;
        }

        // No cached layout for this row: re-solve with the run's own seed and per-file budget.
        const config = benchResolveConfig(ctx);
        const params = `seed ${config.seed}, ${config.timeout_ms} ms`;
        setBenchReSolveNotice(
          `Re-solved (${params}); the benchmark's own layout was not cached, so sets and utilization may differ from the row`
        );
        await runSolveSession(spec, config, [], (outcome) => ({
          actor: "AI",
          action: "Benchmark Re-Solve (not cached)",
          detail: `${fileName}: ${outcome.report.complete_sets} sets (${outcome.report.utilization_pct.toFixed(2)}%) with ${params}`,
        }));
      } catch (e) {
        if (isAbortError(e)) return;
        setErrorBanner(e instanceof Error ? e.message : `Failed to open ${fileName}`);
      }
    },
    [beginLoad, commitEditorMutation, loadNewInput, runSolveSession]
  );

  // Pre-export fresh validation barrier + fail-closed warning + exact 12-decimal formatting
  const handleExportPlacements = useCallback(async () => {
    flushPendingInspectorEditRef.current?.();
    const spec = inputRef.current;
    let states = latestStatesRef.current;
    let rev = layoutRevisionRef.current;

    if (normalizeSetIds) {
      const renumbered = renumberSetIdsContiguous(states);
      if (renumbered !== states) {
        const n = new Set(renumbered.filter((s) => s.set_id >= 1).map((s) => s.set_id)).size;
        // Renumber first, then validate exactly what will be written.
        rev = commitEditorMutation(
          renumbered,
          "Human",
          "Normalize set_id",
          `Renumbered ${n} set(s) to 1..${n} before export`,
          { validate: false }
        );
        states = renumbered;
      }
    }

    const curOut = editorStatesToOutput(spec, states);
    const freshReport =
      validatedRevisionRef.current === rev && reportRef.current
        ? reportRef.current
        : await runValidationNow(spec, curOut, rev);

    if (!freshReport) {
      const proceed = window.confirm(
        "Warning: Could not reach the Rust IEEE-754 checker to verify the current layout.\n\nExport unverified placements.json anyway?"
      );
      if (!proceed) return;
    } else if (!freshReport.valid) {
      const proceed = window.confirm(
        `Warning: Current layout has ${freshReport.violations.length} IEEE-754 violation(s) and would score 0 in official judging.\n\nExport anyway?`
      );
      if (!proceed) return;
    }

    const json12 = formatPlacementsJson12(curOut);
    const blob = new Blob([json12], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = selectedDataset
      ? selectedDataset.replace(/\.json$/, "_placements.json")
      : "placements.json";
    a.click();
    URL.revokeObjectURL(url);
  }, [commitEditorMutation, normalizeSetIds, runValidationNow, selectedDataset]);

  const isValidating = validatedRevision !== layoutRevision && validationError === null;

  const handleFocusViolation = useCallback(
    (v: Violation) => {
      // Only trust the index while the report still describes the current layout.
      const st =
        validatedRevisionRef.current === layoutRevisionRef.current
          ? resolveViolationPlacement(v, latestStatesRef.current)
          : undefined;
      if (st) handleSelectInstance(st.instanceId);
      if (v.witness_a) setFocusPoint(v.witness_a);
      else if (st?.pose) setFocusPoint([st.pose.cx, st.pose.cy]);
    },
    [handleSelectInstance]
  );

  const handleSnapViolation = useCallback(
    (v: Violation) => {
      if (isSolvingRef.current) return;
      // Commit any typed inspector edit first: if it moves a piece, the report (and its
      // witness points) no longer describes the layout and the snap must wait for re-validation.
      const revBeforeFlush = layoutRevisionRef.current;
      flushPendingInspectorEditRef.current?.();
      if (
        layoutRevisionRef.current !== revBeforeFlush ||
        validatedRevisionRef.current !== revBeforeFlush
      ) {
        setErrorBanner("Layout changed since this report; wait for re-validation");
        return;
      }
      const plan = planViolationSnap(v, inputRef.current, latestStatesRef.current);
      if (!plan.ok) {
        setErrorBanner(plan.reason);
        return;
      }
      setSelectedInstanceId(plan.instanceId);
      commitPose(plan.instanceId, plan.pose, plan.action, plan.detail);
    },
    [commitPose]
  );

  const tabButtonClass = (tab: "studio" | "benchmark") =>
    `inline-flex items-center gap-1.5 px-2.5 py-1 rounded text-xs font-medium transition ${
      activeTab === tab
        ? "bg-cyan-500/20 text-cyan-200 border border-cyan-500/40"
        : "text-slate-400 hover:text-slate-200"
    }`;

  return (
    <div className="flex flex-col h-screen bg-slate-950 text-slate-100">
      <header className="h-12 shrink-0 px-4 border-b border-slate-800 bg-slate-900/90 flex items-center justify-between gap-4">
        <div className="flex items-center gap-2.5">
          <div className="p-1.5 rounded-md bg-cyan-500/15 border border-cyan-400/40 text-cyan-300">
            <Layers className="w-4 h-4" />
          </div>
          <h1 className="text-sm font-semibold tracking-tight text-slate-100">
            Garment Nesting Studio
          </h1>
          <div
            role="tablist"
            aria-label="Workspace"
            className="flex items-center bg-slate-950 border border-slate-800 rounded-md p-0.5 ml-2"
          >
            <button
              type="button"
              role="tab"
              id="tab-studio"
              aria-selected={activeTab === "studio"}
              aria-controls="panel-studio"
              onClick={() => setActiveTab("studio")}
              className={tabButtonClass("studio")}
            >
              <Layers className="w-3.5 h-3.5" />
              CAD Studio
            </button>
            <button
              type="button"
              role="tab"
              id="tab-benchmark"
              aria-selected={activeTab === "benchmark"}
              aria-controls="panel-benchmark"
              onClick={() => {
                flushPendingInspectorEditRef.current?.();
                setActiveTab("benchmark");
              }}
              className={tabButtonClass("benchmark")}
            >
              <BarChart3 className="w-3.5 h-3.5" />
              1000-File Benchmark
            </button>
          </div>
          <span className="text-[11px] font-mono-num px-2 py-0.5 rounded-full bg-slate-800 border border-slate-700 text-slate-300">
            {provenance.mode}
            {provenance.manualEdits > 0 ? ` (${provenance.manualEdits} edits)` : ""}
          </span>
          {benchReSolveNotice && (
            <span
              title={benchReSolveNotice}
              className="text-[11px] px-2 py-0.5 rounded-full bg-amber-500/15 border border-amber-500/40 text-amber-300"
            >
              Re-solved, not cached
            </span>
          )}
          <span
            role="status"
            className={`text-[11px] font-mono-num px-2 py-0.5 rounded-full border ${
              isValidating
                ? "bg-cyan-500/15 border-cyan-500/40 text-cyan-300"
                : validationError
                  ? "bg-amber-500/15 border-amber-500/40 text-amber-300"
                  : report?.valid
                    ? "bg-emerald-500/15 border-emerald-500/40 text-emerald-300"
                    : "bg-rose-500/15 border-rose-500/40 text-rose-300"
            }`}
          >
            {isValidating
              ? "Validating..."
              : validationError
                ? "Checker unavailable"
                : report?.valid
                  ? "IEEE-754 Verified ✓"
                  : `${report?.violations.length ?? 0} Violations`}
          </span>
        </div>
        <div className="flex items-center gap-3">
          <div className="text-xs font-mono-num text-slate-400 hidden xl:block">{serverStatus}</div>
          <button
            type="button"
            onClick={() => setComplianceOpen(true)}
            aria-haspopup="dialog"
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-500/40 text-xs font-medium text-emerald-200"
          >
            <ShieldCheck className="w-3.5 h-3.5" />
            Responsible AI &amp; OSS
          </button>
        </div>
      </header>

      <main className="flex flex-1 min-h-0">
        {/* Both workspaces stay mounted; the benchmark sweep survives tab switches. */}
        <div
          id="panel-benchmark"
          role="tabpanel"
          aria-labelledby="tab-benchmark"
          className={activeTab === "benchmark" ? "flex flex-1 min-h-0 min-w-0" : "hidden"}
        >
          <BenchmarkView
            datasetCount={datasetFiles.length}
            active={activeTab === "benchmark"}
            onOpenInStudio={(ctx) => void handleOpenBenchFileInStudio(ctx)}
            onBeforeStartSweep={abortCadSolve}
            controlRef={benchControlRef}
          />
        </div>

        <div
          id="panel-studio"
          role="tabpanel"
          aria-labelledby="tab-studio"
          className={activeTab === "studio" ? "flex flex-1 min-h-0 min-w-0" : "hidden"}
        >
          <PieceInspector
            input={input}
            states={editorStates}
            selectedInstanceId={selectedInstanceId}
            isSolving={isSolving}
            canUndo={historyPast.length > 0}
            canRedo={historyFuture.length > 0}
            onSelectInstance={handleSelectInstance}
            onCommitPoseEdit={handleCommitNumericPose}
            onToggleLockPiece={handleToggleLockPiece}
            onToggleLockSet={handleToggleLockSet}
            onDeleteSet={handleDeleteSet}
            onAddCompleteSet={handleAddCompleteSet}
            onUndo={handleUndo}
            onRedo={handleRedo}
            onSolveRemaining={() => void startSolveWithLocks(true)}
            flushPendingEditRef={flushPendingInspectorEditRef}
          />

          <div className="flex-1 min-w-0 flex flex-col">
            <CadCanvas
              input={input}
              states={editorStates}
              output={output}
              report={report}
              selectedInstanceId={selectedInstanceId}
              isSolving={isSolving}
              focusPoint={focusPoint}
              onFocusHandled={() => setFocusPoint(null)}
              onSelectInstance={handleSelectInstance}
              onBeginInteraction={handleBeginInteraction}
              onPreviewPose={handlePreviewPose}
              onCommitDragOrRotate={handleCommitDragOrRotate}
            />
          </div>

          <aside className="w-88 shrink-0 border-l border-slate-800 bg-slate-950 flex flex-col min-h-0">
            <SolverPanel
              preset={preset}
              customSeconds={customSeconds}
              isSolving={isSolving}
              elapsedMs={elapsedMs}
              report={report}
              datasetFiles={datasetFiles}
              selectedDataset={selectedDataset}
              onPresetChange={setPreset}
              onCustomSecondsChange={setCustomSeconds}
              onStartSolve={() => void startSolveWithLocks(false)}
              onStopSolve={() => void handleStopSolve()}
              onLoadSample={() => loadNewInput(SAMPLE_TROUSER_AND_CIRCLE, "")}
              onSelectDataset={(name) => void handleSelectDataset(name)}
              onUploadInput={(file) => void handleUploadInput(file)}
              onUploadPlacements={(file) => void handleUploadPlacements(file)}
              onExportPlacements={() => void handleExportPlacements()}
              normalizeSetIds={normalizeSetIds}
              onNormalizeSetIdsChange={setNormalizeSetIds}
            />
            <ViolationList
              report={report}
              input={input}
              states={editorStates}
              isSolving={isSolving}
              isValidating={isValidating}
              errorBanner={errorBanner}
              validationError={validationError}
              onFocusViolation={handleFocusViolation}
              onSnapViolation={handleSnapViolation}
            />
          </aside>
        </div>
      </main>
      <ComplianceDrawer
        open={complianceOpen}
        onClose={() => setComplianceOpen(false)}
        provenance={provenance}
        report={report}
        isValidating={isValidating}
      />
    </div>
  );
}
