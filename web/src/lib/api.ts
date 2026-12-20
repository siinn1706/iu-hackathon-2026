import type {
  BenchFileRecord,
  BenchRequest,
  BenchSummary,
  DatasetListResponse,
  HealthResponse,
  InputSpec,
  OutputSpec,
  SolveOutcome,
  SolveProgress,
  SolverConfig,
  ValidationReport,
} from "../types/nesting";

export const STUDIO_HEADERS: Record<string, string> = {
  "Content-Type": "application/json",
  "X-Nesting-Studio": "1",
};

export const SAMPLE_TROUSER_AND_CIRCLE: InputSpec = {
  L: 6000,
  W: 1500,
  pieces: [
    {
      id: "TROUSER_FRONT",
      quantity: 2,
      vertices: [
        [0.0, 20.0],
        [420.0, 0.0],
        [860.0, 15.0],
        [910.0, 65.0],
        [890.0, 210.0],
        [720.0, 235.0],
        [685.0, 165.0],
        [430.0, 190.0],
        [0.0, 175.0],
      ],
    },
    {
      id: "POCKET_C",
      quantity: 1,
      vertices: [
        [0.0, 0.0],
        [240.0, 0.0],
        [240.0, 50.0],
        [60.0, 50.0],
        [60.0, 190.0],
        [240.0, 190.0],
        [240.0, 240.0],
        [0.0, 240.0],
      ],
    },
    {
      id: "WAISTBAND_COLLINEAR",
      quantity: 1,
      vertices: [
        [0.0, 0.0],
        [250.0, 0.0],
        [500.0, 0.0],
        [500.0, 75.0],
        [250.0, 75.0],
        [0.0, 75.0],
      ],
    },
    {
      id: "BADGE_CIRCLE",
      quantity: 2,
      radius: 45,
    },
  ],
};

export class ApiConflictError extends Error {
  readonly status: number;
  readonly report?: ValidationReport;

  constructor(message: string, status: number, report?: ValidationReport) {
    super(message);
    this.name = "ApiConflictError";
    this.status = status;
    this.report = report;
  }
}

export async function fetchHealth(): Promise<HealthResponse> {
  const res = await fetch("/api/health");
  if (!res.ok) {
    throw new Error(`Health check failed (HTTP ${res.status})`);
  }
  return (await res.json()) as HealthResponse;
}

export async function fetchDatasetList(): Promise<DatasetListResponse> {
  const res = await fetch("/api/dataset");
  if (!res.ok) {
    throw new Error(`Dataset list failed (HTTP ${res.status})`);
  }
  return (await res.json()) as DatasetListResponse;
}

export async function fetchDatasetFile(name: string): Promise<InputSpec> {
  const res = await fetch(`/api/dataset/${encodeURIComponent(name)}`);
  if (!res.ok) {
    const err = await safeReadError(res);
    throw new Error(err || `Failed to load ${name} (HTTP ${res.status})`);
  }
  return (await res.json()) as InputSpec;
}

export async function validateLayout(
  input: InputSpec,
  output: OutputSpec,
  signal?: AbortSignal
): Promise<ValidationReport> {
  const res = await fetch("/api/validate", {
    method: "POST",
    headers: STUDIO_HEADERS,
    body: JSON.stringify({ input, output }),
    signal,
  });
  if (!res.ok) {
    const err = await safeReadError(res);
    throw new Error(err || `Validation request failed (HTTP ${res.status})`);
  }
  return (await res.json()) as ValidationReport;
}

export interface SolveStreamHandlers {
  onHeartbeat?: (elapsedMs: number) => void;
  onProgress?: (progress: SolveProgress) => void;
  onComplete?: (outcome: SolveOutcome) => void;
  onErrorEvent?: (payload: { kind?: string; error: string; report?: ValidationReport }) => void;
}

export async function streamPostSse(
  url: string,
  body: unknown,
  onEvent: (eventName: string, dataText: string) => void,
  signal?: AbortSignal
): Promise<void> {
  const res = await fetch(url, {
    method: "POST",
    headers: STUDIO_HEADERS,
    body: JSON.stringify(body),
    signal,
  });

  if (!res.ok) {
    let message = `Request failed (HTTP ${res.status})`;
    let report: ValidationReport | undefined;
    try {
      const parsed = (await res.json()) as { error?: string; report?: ValidationReport };
      if (parsed.error) message = parsed.error;
      if (parsed.report) report = parsed.report;
    } catch {
      // ignore non-JSON body
    }
    throw new ApiConflictError(message, res.status, report);
  }

  if (!res.body) {
    throw new Error("Streaming response body unavailable");
  }

  const reader = res.body.getReader();
  const decoder = new TextDecoder("utf-8");
  let buffer = "";

  const processFrame = (frame: string) => {
    const lines = frame.split(/\r?\n/);
    let eventName = "message";
    const dataLines: string[] = [];
    for (const line of lines) {
      if (line.startsWith(":")) continue;
      if (line.startsWith("event:")) {
        eventName = line.slice(6).trim();
      } else if (line.startsWith("data:")) {
        dataLines.push(line.slice(5).trimStart());
      }
    }
    if (dataLines.length > 0) {
      onEvent(eventName, dataLines.join("\n"));
    }
  };

  while (true) {
    const { value, done } = await reader.read();
    if (done) break;
    buffer += decoder.decode(value, { stream: true });
    let match: RegExpExecArray | null;
    const sep = /\r?\n\r?\n/g;
    let lastIdx = 0;
    while ((match = sep.exec(buffer)) !== null) {
      const frame = buffer.slice(lastIdx, match.index);
      lastIdx = match.index + match[0].length;
      if (frame.trim().length > 0) {
        processFrame(frame);
      }
    }
    if (lastIdx > 0) {
      buffer = buffer.slice(lastIdx);
    }
  }
  if (buffer.trim().length > 0) {
    processFrame(buffer);
  }
}

export async function runSolveStream(
  input: InputSpec,
  config: SolverConfig,
  handlers: SolveStreamHandlers,
  signal?: AbortSignal
): Promise<void> {
  await streamPostSse(
    "/api/solve",
    { input, config },
    (eventName, dataText) => {
      try {
        const parsed = JSON.parse(dataText);
        if (eventName === "heartbeat") {
          handlers.onHeartbeat?.(parsed.elapsed_ms ?? 0);
        } else if (eventName === "progress") {
          handlers.onProgress?.(parsed as SolveProgress);
        } else if (eventName === "complete") {
          handlers.onComplete?.(parsed as SolveOutcome);
        } else if (eventName === "error") {
          handlers.onErrorEvent?.(parsed);
        }
      } catch {
        // ignore malformed frame
      }
    },
    signal
  );
}

export async function stopSolve(): Promise<void> {
  await fetch("/api/solve/stop", {
    method: "POST",
    headers: STUDIO_HEADERS,
    body: "{}",
  });
}

export interface BenchStreamHandlers {
  onProgress?: (payload: { index: number; total: number; record: BenchFileRecord }) => void;
  onComplete?: (summary: BenchSummary) => void;
}

export async function runBenchStream(
  req: BenchRequest,
  handlers: BenchStreamHandlers,
  signal?: AbortSignal
): Promise<void> {
  await streamPostSse(
    "/api/bench",
    req,
    (eventName, dataText) => {
      try {
        const parsed = JSON.parse(dataText);
        if (eventName === "progress") {
          handlers.onProgress?.(parsed);
        } else if (eventName === "complete") {
          handlers.onComplete?.(parsed as BenchSummary);
        }
      } catch {
        // ignore malformed frame
      }
    },
    signal
  );
}

export async function stopBench(): Promise<void> {
  await fetch("/api/bench/stop", {
    method: "POST",
    headers: STUDIO_HEADERS,
    body: "{}",
  });
}

export async function fetchBenchResult(name: string): Promise<OutputSpec | null> {
  const res = await fetch(`/api/bench/result/${encodeURIComponent(name)}`);
  if (res.status === 404) return null;
  if (!res.ok) {
    throw new Error(`Failed to fetch cached result for ${name} (HTTP ${res.status})`);
  }
  return (await res.json()) as OutputSpec;
}

export async function fetchBenchPreset(): Promise<BenchSummary | null> {
  const res = await fetch("/api/bench/preset");
  if (res.status === 404) return null;
  if (!res.ok) {
    throw new Error(`Failed to load preset benchmark (HTTP ${res.status})`);
  }
  return (await res.json()) as BenchSummary;
}

async function safeReadError(res: Response): Promise<string | null> {
  try {
    const j = (await res.json()) as { error?: string };
    return j.error ?? null;
  } catch {
    return null;
  }
}
