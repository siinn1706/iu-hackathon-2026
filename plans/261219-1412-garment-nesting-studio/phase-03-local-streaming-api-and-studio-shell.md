---
phase: 3
title: "Local Streaming HTTP/SSE Server & Web Auto-Solver Canvas"
status: completed
priority: P1
effort: "3h"
dependencies: [2]
---

# Phase 3: Local Streaming HTTP/SSE Server & Web Auto-Solver Canvas

## Goal

Connect `nesting-core` to a local Rust HTTP + Server-Sent Events (SSE) server (`nesting-server` on `127.0.0.1:3001`) and build the React + TypeScript + Vite + Tailwind CSS CAD Nesting Studio with live streaming Auto-Solver controls, un-mirrored `+Y`-up SVG vector rendering, and visual IEEE-754 checker diagnostics.

## Requirements

- **Functional Requirements**:
  <!-- Updated: Red Team Review - Standalone server Cargo.lock isolation, CSRF/Host/CORS hardening, ActiveJob job_id + Drop guard + Ctrl+C cancel, Axum 0.7 :name + 10 MB DefaultBodyLimit, spawn_blocking validate, and HTTP 422 / SSE error+heartbeat contracts -->
  - **Local Rust Server (`crates/nesting-server` — isolated standalone Cargo package)**:
    - Excluded from root `Cargo.toml` (`exclude = ["crates/nesting-server"]`, own `crates/nesting-server/Cargo.lock`, `license = "MIT"`, depending on `nesting-core = { path = "../nesting-core" }`) so root `Cargo.lock` for `nesting-core`/`nesting-cli` stays 100% network-free.
    - Bind deterministically to `127.0.0.1:3001` (loopback only), mount BOTH `axum::extract::DefaultBodyLimit::max(10 * 1024 * 1024)` AND `RequestBodyLimitLayer`, lock CORS strictly to `http://127.0.0.1:3001` & `http://localhost:5173` (never wildcard `*`), add `Host` header allowlist middleware (`127.0.0.1:<port>` / `localhost:<port>` blocking DNS rebinding), require custom header `X-Nesting-Studio: 1` (+ `Content-Type: application/json`) on all `POST` endpoints (blocking simple-CORS localhost CSRF), mount explicit JSON `404` fallback for unmatched `/api/*` paths, and serve SPA static assets from `web/dist` when built.
    - Single-active-job lifecycle manager (`ActiveJob { job_id: u64, kind, cancel: Arc<AtomicBool>, done: Arc<Notify> }`): starting a new job cancels and bounded-awaits prior job completion before spawning the next, clears `ActiveJob` only when `slot.job_id == my_job_id`, wraps every SSE stream in an RAII `Drop` guard flipping `cancel.store(true)` on tab close/disconnect, uses `try_send` (dropping superseded progress frames, never deadlocking solver on slow clients), and flips `cancel` inside the `Ctrl+C` graceful shutdown handler.
    - Endpoints:
      - `GET /api/health` -> `{"status": "ok", "version": "0.1.0", "dataset_available": bool, "dataset_count": usize}`.
      - `POST /api/validate` -> accepts `{ input: InputSpec, output: OutputSpec }` (capping `placements.len() <= 5_000` on HTTP), offloads `nesting-core::checker::validate_exact` onto `tokio::task::spawn_blocking` with concurrency semaphore & tight timeout, returns `ValidationReport` (including `n_max`, `placement_index_a/b`, `witness_a`, `witness_b`, `distance_mm`).
      - `POST /api/solve` -> accepts `{ input: InputSpec, config: SolverConfig }`, pre-validates `InputSpec` & `locked_placements` synchronously returning HTTP `422` JSON `{ error, report }` on lock/schema conflicts *before* starting SSE; otherwise streams `text/event-stream` (`event: heartbeat` `{ elapsed_ms }` every `250 ms`, `event: progress` throttled to `n` increase or `>= 500 ms` carrying `SolveProgress` + `ValidationReport`, `event: error` on uncompletable locked sets, and terminal `event: complete` with `OutputSpec` + `ValidationReport`).
      - `POST /api/solve/stop` -> signals `cancel.store(true)` on active solve job, causing solver to emit final `event: complete` with best valid layout found so far.
      - `GET /api/dataset` & `GET /api/dataset/:name` -> lists and loads training JSON files from `data/ITHackathon/train` with strict ASCII `set_XXXXXX.json` (14 chars, digits `4..10`) + canonical prefix path-traversal guard (zero `regex` crate needed).
  - **Frontend Auto-Solver & Vector Checker Studio (`web/`)**:
    - Load input via drag-and-drop / file picker (`input.json`), built-in sample fixture button, or dataset selector; import external `placements.json` for instant inspection; export valid `placements.json`.
    - Runtime budget presets (`Fast 5s`, `Balanced 30s`, `Max 115s`, plus custom seconds `1..115`), **Run Auto-Solver** & **Stop** buttons, and live telemetry cards (`Complete Sets n`, `Wasted Area WA mm²`, `Utilization %`, `Elapsed Time`, `Upper Bound n_max`).
    - **SVG CAD Viewport (`CadCanvas.tsx`)**:
      - Bijective coordinate mapping `x_svg = x_math`, `y_svg = W - y_math` so `(0, 0)` renders at bottom-left, `+X` right (`0..L`), `+Y` up (`0..W`), preserving true CCW polygon chirality on screen without mirroring or upside-down text.
      - Render sheet `[0, L] x [0, W]` with dynamic millimeter grid/rulers, distinct accessible per-`set_id` fill/stroke palette, piece ID labels, and true `<circle>` elements for circular pieces.
      - Smooth wheel-zoom around cursor, middle-click / space-drag pan, and "Fit Sheet" reset.
    - **Visual IEEE-754 Vector Checker (`ViolationList.tsx` + Canvas Overlays)**:
      - Highlight out-of-bounds pieces (pulsing red border + offending vertex dot), rigid-fit errors (`> 1e-6 mm` magenta outline), incomplete set warnings, and `< 1 mm` clearance violations (high-contrast red line connecting `witness_a` and `witness_b` + `0.xxx mm` callout pill; clicking any violation zooms canvas to it).
- **Non-Functional Invariants**:
  - Zero `node-gyp` native C++ compilation so `pnpm install` succeeds cleanly on Windows 11 + `node v26.7.0` without Visual Studio C++ build tools (Tailwind CSS v4 ships prebuilt Rust binaries via pnpm).
  - Zero external CDN fonts/scripts — 100% offline/airgapped UI rendering.

## Architecture & Data Flow

```text
React Studio (localhost:5173 dev / 127.0.0.1:3001 prod)
  │
  ├── POST /api/solve { input, config } (X-Nesting-Studio: 1; HTTP 422 on conflict; fetch ReadableStream SSE)
  │        │
  │        ▼
  │   nesting-server (Axum 0.7 @ 127.0.0.1:3001; isolated Cargo.lock)
  │   ├── Cancels & awaits previous ActiveJob (monotonic job_id + RAII SSE Drop guard)
  │   ├── Spawns blocking rayon solver -> bounded non-blocking try_send channel
  │   └── Streams SSE `heartbeat`, throttled `progress`, `error`, & final `complete`
  │        │
  │        ▼
  ├── Updates React state (bound to solveSessionId + inputDocId) in real time
  └── CadCanvas maps Math [x, y] ──► SVG [x, W - y] + renders witness overlays
```

## Files to Create / Modify

- Create: `crates/nesting-server/Cargo.toml` — Standalone package (`license = "MIT"`, excluded from root `Cargo.toml`), dependencies: `nesting-core = { path = "../nesting-core" }`, `axum = "0.7"`, `tokio` (`rt-multi-thread`, `macros`, `sync`, `signal`, `time`), `tower-http` (`cors`, `fs`, `limit`), `tokio-stream`, `serde`, `serde_json`; `[dev-dependencies]`: `tower = { version = "0.4", features = ["util"] }`, `http-body-util = "0.1"`.
- Create: `crates/nesting-server/src/state.rs` — `AppState`, monotonic `ActiveJob { job_id, kind, cancel, done }` lifecycle + RAII SSE `Drop` guard, `validate_semaphore`, canonical `set_XXXXXX.json` ASCII dataset path validator.
- Create: `crates/nesting-server/src/routes.rs` — Loopback `Host` & `X-Nesting-Studio: 1` CSRF middleware, `DefaultBodyLimit::max(10 * 1024 * 1024)`, `/api/health`, `/api/validate` (`spawn_blocking`), `/api/solve` (pre-flight HTTP `422` + SSE `heartbeat`/`progress`/`error`/`complete`), `/api/solve/stop`, `/api/dataset`, `/api/dataset/:name`, `/api/*` JSON `404` fallback + integration tests.
- Create: `crates/nesting-server/src/main.rs` — Loopback server bootstrap on `127.0.0.1:3001` (`NESTING_PORT` override for tests), static `web/dist` fallback, graceful `Ctrl+C` shutdown cancelling `ActiveJob`.
- Create: `web/package.json` — Scripts: `dev`, `build`, `test` (`vitest run`), `typecheck` (`tsc --noEmit`). Dependencies: `react`, `react-dom`, `lucide-react`; DevDependencies: `typescript`, `vite`, `@vitejs/plugin-react`, `tailwindcss`, `@tailwindcss/vite`, `vitest`, `@types/react`, `@types/react-dom`.
- Create: `web/tsconfig.json` (with `"resolveJsonModule": true`), `web/vite.config.ts` (port `5173`, `/api` proxy to `http://127.0.0.1:3001`), `web/index.html`.
- Create: `web/src/index.css`, `web/src/main.tsx`.
- Create: `web/src/types/nesting.ts` — TypeScript interfaces mirroring `InputSpec`, `OutputSpec`, `Placement`, `LockedPlacement`, `SolverConfig`, `ValidationReport` (`n_max`, `truncated`), `Violation` (`placement_index_a`, `placement_index_b`, `witness_a`, `witness_b`, `distance_mm`), `SolveProgress`.
- Create: `web/src/lib/coords.ts` — `mathToSvg`, `svgToMath`, `polygonToSvgPoints`, `computeFitViewport`, plus unit test `web/src/lib/coords.test.ts` proving orientation/chirality preservation without mirroring.
- Create: `web/src/lib/api.ts` — Typed client sending `X-Nesting-Studio: 1` on all `POST` calls for `/api/validate` (with `AbortController`), `/api/solve` (handling HTTP `422` + POST SSE `heartbeat`/`progress`/`error`/`complete` via `AbortController`), `/api/solve/stop`, `/api/dataset`, plus embedded sample JSON fixture for instant zero-click demo.
- Create: `web/src/components/CadCanvas.tsx` — High-precision SVG CAD canvas with zoom/pan, dynamic `L x W` rulers, set-colored polygons & circles, and violation witness callouts.
- Create: `web/src/components/SolverPanel.tsx` — Input/output file actions, budget presets (`5s` / `30s` / `115s`), live SSE telemetry dashboard, Start/Stop, Export `placements.json`.
- Create: `web/src/components/ViolationList.tsx` — IEEE-754 Vector Checker status panel (`ε = 1e-6 mm`, `g = 1.0 mm`) with click-to-focus diagnostics.
- Create: `web/src/App.tsx` — Main CAD Nesting Studio layout.

## Tasks & Steps

- [x] Create standalone `crates/nesting-server` (kept in root `Cargo.toml` `exclude = ["crates/nesting-server"]`); verify root `Cargo.lock` and `cargo tree -p nesting-cli` still have zero network dependencies.
- [x] Implement `state.rs` and `routes.rs` with monotonic `ActiveJob` + RAII SSE `Drop` guard + `Ctrl+C` cancel, `DefaultBodyLimit::max(10 * 1024 * 1024)`, loopback `Host` & `X-Nesting-Studio: 1` CSRF middleware, strict ASCII `set_XXXXXX.json` validator, `/api/validate` (`spawn_blocking`), `/api/solve` (pre-flight HTTP `422` + throttled SSE `heartbeat`/`progress`/`error`/`complete`), and `/api/*` JSON `404` fallback.
- [x] Add Rust integration tests in `crates/nesting-server/src/routes.rs` exercising `/api/health`, `/api/validate` (valid + `< 1 mm` violation witness), `/api/dataset/..%2FCargo.toml` (`400 Bad Request` traversal rejection), missing `X-Nesting-Studio` CSRF rejection (`403`), `/api/nonexistent` JSON `404`, and `/api/solve` SSE completion + `Drop`-guard cancellation.
- [x] Initialize `web/` with `pnpm`, Vite, React 19, TypeScript (`resolveJsonModule: true`), Tailwind CSS v4, `lucide-react`, and Vitest.
- [x] Implement `web/src/lib/coords.ts` and `coords.test.ts` verifying `svgToMath(mathToSvg(p, W), W) == p` and proving an asymmetric L-shaped CCW polygon retains its exact un-mirrored geometry when rendered and round-tripped.
- [x] Implement `web/src/lib/api.ts` sending `X-Nesting-Studio: 1` and using `fetch` `ReadableStream` SSE parsing (supporting arbitrary-size JSON `POST /api/solve` payloads + HTTP `422` & SSE `event: error`/`heartbeat` handling).
- [x] Build `CadCanvas.tsx`, `SolverPanel.tsx`, `ViolationList.tsx`, and `App.tsx` with clean technical CAD dark-slate styling, high-contrast status indicators, and instant `placements.json` download.

## Verification

Run in PowerShell (`pwsh`) from `F:\Nam\UIT\IU Hackathon 2026`:

```powershell
cargo test --workspace
cargo test --manifest-path crates/nesting-server/Cargo.toml
cargo tree -p nesting-cli
if (Select-String -Path Cargo.lock -Pattern 'name = "(tokio|hyper|axum|reqwest|mio|socket2)"') { throw "Network crate leaked into root Cargo.lock!" }
cd web
pnpm install
pnpm typecheck
pnpm test
pnpm build
cd ..
```

**Expected Pass Criteria**:
- `cargo test --workspace` and `cargo test --manifest-path crates/nesting-server/Cargo.toml` pass all core, CLI, route/SSE/CSRF/traversal tests (`exit 0`).
- `cargo tree -p nesting-cli` and root `Cargo.lock` contain zero network crates.
- `pnpm typecheck`, `pnpm test` (`coords.test.ts`), and `pnpm build` (`web/dist` bundle emitted) all exit `0` with zero TypeScript or Vite errors.

## Risk Assessment & Rollback

- **Load-Bearing Assumptions**:
  1. *Browser `EventSource` cannot send `POST` JSON bodies for custom uploaded `InputSpec`*: Resolved up front by implementing `POST /api/solve` consumption via standard `fetch()` `response.body.getReader()` + `\n\n` SSE frame parser in `web/src/lib/api.ts`, avoiding URL length limits completely.
  2. *Port `3001` or `5173` may be held by a stale dev server*: *Break signal*: `AddrInUse` on server startup. *Pre-decided response*: inspect via `netstat -ano | findstr :3001` on Windows and terminate only owned stale `nesting-server.exe` process before restarting; `routes.rs` tests use ephemeral in-process `tower::ServiceExt::oneshot` requiring zero open OS ports.
- **Rollback Strategy**: `nesting-server` and `web/` are strictly additive consumers of `nesting-core`; reverting `crates/nesting-server` and `web/` leaves the standalone `nesting-cli` and `nesting-core` solver 100% functional.
