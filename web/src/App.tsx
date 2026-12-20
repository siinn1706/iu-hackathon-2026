import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { BarChart3, Layers, ShieldCheck } from "lucide-react";
import type {
  BudgetPreset,
  EditorPlacementState,
  InputSpec,
  OutputSpec,
  Point2D,
  ProvenanceStats,
  RigidPose,
  SolverConfig,
  ValidationReport,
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
  buildEditorStatesFromOutput,
  createInitialProvenance,
  createNewCompleteSet,
  degToRad,
  editorStatesToOutput,
  formatPlacementsJson12,
  radToDeg,
  recordProvenanceEvent,
} from "./lib/rigid";
import { BenchmarkView } from "./components/BenchmarkView";
import { CadCanvas } from "./components/CadCanvas";
import { ComplianceDrawer } from "./components/ComplianceDrawer";
import { PieceInspector } from "./components/PieceInspector";
import { SolverPanel } from "./components/SolverPanel";
import { ViolationList } from "./components/ViolationList";

const MAX_UNDO_HISTORY = 50;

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

export default function App() {
  const [input, setInput] = useState<InputSpec>(SAMPLE_TROUSER_AND_CIRCLE);
  const [editorStates, setEditorStates] = useState<EditorPlacementState[]>([]);
  const [selectedInstanceId, setSelectedInstanceId] = useState<string | null>(null);

  const [historyPast, setHistoryPast] = useState<EditorPlacementState[][]>([]);
  const [historyFuture, setHistoryFuture] = useState<EditorPlacementState[][]>([]);

  const [report, setReport] = useState<ValidationReport | null>(null);
  const [layoutRevision, setLayoutRevision] = useState(1);
  const [validatedRevision, setValidatedRevision] = useState(0);

  const [preset, setPreset] = useState<BudgetPreset>("Fast5s");
  const [customSeconds, setCustomSeconds] = useState<number>(10);
  const [isSolving, setIsSolving] = useState(false);
  const [elapsedMs, setElapsedMs] = useState(0);
  const [errorBanner, setErrorBanner] = useState<string | null>(null);
  const [focusPoint, setFocusPoint] = useState<Point2D | null>(null);
  const [datasetFiles, setDatasetFiles] = useState<string[]>([]);
  const [selectedDataset, setSelectedDataset] = useState("");
  const [activeTab, setActiveTab] = useState<"studio" | "benchmark">("studio");
  const [complianceOpen, setComplianceOpen] = useState(false);
  const [serverStatus, setServerStatus] = useState<string>("Connecting...");
  const [provenance, setProvenance] = useState<ProvenanceStats>(() =>
    createInitialProvenance("Loaded sample trouser + circle fixture")
  );

  const solveAbortRef = useRef<AbortController | null>(null);
  const solveSessionIdRef = useRef(0);
  const inputDocIdRef = useRef(1);

  const validateAbortRef = useRef<AbortController | null>(null);
  const validateSeqRef = useRef(0);
  const throttleTimerRef = useRef<number | null>(null);
  const layoutRevisionRef = useRef(1);
  const latestStatesRef = useRef<EditorPlacementState[]>(editorStates);
  const preInteractionSnapshotRef = useRef<EditorPlacementState[] | null>(null);
  latestStatesRef.current = editorStates;

  const bumpRevision = useCallback(() => {
    const r = ++layoutRevisionRef.current;
    setLayoutRevision(r);
    return r;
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

  const runValidationNow = useCallback(
    async (spec: InputSpec, out: OutputSpec, targetRev: number): Promise<ValidationReport | null> => {
      validateAbortRef.current?.abort();
      const ac = new AbortController();
      validateAbortRef.current = ac;
      const seq = ++validateSeqRef.current;

      try {
        const rep = await validateLayout(spec, out, ac.signal);
        if (validateSeqRef.current === seq) {
          setReport(rep);
          setValidatedRevision(targetRev);
        }
        return rep;
      } catch (e) {
        if (e instanceof DOMException && e.name === "AbortError") return null;
        if (validateSeqRef.current === seq) {
          setErrorBanner(e instanceof Error ? e.message : "Validation failed");
        }
        return null;
      }
    },
    []
  );

  const scheduleThrottledValidation = useCallback(
    (spec: InputSpec) => {
      if (throttleTimerRef.current !== null) return;
      throttleTimerRef.current = window.setTimeout(() => {
        throttleTimerRef.current = null;
        const snapStates = latestStatesRef.current;
        const snapRev = layoutRevisionRef.current;
        const out = editorStatesToOutput(spec, snapStates);
        void runValidationNow(spec, out, snapRev);
      }, 40);
    },
    [runValidationNow]
  );

  // Initial validation on mount
  useEffect(() => {
    void runValidationNow(input, output, layoutRevisionRef.current);
  }, []);

  const commitEditorMutation = useCallback(
    (
      nextStates: EditorPlacementState[],
      actor: "AI" | "Human" | "Import",
      action: string,
      detail: string,
      recordUndo = true,
      explicitPrevious?: EditorPlacementState[]
    ) => {
      if (recordUndo) {
        const undoSnapshot = explicitPrevious ?? latestStatesRef.current;
        setHistoryPast((prev) => [...prev.slice(-(MAX_UNDO_HISTORY - 1)), undoSnapshot]);
        setHistoryFuture([]);
      }
      latestStatesRef.current = nextStates;
      setEditorStates(nextStates);
      const nextRev = bumpRevision();
      setErrorBanner(null);
      setProvenance((p) => recordProvenanceEvent(p, actor, action, detail));
      const nextOut = editorStatesToOutput(input, nextStates);
      void runValidationNow(input, nextOut, nextRev);
    },
    [bumpRevision, input, runValidationNow]
  );

  const loadNewInput = useCallback(
    (nextInput: InputSpec, datasetName = "") => {
      solveAbortRef.current?.abort();
      setIsSolving(false);
      inputDocIdRef.current += 1;
      setInput(nextInput);
      latestStatesRef.current = [];
      setEditorStates([]);
      setSelectedInstanceId(null);
      setHistoryPast([]);
      setHistoryFuture([]);
      setElapsedMs(0);
      setSelectedDataset(datasetName);
      setErrorBanner(null);
      const nextRev = bumpRevision();
      setProvenance(
        createInitialProvenance(
          datasetName ? `Loaded dataset ${datasetName}` : `Loaded input (${nextInput.L}x${nextInput.W} mm)`
        )
      );
      void runValidationNow(nextInput, { placements: [] }, nextRev);
    },
    [bumpRevision, runValidationNow]
  );

  const startSolveWithLocks = useCallback(
    async (useLockedPieces: boolean) => {
      solveAbortRef.current?.abort();
      const ac = new AbortController();
      solveAbortRef.current = ac;
      const sessionId = ++solveSessionIdRef.current;
      const docId = inputDocIdRef.current;

      const preSolveSnapshot = latestStatesRef.current;
      const lockedStates = useLockedPieces
        ? preSolveSnapshot.filter((s) => s.locked)
        : [];
      const lockedOutput = editorStatesToOutput(input, lockedStates);

      setIsSolving(true);
      setElapsedMs(0);
      setErrorBanner(null);

      const config: SolverConfig = {
        preset,
        timeout_ms: preset === "Custom" ? customSeconds * 1000 : null,
        seed: 42,
        early_stop: true,
        locked_placements: lockedOutput.placements,
      };

      try {
        await runSolveStream(
          input,
          config,
          {
            onHeartbeat: (ms) => {
              if (solveSessionIdRef.current === sessionId && inputDocIdRef.current === docId) {
                setElapsedMs(ms);
              }
            },
            onProgress: (p) => {
              if (solveSessionIdRef.current === sessionId && inputDocIdRef.current === docId) {
                const nextStates = buildEditorStatesFromOutput(
                  input,
                  p.best_output,
                  lockedOutput.placements
                );
                latestStatesRef.current = nextStates;
                setEditorStates(nextStates);
                setReport(p.validation_report);
                const nr = bumpRevision();
                setValidatedRevision(nr);
                setElapsedMs(p.elapsed_ms);
              }
            },
            onComplete: (outcome) => {
              if (solveSessionIdRef.current === sessionId && inputDocIdRef.current === docId) {
                const nextStates = buildEditorStatesFromOutput(
                  input,
                  outcome.output,
                  lockedOutput.placements
                );
                setHistoryPast((prev) => [...prev.slice(-(MAX_UNDO_HISTORY - 1)), preSolveSnapshot]);
                setHistoryFuture([]);
                latestStatesRef.current = nextStates;
                setEditorStates(nextStates);
                setReport(outcome.report);
                const nr = bumpRevision();
                setValidatedRevision(nr);
                setElapsedMs(outcome.elapsed_ms);
                setProvenance((p) =>
                  recordProvenanceEvent(
                    p,
                    useLockedPieces && lockedStates.length > 0 ? "Human" : "AI",
                    useLockedPieces && lockedStates.length > 0
                      ? "HITL Solve / Compact Remaining"
                      : "Auto-Solver Completed",
                    `${outcome.report.complete_sets} sets (${outcome.report.utilization_pct.toFixed(2)}%) in ${outcome.elapsed_ms} ms`
                  )
                );
              }
            },
            onErrorEvent: (err) => {
              if (solveSessionIdRef.current === sessionId && inputDocIdRef.current === docId) {
                setErrorBanner(err.error);
                if (err.report) setReport(err.report);
              }
            },
          },
          ac.signal
        );
      } catch (e) {
        if (e instanceof DOMException && e.name === "AbortError") return;
        if (e instanceof ApiConflictError) {
          setErrorBanner(e.message);
          if (e.report) setReport(e.report);
        } else {
          setErrorBanner(e instanceof Error ? e.message : "Solve stream failed");
        }
      } finally {
        if (solveSessionIdRef.current === sessionId) {
          setIsSolving(false);
        }
      }
    },
    [bumpRevision, input, preset, customSeconds]
  );

  const handleStopSolve = useCallback(async () => {
    try {
      await stopSolve();
    } catch {
      solveAbortRef.current?.abort();
    }
  }, []);

  const handleBeginInteraction = useCallback(() => {
    preInteractionSnapshotRef.current = latestStatesRef.current;
  }, []);

  const handlePreviewPose = useCallback(
    (instanceId: string, nextPose: RigidPose) => {
      const next = latestStatesRef.current.map((s) =>
        s.instanceId === instanceId
          ? { ...s, pose: nextPose, rawOverride: undefined }
          : s
      );
      latestStatesRef.current = next;
      setEditorStates(next);
      bumpRevision();
      scheduleThrottledValidation(input);
    },
    [bumpRevision, input, scheduleThrottledValidation]
  );

  const handleCommitDragOrRotate = useCallback(
    (instanceId: string, actionLabel: string, finalPose: RigidPose) => {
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
        true,
        prevSnap
      );
    },
    [commitEditorMutation]
  );

  const handleCommitNumericPose = useCallback(
    (instanceId: string, nextPose: RigidPose) => {
      const nextStates = latestStatesRef.current.map((s) =>
        s.instanceId === instanceId
          ? { ...s, pose: nextPose, rawOverride: undefined }
          : s
      );
      const item = nextStates.find((s) => s.instanceId === instanceId);
      commitEditorMutation(
        nextStates,
        "Human",
        "Numeric Pose Edit",
        item
          ? `Set ${item.set_id} ${item.piece_id} -> (${nextPose.cx.toFixed(2)}, ${nextPose.cy.toFixed(2)}) @ ${radToDeg(nextPose.thetaRad).toFixed(2)}°`
          : "Numeric edit"
      );
    },
    [commitEditorMutation]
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
      const nextStates = latestStatesRef.current.filter((s) => s.set_id !== setId);
      if (selectedInstanceId && !nextStates.some((s) => s.instanceId === selectedInstanceId)) {
        setSelectedInstanceId(null);
      }
      commitEditorMutation(nextStates, "Human", "Delete Set", `Removed Set #${setId}`);
    },
    [commitEditorMutation, selectedInstanceId]
  );

  const handleAddCompleteSet = useCallback(() => {
    const added = createNewCompleteSet(input, latestStatesRef.current);
    const nextStates = [...latestStatesRef.current, ...added];
    const newSetId = added[0]?.set_id ?? 1;
    commitEditorMutation(
      nextStates,
      "Human",
      "Add Complete Set",
      `Staged Set #${newSetId} (${added.length} pieces)`
    );
  }, [commitEditorMutation, input]);

  const handleUndo = useCallback(() => {
    if (historyPast.length === 0 || isSolving) return;
    const previous = historyPast[historyPast.length - 1];
    setHistoryPast((p) => p.slice(0, -1));
    setHistoryFuture((f) => [latestStatesRef.current, ...f.slice(0, MAX_UNDO_HISTORY - 1)]);
    latestStatesRef.current = previous;
    setEditorStates(previous);
    const nextRev = bumpRevision();
    void runValidationNow(input, editorStatesToOutput(input, previous), nextRev);
  }, [bumpRevision, historyPast, input, isSolving, runValidationNow]);

  const handleRedo = useCallback(() => {
    if (historyFuture.length === 0 || isSolving) return;
    const next = historyFuture[0];
    setHistoryFuture((f) => f.slice(1));
    setHistoryPast((p) => [...p.slice(-(MAX_UNDO_HISTORY - 1)), latestStatesRef.current]);
    latestStatesRef.current = next;
    setEditorStates(next);
    const nextRev = bumpRevision();
    void runValidationNow(input, editorStatesToOutput(input, next), nextRev);
  }, [bumpRevision, historyFuture, input, isSolving, runValidationNow]);

  // Input-safe global keyboard shortcuts (L, R, Escape, Ctrl+Z, Ctrl+Y)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (isTypingTarget(document.activeElement) || isSolving) return;

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z" && !e.shiftKey) {
        e.preventDefault();
        handleUndo();
        return;
      }
      if (
        (e.ctrlKey || e.metaKey) &&
        (e.key.toLowerCase() === "y" || (e.shiftKey && e.key.toLowerCase() === "z"))
      ) {
        e.preventDefault();
        handleRedo();
        return;
      }
      if (e.key === "Escape") {
        setSelectedInstanceId(null);
        return;
      }
      if (!selectedInstanceId) return;
      if (e.key.toLowerCase() === "l") {
        e.preventDefault();
        handleToggleLockPiece(selectedInstanceId);
        return;
      }
      if (e.key.toLowerCase() === "r") {
        const sel = latestStatesRef.current.find((s) => s.instanceId === selectedInstanceId);
        const def = sel ? input.pieces.find((p) => p.id === sel.piece_id) : undefined;
        if (sel && sel.pose && !sel.locked && def && !isCirclePiece(def)) {
          e.preventDefault();
          handleCommitNumericPose(sel.instanceId, {
            cx: sel.pose.cx,
            cy: sel.pose.cy,
            thetaRad: degToRad(radToDeg(sel.pose.thetaRad) + 90),
          });
        }
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    handleCommitNumericPose,
    handleRedo,
    handleToggleLockPiece,
    handleUndo,
    input.pieces,
    isSolving,
    selectedInstanceId,
  ]);

  const handleUploadInput = useCallback(
    async (file: File) => {
      try {
        const text = await file.text();
        const parsed = JSON.parse(text) as Partial<InputSpec> | null;
        if (
          !parsed ||
          typeof parsed.L !== "number" ||
          typeof parsed.W !== "number" ||
          !Number.isFinite(parsed.L) ||
          !Number.isFinite(parsed.W) ||
          !Array.isArray(parsed.pieces) ||
          parsed.pieces.length === 0
        ) {
          throw new Error("Expected { L, W, pieces: [...] } input schema");
        }
        for (const p of parsed.pieces) {
          if (
            !p ||
            typeof p.id !== "string" ||
            typeof p.quantity !== "number" ||
            (!Array.isArray(p.vertices) && typeof p.radius !== "number")
          ) {
            throw new Error("Each piece must specify id, quantity, and vertices or radius");
          }
        }
        loadNewInput(parsed as InputSpec, "");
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
      try {
        const text = await file.text();
        const parsed = JSON.parse(text) as Partial<OutputSpec> | null;
        if (!parsed || !Array.isArray(parsed.placements)) {
          throw new Error("Expected { placements: [...] } output schema");
        }
        for (const pl of parsed.placements) {
          if (
            !pl ||
            typeof pl.set_id !== "number" ||
            typeof pl.piece_id !== "string" ||
            (!Array.isArray(pl.vertices) && !Array.isArray(pl.center))
          ) {
            throw new Error("Each placement must specify set_id, piece_id, and vertices or center");
          }
        }
        const states = buildEditorStatesFromOutput(input, parsed as OutputSpec);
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
    [commitEditorMutation, input]
  );

  const handleSelectDataset = useCallback(
    async (name: string) => {
      try {
        const spec = await fetchDatasetFile(name);
        loadNewInput(spec, name);
      } catch (e) {
        setErrorBanner(e instanceof Error ? e.message : "Failed to load dataset file");
      }
    },
    [loadNewInput]
  );

  const handleOpenBenchFileInStudio = useCallback(
    async (fileName: string) => {
      setActiveTab("studio");
      try {
        const spec = await fetchDatasetFile(fileName);
        loadNewInput(spec, fileName);
        const cached = await fetchBenchResult(fileName);
        if (cached) {
          const states = buildEditorStatesFromOutput(spec, cached);
          latestStatesRef.current = states;
          setEditorStates(states);
          const nr = bumpRevision();
          setProvenance((p) =>
            recordProvenanceEvent(p, "AI", "Loaded Bench Result", `${fileName} (${cached.placements.length} placements)`)
          );
          void runValidationNow(spec, cached, nr);
        } else {
          // Deterministic single-file solve fallback when opened from offline/preset bench.json
          const ac = new AbortController();
          solveAbortRef.current?.abort();
          solveAbortRef.current = ac;
          const sessionId = ++solveSessionIdRef.current;
          const docId = inputDocIdRef.current;
          setIsSolving(true);
          try {
            await runSolveStream(
              spec,
              {
                preset: "Custom",
                timeout_ms: 500,
                seed: 42,
                early_stop: true,
                locked_placements: [],
              },
              {
                onComplete: (outcome) => {
                  if (solveSessionIdRef.current === sessionId && inputDocIdRef.current === docId) {
                    const states = buildEditorStatesFromOutput(spec, outcome.output);
                    latestStatesRef.current = states;
                    setEditorStates(states);
                    setReport(outcome.report);
                    const nr = bumpRevision();
                    setValidatedRevision(nr);
                    setElapsedMs(outcome.elapsed_ms);
                    setProvenance((p) =>
                      recordProvenanceEvent(
                        p,
                        "AI",
                        "Benchmark Quick-Solve",
                        `${fileName}: ${outcome.report.complete_sets} sets (${outcome.report.utilization_pct.toFixed(2)}%)`
                      )
                    );
                  }
                },
              },
              ac.signal
            );
          } finally {
            if (solveSessionIdRef.current === sessionId) setIsSolving(false);
          }
        }
      } catch (e) {
        setErrorBanner(e instanceof Error ? e.message : `Failed to open ${fileName}`);
      }
    },
    [bumpRevision, loadNewInput, runValidationNow]
  );

  // Pre-export fresh validation barrier + fail-closed warning + exact 12-decimal formatting
  const handleExportPlacements = useCallback(async () => {
    const curOut = editorStatesToOutput(input, latestStatesRef.current);
    const freshReport =
      validatedRevision === layoutRevision && report
        ? report
        : await runValidationNow(input, curOut, layoutRevision);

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
  }, [input, layoutRevision, report, runValidationNow, selectedDataset, validatedRevision]);

  const isValidating = validatedRevision !== layoutRevision;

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
          <div className="flex items-center bg-slate-950 border border-slate-800 rounded-md p-0.5 ml-2">
            <button
              type="button"
              onClick={() => setActiveTab("studio")}
              className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded text-xs font-medium transition ${
                activeTab === "studio"
                  ? "bg-cyan-500/20 text-cyan-200 border border-cyan-500/40"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <Layers className="w-3.5 h-3.5" />
              CAD Studio
            </button>
            <button
              type="button"
              onClick={() => setActiveTab("benchmark")}
              className={`inline-flex items-center gap-1.5 px-2.5 py-1 rounded text-xs font-medium transition ${
                activeTab === "benchmark"
                  ? "bg-cyan-500/20 text-cyan-200 border border-cyan-500/40"
                  : "text-slate-400 hover:text-slate-200"
              }`}
            >
              <BarChart3 className="w-3.5 h-3.5" />
              1000-File Benchmark
            </button>
          </div>
          <span className="text-[11px] font-mono-num px-2 py-0.5 rounded-full bg-slate-800 border border-slate-700 text-slate-300">
            {provenance.mode}
            {provenance.manualEdits > 0 ? ` (${provenance.manualEdits} edits)` : ""}
          </span>
          <span
            className={`text-[11px] font-mono-num px-2 py-0.5 rounded-full border ${
              isValidating
                ? "bg-cyan-500/15 border-cyan-500/40 text-cyan-300"
                : report?.valid
                  ? "bg-emerald-500/15 border-emerald-500/40 text-emerald-300"
                  : "bg-rose-500/15 border-rose-500/40 text-rose-300"
            }`}
          >
            {isValidating
              ? "Validating..."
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
            className="inline-flex items-center gap-1.5 px-2.5 py-1 rounded-md bg-emerald-500/15 hover:bg-emerald-500/25 border border-emerald-500/40 text-xs font-medium text-emerald-200"
          >
            <ShieldCheck className="w-3.5 h-3.5" />
            Responsible AI &amp; OSS
          </button>
        </div>
      </header>

      <main className="flex flex-1 min-h-0">
        {activeTab === "benchmark" ? (
          <BenchmarkView
            datasetCount={datasetFiles.length}
            onOpenInStudio={(fileName) => void handleOpenBenchFileInStudio(fileName)}
          />
        ) : (
          <>
            <PieceInspector
              input={input}
              states={editorStates}
              selectedInstanceId={selectedInstanceId}
              isSolving={isSolving}
              canUndo={historyPast.length > 0}
              canRedo={historyFuture.length > 0}
              onSelectInstance={setSelectedInstanceId}
              onCommitPoseEdit={handleCommitNumericPose}
              onToggleLockPiece={handleToggleLockPiece}
              onToggleLockSet={handleToggleLockSet}
              onDeleteSet={handleDeleteSet}
              onAddCompleteSet={handleAddCompleteSet}
              onUndo={handleUndo}
              onRedo={handleRedo}
              onSolveRemaining={() => void startSolveWithLocks(true)}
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
                onSelectInstance={setSelectedInstanceId}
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
                onStopSolve={handleStopSolve}
                onLoadSample={() => loadNewInput(SAMPLE_TROUSER_AND_CIRCLE, "")}
                onSelectDataset={handleSelectDataset}
                onUploadInput={handleUploadInput}
                onUploadPlacements={handleUploadPlacements}
                onExportPlacements={() => void handleExportPlacements()}
              />
              <ViolationList
                report={report}
                isValidating={isValidating}
                errorBanner={errorBanner}
                onFocusPoint={setFocusPoint}
              />
            </aside>
          </>
        )}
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
