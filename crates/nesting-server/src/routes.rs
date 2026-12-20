use std::convert::Infallible;
use std::net::Ipv6Addr;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{header, HeaderName, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use nesting_core::checker::{
    validate_exact, validate_exact_cancellable, validate_input_spec, validate_locked_cancellable,
};
use nesting_core::model::{
    safe_sheet_area, BenchFileRecord, BenchSummary, BudgetPreset, InputSpec, OutputSpec,
    PieceShape, SolveError, SolverConfig, ValidationReport,
};
use nesting_core::solver::solve_with_callback;
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, watch, OwnedSemaphorePermit};
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::Stream;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::{ServeDir, ServeFile};

use crate::state::{is_valid_dataset_filename, AppState};

const MAX_BODY_BYTES: usize = 10 * 1024 * 1024;
const MAX_HTTP_VALIDATE_PLACEMENTS: usize = 5_000;
const DEFAULT_PORT: u16 = 3001;
const DEV_SERVER_PORT: u16 = 5173;
/// How long a request may wait for one of the bounded validation slots.
const VALIDATE_PERMIT_WAIT: Duration = Duration::from_secs(2);
/// Wall-clock cap on one exact validation before it is cancelled.
const VALIDATE_TIMEOUT: Duration = Duration::from_secs(5);
/// Grace period for delivering the terminal SSE frame to a slow (e.g. throttled) client.
const TERMINAL_FLUSH_TIMEOUT: Duration = Duration::from_secs(15);
/// Extra wait for the solver permit after the previous job was cancelled (and already awaited
/// for up to 5 s); a run still holding it past this is wedged, and the new request is refused.
const SOLVER_PERMIT_WAIT: Duration = Duration::from_secs(2);
const BENCH_WALL_LIMIT: Duration = Duration::from_secs(360);
const SOLVE_CHANNEL_CAPACITY: usize = 32;
const BENCH_CHANNEL_CAPACITY: usize = 64;
const LOOPBACK_ORIGIN_HOSTS: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];

struct SseCancelOnDrop {
    inner: ReceiverStream<Result<Event, Infallible>>,
    cancel: Arc<AtomicBool>,
}

impl Stream for SseCancelOnDrop {
    type Item = Result<Event, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.inner).poll_next(cx)
    }
}

impl Drop for SseCancelOnDrop {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    version: &'static str,
    dataset_available: bool,
    dataset_count: usize,
}

#[derive(Deserialize)]
struct ValidateRequest {
    input: InputSpec,
    output: OutputSpec,
}

#[derive(Deserialize)]
struct SolveRequest {
    input: InputSpec,
    #[serde(default)]
    config: SolverConfig,
}

#[derive(Deserialize)]
struct BenchRequest {
    #[serde(default = "default_bench_stride")]
    stride: usize,
    #[serde(default = "default_bench_limit")]
    limit: usize,
    #[serde(default = "default_bench_timeout_ms")]
    timeout_ms: u64,
    #[serde(default = "default_bench_seed")]
    seed: u64,
}

#[derive(Deserialize)]
struct BenchResultQuery {
    job_id: Option<u64>,
}

fn default_bench_stride() -> usize {
    20
}
fn default_bench_limit() -> usize {
    50
}
fn default_bench_timeout_ms() -> u64 {
    500
}
fn default_bench_seed() -> u64 {
    42
}

#[derive(Serialize)]
struct ErrorPayload {
    error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    report: Option<ValidationReport>,
}

#[derive(Serialize)]
struct StopResponse {
    stopped: bool,
}

#[derive(Serialize)]
struct DatasetListResponse {
    available: bool,
    count: usize,
    files: Vec<String>,
}

fn json_error(status: StatusCode, msg: impl Into<String>) -> Response {
    (
        status,
        Json(ErrorPayload {
            error: msg.into(),
            report: None,
        }),
    )
        .into_response()
}

/// SSE `error` frame with a machine-readable `kind`.
fn sse_error_event(kind: &str, msg: impl Into<String>, report: Option<&ValidationReport>) -> Event {
    let mut data = serde_json::json!({ "kind": kind, "error": msg.into() });
    if let Some(rep) = report {
        data["report"] = serde_json::to_value(rep).unwrap_or(serde_json::Value::Null);
    }
    Event::default().event("error").data(data.to_string())
}

/// Ports the `Host` guard and CORS policy accept: the bound port, plus the Vite
/// dev-server port only in dev mode.
#[derive(Clone)]
struct HostPolicy {
    allowed_ports: Arc<[u16]>,
}

impl HostPolicy {
    fn new(port: u16, dev_cors: bool) -> Self {
        let mut ports = vec![port];
        if dev_cors && port != DEV_SERVER_PORT {
            ports.push(DEV_SERVER_PORT);
        }
        Self {
            allowed_ports: ports.into(),
        }
    }

    fn allows_port(&self, port: u16) -> bool {
        self.allowed_ports.contains(&port)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LoopbackHost {
    Ipv4,
    Localhost,
    Ipv6,
}

/// Parse a `host[:port]` authority, accepting only the loopback names
/// `127.0.0.1`, `localhost` and `[::1]`. Userinfo (`@`), whitespace, control
/// characters, path/query delimiters and trailing garbage after `]` are rejected.
fn parse_loopback_authority(raw: &str) -> Option<(LoopbackHost, Option<u16>)> {
    if raw.is_empty()
        || !raw.is_ascii()
        || raw.bytes().any(|b| {
            b.is_ascii_whitespace()
                || b.is_ascii_control()
                || matches!(b, b'@' | b'/' | b'\\' | b'?' | b'#' | b'%')
        })
    {
        return None;
    }
    let (host, port_str) = if let Some(rest) = raw.strip_prefix('[') {
        let (inside, after) = rest.split_once(']')?;
        let ip: Ipv6Addr = inside.parse().ok()?;
        if ip != Ipv6Addr::LOCALHOST {
            return None;
        }
        let port_str = if after.is_empty() {
            None
        } else {
            Some(after.strip_prefix(':')?)
        };
        (LoopbackHost::Ipv6, port_str)
    } else {
        let (name, port_str) = match raw.split_once(':') {
            Some((name, port)) => (name, Some(port)),
            None => (raw, None),
        };
        let host = if name == "127.0.0.1" {
            LoopbackHost::Ipv4
        } else if name.eq_ignore_ascii_case("localhost") {
            LoopbackHost::Localhost
        } else {
            return None;
        };
        (host, port_str)
    };
    let port = match port_str {
        None => None,
        Some(p) => {
            if p.is_empty() || p.len() > 5 || !p.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let n: u16 = p.parse().ok()?;
            if n == 0 {
                return None;
            }
            Some(n)
        }
    };
    Some((host, port))
}

/// Fail-closed DNS-rebinding guard: exactly one loopback `Host` (or a loopback
/// absolute-form authority), consistent with each other, on an allowed port.
async fn host_allowlist_middleware(
    State(policy): State<HostPolicy>,
    req: Request,
    next: Next,
) -> Response {
    let mut host_values = req.headers().get_all(header::HOST).iter();
    let host_value = host_values.next();
    if host_values.next().is_some() {
        return json_error(StatusCode::BAD_REQUEST, "Multiple Host headers are not allowed");
    }

    let from_host = match host_value {
        None => None,
        Some(v) => {
            let Ok(s) = v.to_str() else {
                return json_error(StatusCode::FORBIDDEN, "Invalid Host header");
            };
            match parse_loopback_authority(s) {
                Some(parsed) => Some(parsed),
                None => {
                    return json_error(
                        StatusCode::FORBIDDEN,
                        format!("Host '{s}' is not allowed; loopback only"),
                    )
                }
            }
        }
    };
    let from_uri = match req.uri().authority() {
        None => None,
        Some(a) => match parse_loopback_authority(a.as_str()) {
            Some(parsed) => Some(parsed),
            None => {
                return json_error(
                    StatusCode::FORBIDDEN,
                    "Request authority is not allowed; loopback only",
                )
            }
        },
    };

    let (_, port) = match (from_host, from_uri) {
        (None, None) => {
            return json_error(StatusCode::FORBIDDEN, "Missing Host header; loopback only")
        }
        (Some(h), Some(a)) if h != a => {
            return json_error(
                StatusCode::FORBIDDEN,
                "Host header conflicts with request authority",
            )
        }
        (Some(h), _) | (None, Some(h)) => h,
    };
    // A portless authority means the scheme default (80 for http).
    if !policy.allows_port(port.unwrap_or(80)) {
        return json_error(StatusCode::FORBIDDEN, "Host port does not match the server port");
    }
    next.run(req).await
}

async fn csrf_header_middleware(req: Request, next: Next) -> Response {
    if req.method() == Method::POST {
        let ok = req
            .headers()
            .get("x-nesting-studio")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.trim() == "1");
        if !ok {
            return json_error(
                StatusCode::FORBIDDEN,
                "Missing or invalid X-Nesting-Studio: 1 header",
            );
        }
    }
    next.run(req).await
}

async fn api_health(State(state): State<Arc<AppState>>) -> Json<HealthResponse> {
    let st = Arc::clone(&state);
    let (dataset_available, dataset_count) = tokio::task::spawn_blocking(move || st.count_dataset_files())
        .await
        .unwrap_or((false, 0));
    Json(HealthResponse {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        dataset_available,
        dataset_count,
    })
}

async fn api_validate(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ValidateRequest>,
) -> Response {
    if payload.output.placements.len() > MAX_HTTP_VALIDATE_PLACEMENTS {
        return json_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!(
                "placements count {} exceeds HTTP limit {}",
                payload.output.placements.len(),
                MAX_HTTP_VALIDATE_PLACEMENTS
            ),
        );
    }

    let Ok(Ok(permit)) = tokio::time::timeout(
        VALIDATE_PERMIT_WAIT,
        state.validate_semaphore.clone().acquire_owned(),
    )
    .await
    else {
        return json_error(StatusCode::SERVICE_UNAVAILABLE, "validation busy");
    };

    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_task = Arc::clone(&cancel);
    // The permit moves into the blocking closure so the slot stays occupied until
    // the validation thread actually exits, even after an HTTP timeout.
    let task = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        validate_exact_cancellable(&payload.input, &payload.output, Some(&cancel_task))
    });

    match tokio::time::timeout(VALIDATE_TIMEOUT, task).await {
        Ok(Ok(report)) => (StatusCode::OK, Json(report)).into_response(),
        Ok(Err(e)) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("validate task error: {e}"),
        ),
        Err(_) => {
            cancel.store(true, Ordering::Relaxed);
            json_error(StatusCode::GATEWAY_TIMEOUT, "validation timed out")
        }
    }
}

enum LockCheck {
    Valid,
    Conflict(ValidationReport),
}

async fn api_solve(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<SolveRequest>,
) -> Response {
    // Synchronous pre-flight validation BEFORE upgrading to SSE
    if let Err(msg) = validate_input_spec(&payload.input) {
        return json_error(StatusCode::BAD_REQUEST, msg);
    }
    let locked_count = payload.config.locked_placements.len();
    if locked_count > MAX_HTTP_VALIDATE_PLACEMENTS {
        return json_error(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!(
                "locked placements count {locked_count} exceeds HTTP limit {MAX_HTTP_VALIDATE_PLACEMENTS}"
            ),
        );
    }

    let SolveRequest { input, config } = payload;
    let (input, config) = if locked_count == 0 {
        (input, config)
    } else {
        let Ok(Ok(permit)) = tokio::time::timeout(
            VALIDATE_PERMIT_WAIT,
            state.validate_semaphore.clone().acquire_owned(),
        )
        .await
        else {
            return json_error(StatusCode::SERVICE_UNAVAILABLE, "validation busy");
        };
        let cancel_check = Arc::new(AtomicBool::new(false));
        let cancel_task = Arc::clone(&cancel_check);
        let task = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let report =
                validate_locked_cancellable(&input, &config.locked_placements, Some(&cancel_task));
            let check = if report.valid {
                LockCheck::Valid
            } else {
                LockCheck::Conflict(report)
            };
            (input, config, check)
        });
        match tokio::time::timeout(VALIDATE_TIMEOUT, task).await {
            Ok(Ok((input, config, LockCheck::Valid))) => (input, config),
            Ok(Ok((_, _, LockCheck::Conflict(report)))) => {
                return (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    Json(ErrorPayload {
                        error: "Locked placements contain geometric or cardinality conflicts"
                            .to_string(),
                        report: Some(report),
                    }),
                )
                    .into_response();
            }
            Ok(Err(e)) => {
                return json_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("locked placement validation task error: {e}"),
                )
            }
            Err(_) => {
                cancel_check.store(true, Ordering::Relaxed);
                return json_error(
                    StatusCode::GATEWAY_TIMEOUT,
                    "locked placement validation timed out",
                );
            }
        }
    };

    let (job_id, cancel, done_tx) = state.start_new_job("solve").await;
    let (permit, done_tx) = match acquire_solver_permit(&state, job_id, done_tx).await {
        Ok(acquired) => acquired,
        Err(resp) => return resp,
    };
    let (tx, rx) = mpsc::channel::<Result<Event, Infallible>>(SOLVE_CHANNEL_CAPACITY);

    // Heartbeat task every 250ms while solver runs
    let hb_tx = tx.clone();
    let hb_cancel = Arc::clone(&cancel);
    let started_at = Instant::now();
    let hb_handle = tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_millis(250));
        ticker.tick().await;
        loop {
            ticker.tick().await;
            if hb_cancel.load(Ordering::Relaxed) || hb_tx.is_closed() {
                break;
            }
            let data = serde_json::json!({ "elapsed_ms": started_at.elapsed().as_millis() as u64 })
                .to_string();
            let ev = Event::default().event("heartbeat").data(data);
            if hb_tx.try_send(Ok(ev)).is_err() {
                // Non-blocking drop when channel full or closed
                if hb_tx.is_closed() {
                    break;
                }
            }
        }
    });

    let state_clone = Arc::clone(&state);
    let cancel_worker = Arc::clone(&cancel);
    let tx_worker = tx;

    tokio::spawn(async move {
        let cancel_inner = Arc::clone(&cancel_worker);
        let tx_prog = tx_worker.clone();

        let solve_res = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let mut last_emit = Instant::now() - Duration::from_secs(10);
            let mut last_sets: u32 = 0;

            solve_with_callback(&input, &config, Some(&cancel_inner), |progress| {
                let now = Instant::now();
                let sets_improved = progress.complete_sets > last_sets;
                if sets_improved || now.duration_since(last_emit) >= Duration::from_millis(500) {
                    last_emit = now;
                    last_sets = progress.complete_sets;
                    if let Ok(json) = serde_json::to_string(&progress) {
                        let ev = Event::default().event("progress").data(json);
                        // Non-blocking try_send so slow clients never stall rayon solver
                        let _ = tx_prog.try_send(Ok(ev));
                    }
                }
            })
        })
        .await;

        hb_handle.abort();

        let terminal = match solve_res {
            Ok(Ok(outcome)) => match serde_json::to_string(&outcome) {
                Ok(json) => Event::default().event("complete").data(json),
                Err(e) => sse_error_event(
                    "SerializationError",
                    format!("failed to serialize solve outcome: {e}"),
                    None,
                ),
            },
            Ok(Err(SolveError::UncompletableLockedSets(msg))) => {
                sse_error_event("UncompletableLockedSets", msg, None)
            }
            Ok(Err(SolveError::InvalidLockedPlacements(report))) => sse_error_event(
                "InvalidLockedPlacements",
                "Locked placements invalid",
                Some(&report),
            ),
            Ok(Err(SolveError::InvalidInput(msg))) => sse_error_event("InvalidInput", msg, None),
            Err(join_err) => sse_error_event(
                "InternalError",
                format!("solver join error: {join_err}"),
                None,
            ),
        };

        // Release the job slot first so a stalled client can never wedge the
        // server, then give the client a bounded window to receive the result.
        state_clone.finish_job(job_id, done_tx).await;
        let _ = tokio::time::timeout(TERMINAL_FLUSH_TIMEOUT, tx_worker.send(Ok(terminal))).await;
    });

    let stream = SseCancelOnDrop {
        inner: ReceiverStream::new(rx),
        cancel,
    };
    Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(10)))
        .into_response()
}

/// Takes the solver permit for a freshly started job, or releases the job slot and returns the
/// 503 response when the previous run never let go of it.
async fn acquire_solver_permit(
    state: &AppState,
    job_id: u64,
    done_tx: watch::Sender<bool>,
) -> Result<(OwnedSemaphorePermit, watch::Sender<bool>), Response> {
    match tokio::time::timeout(SOLVER_PERMIT_WAIT, state.solver_permit.clone().acquire_owned()).await {
        Ok(Ok(permit)) => Ok((permit, done_tx)),
        _ => {
            state.finish_job(job_id, done_tx).await;
            Err(json_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "solver busy: the previous run is still stopping, retry shortly",
            ))
        }
    }
}

async fn api_solve_stop(State(state): State<Arc<AppState>>) -> Json<StopResponse> {
    let stopped = state.stop_active_job(Some("solve")).await;
    Json(StopResponse { stopped })
}

async fn api_dataset_list(State(state): State<Arc<AppState>>) -> Json<DatasetListResponse> {
    let st = Arc::clone(&state);
    let files = tokio::task::spawn_blocking(move || st.list_dataset_files())
        .await
        .unwrap_or_default();
    let count = files.len();
    Json(DatasetListResponse {
        available: count > 0,
        count,
        files,
    })
}

async fn api_dataset_get(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
) -> Response {
    let st = Arc::clone(&state);
    let loaded = tokio::task::spawn_blocking(move || -> Result<InputSpec, (StatusCode, String)> {
        let path = st.resolve_dataset_file(&name).map_err(|msg| {
            let status = if msg.contains("not found") {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::BAD_REQUEST
            };
            (status, msg.to_string())
        })?;
        let text = std::fs::read_to_string(&path)
            .map_err(|e| (StatusCode::NOT_FOUND, format!("read failed: {e}")))?;
        serde_json::from_str(&text).map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("corrupt dataset file: {e}"),
            )
        })
    })
    .await;
    match loaded {
        Ok(Ok(spec)) => (StatusCode::OK, Json(spec)).into_response(),
        Ok(Err((status, msg))) => json_error(status, msg),
        Err(e) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("dataset task error: {e}"),
        ),
    }
}

async fn api_not_found() -> Response {
    json_error(StatusCode::NOT_FOUND, "API endpoint not found")
}

/// Piece statistics of an input that are reported even when solving fails.
#[derive(Default, Clone, Copy)]
struct PieceStats {
    piece_types: usize,
    pieces_per_set: u32,
    max_vertices: usize,
}

impl PieceStats {
    fn of(spec: &InputSpec) -> Self {
        Self {
            piece_types: spec.pieces.len(),
            pieces_per_set: spec
                .pieces
                .iter()
                .fold(0u32, |acc, p| acc.saturating_add(p.quantity)),
            max_vertices: spec
                .pieces
                .iter()
                .map(|p| match &p.shape {
                    PieceShape::Polygon { vertices } => vertices.len(),
                    PieceShape::Circle { .. } => 0,
                })
                .max()
                .unwrap_or(0),
        }
    }
}

struct BenchFileOutcome {
    record: BenchFileRecord,
    /// Compact 12-decimal output JSON to cache for "Open in CAD".
    serialized: Option<String>,
    /// Why the file could not be benchmarked, if it failed before validation.
    error: Option<String>,
}

fn elapsed_ms(since: Instant) -> u64 {
    u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn failed_bench_file(
    file_name: &str,
    stats: PieceStats,
    sheet_area_mm2: f64,
    started: Instant,
    error: String,
) -> BenchFileOutcome {
    BenchFileOutcome {
        record: BenchFileRecord {
            file_name: file_name.to_string(),
            piece_types: stats.piece_types,
            pieces_per_set: stats.pieces_per_set,
            max_vertices: stats.max_vertices,
            set_area_mm2: 0.0,
            n_max: 0,
            complete_sets: 0,
            wasted_area_mm2: sheet_area_mm2,
            utilization_pct: 0.0,
            elapsed_ms: elapsed_ms(started),
            valid: false,
        },
        serialized: None,
        error: Some(error),
    }
}

/// Solve one dataset file and gate it through the 12-decimal JSON round trip
/// plus exact validation. Every failure yields a finite `valid: false` record.
fn bench_one_file(
    state: &AppState,
    file_name: &str,
    cfg: &SolverConfig,
    cancel: &AtomicBool,
) -> BenchFileOutcome {
    let started = Instant::now();
    let loaded = state
        .resolve_dataset_file(file_name)
        .map_err(str::to_string)
        .and_then(|path| {
            std::fs::read_to_string(&path).map_err(|e| format!("read failed: {e}"))
        })
        .and_then(|text| {
            serde_json::from_str::<InputSpec>(&text).map_err(|e| format!("parse failed: {e}"))
        });
    let spec = match loaded {
        Ok(s) => s,
        Err(e) => return failed_bench_file(file_name, PieceStats::default(), 0.0, started, e),
    };
    let stats = PieceStats::of(&spec);
    let sheet_area_mm2 = safe_sheet_area(spec.l, spec.w);

    let outcome = match solve_with_callback(&spec, cfg, Some(cancel), |_| {}) {
        Ok(o) => o,
        Err(e) => {
            return failed_bench_file(
                file_name,
                stats,
                sheet_area_mm2,
                started,
                format!("solve failed: {e}"),
            )
        }
    };
    let serialized = match serde_json::to_string(&outcome.output) {
        Ok(s) => s,
        Err(e) => {
            return failed_bench_file(
                file_name,
                stats,
                sheet_area_mm2,
                started,
                format!("output serialization failed: {e}"),
            )
        }
    };
    let report = match serde_json::from_str::<OutputSpec>(&serialized) {
        Ok(parsed) => validate_exact(&spec, &parsed),
        Err(e) => {
            return failed_bench_file(
                file_name,
                stats,
                sheet_area_mm2,
                started,
                format!("output round-trip parse failed: {e}"),
            )
        }
    };
    BenchFileOutcome {
        record: BenchFileRecord {
            file_name: file_name.to_string(),
            piece_types: stats.piece_types,
            pieces_per_set: stats.pieces_per_set,
            max_vertices: stats.max_vertices,
            set_area_mm2: report.set_area_mm2,
            n_max: report.n_max,
            complete_sets: report.complete_sets,
            wasted_area_mm2: report.wasted_area_mm2,
            utilization_pct: report.utilization_pct,
            elapsed_ms: outcome.elapsed_ms,
            valid: report.valid,
        },
        serialized: Some(serialized),
        error: None,
    }
}

/// Blocking benchmark sweep. Progress frames are best-effort (`try_send`) so a
/// slow client never stalls the solver; the summary is returned to the caller,
/// which owns delivery of the terminal frame.
fn run_bench_sweep(
    state: &AppState,
    job_id: u64,
    files: &[String],
    seed: u64,
    timeout_ms: u64,
    cancel: &AtomicBool,
    progress_tx: &mpsc::Sender<Result<Event, Infallible>>,
) -> BenchSummary {
    let wall_deadline = Instant::now() + BENCH_WALL_LIMIT;
    // Registered before pruning so a newer sweep never deletes this job's cache
    // while this worker is still writing it.
    let _running = state.register_running_bench(job_id);
    let mut cache = match state.prepare_bench_cache(job_id) {
        Ok(writer) => Some(writer),
        Err(e) => {
            eprintln!(
                "bench cache unavailable at '{}': {e}; results will not be cached",
                state.bench_cache_root.display()
            );
            None
        }
    };
    let cfg = SolverConfig {
        preset: BudgetPreset::Custom,
        timeout_ms: Some(timeout_ms),
        seed,
        early_stop: true,
        locked_placements: Vec::new(),
    };
    let total = files.len();
    let mut records = Vec::with_capacity(total);
    let mut quota_reported = false;

    for (idx, file_name) in files.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) || Instant::now() >= wall_deadline {
            break;
        }
        let outcome = bench_one_file(state, file_name, &cfg, cancel);

        if let (Some(writer), Some(json)) = (cache.as_mut(), outcome.serialized.as_ref()) {
            match writer.store(file_name, json.as_bytes()) {
                Ok(true) => {}
                Ok(false) => {
                    if !quota_reported {
                        quota_reported = true;
                        eprintln!("bench cache quota reached; later results are not cached");
                    }
                }
                Err(e) => eprintln!("failed to cache bench result {file_name}: {e}"),
            }
        }

        let mut payload = serde_json::json!({
            "index": idx + 1,
            "total": total,
            "job_id": job_id,
        });
        match serde_json::to_value(&outcome.record) {
            Ok(record) => payload["record"] = record,
            Err(e) => {
                payload["error"] = format!("record serialization failed: {e}").into();
            }
        }
        if let Some(err) = &outcome.error {
            payload["error"] = err.as_str().into();
        }
        let _ = progress_tx.try_send(Ok(Event::default().event("progress").data(payload.to_string())));
        records.push(outcome.record);
    }

    let mut summary = BenchSummary::from_records(records, seed, timeout_ms);
    summary.job_id = Some(job_id);
    summary
}

async fn api_bench(
    State(state): State<Arc<AppState>>,
    Json(req): Json<BenchRequest>,
) -> Response {
    if req.stride < 1 {
        return json_error(StatusCode::BAD_REQUEST, "stride must be >= 1");
    }
    if req.limit < 1 || req.limit > 1000 {
        return json_error(StatusCode::BAD_REQUEST, "limit must be in [1, 1000]");
    }
    if req.timeout_ms < 200 || req.timeout_ms > 5000 {
        return json_error(
            StatusCode::BAD_REQUEST,
            "timeout_ms must be in [200, 5000] for interactive HTTP bench",
        );
    }

    let st = Arc::clone(&state);
    let all_files = match tokio::task::spawn_blocking(move || st.list_dataset_files()).await {
        Ok(files) => files,
        Err(e) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("dataset listing task error: {e}"),
            )
        }
    };
    if all_files.is_empty() {
        return json_error(
            StatusCode::NOT_FOUND,
            "Official dataset not available in dataset_dir",
        );
    }
    let mut selected: Vec<String> = all_files.into_iter().step_by(req.stride).collect();
    selected.truncate(req.limit);

    let (job_id, cancel, done_tx) = state.start_new_job("bench").await;
    let (permit, done_tx) = match acquire_solver_permit(&state, job_id, done_tx).await {
        Ok(acquired) => acquired,
        Err(resp) => return resp,
    };
    state.last_bench_job_id.store(job_id, Ordering::SeqCst);
    let (tx, rx) = mpsc::channel::<Result<Event, Infallible>>(BENCH_CHANNEL_CAPACITY);

    let state_clone = Arc::clone(&state);
    let cancel_worker = Arc::clone(&cancel);
    let seed = req.seed;
    let timeout_ms = req.timeout_ms;

    tokio::spawn(async move {
        let state_sweep = Arc::clone(&state_clone);
        let progress_tx = tx.clone();
        let sweep = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            run_bench_sweep(
                &state_sweep,
                job_id,
                &selected,
                seed,
                timeout_ms,
                &cancel_worker,
                &progress_tx,
            )
        })
        .await;

        let terminal = match sweep {
            Ok(summary) => {
                state_clone
                    .last_completed_bench_job_id
                    .store(job_id, Ordering::SeqCst);
                match serde_json::to_string(&summary) {
                    Ok(json) => Event::default().event("complete").data(json),
                    Err(e) => sse_error_event(
                        "SerializationError",
                        format!("failed to serialize bench summary: {e}"),
                        None,
                    ),
                }
            }
            Err(join_err) => sse_error_event(
                "InternalError",
                format!("bench worker error: {join_err}"),
                None,
            ),
        };

        // Release the job slot first so a stalled client can never wedge the
        // server, then give the client a bounded window to receive the result.
        state_clone.finish_job(job_id, done_tx).await;
        let _ = tokio::time::timeout(TERMINAL_FLUSH_TIMEOUT, tx.send(Ok(terminal))).await;
    });

    let stream = SseCancelOnDrop {
        inner: ReceiverStream::new(rx),
        cancel,
    };
    Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(10)))
        .into_response()
}

async fn api_bench_stop(State(state): State<Arc<AppState>>) -> Json<StopResponse> {
    let stopped = state.stop_active_job(Some("bench")).await;
    Json(StopResponse { stopped })
}

async fn api_bench_result(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Query(query): Query<BenchResultQuery>,
) -> Response {
    if !is_valid_dataset_filename(&name) {
        return json_error(StatusCode::BAD_REQUEST, "invalid dataset filename");
    }
    let job_id = match query.job_id {
        Some(0) => return json_error(StatusCode::BAD_REQUEST, "job_id must be >= 1"),
        Some(id) => id,
        None => match state.last_bench_job_id.load(Ordering::SeqCst) {
            0 => return json_error(StatusCode::NOT_FOUND, "no cached benchmark run available"),
            id => id,
        },
    };
    let st = Arc::clone(&state);
    let loaded = tokio::task::spawn_blocking(move || -> Result<OutputSpec, (StatusCode, String)> {
        let path = st
            .resolve_bench_cache_file(job_id, &name)
            .map_err(|msg| (StatusCode::NOT_FOUND, msg.to_string()))?;
        let text = std::fs::read_to_string(&path)
            .map_err(|_| (StatusCode::NOT_FOUND, "cached result not found".to_string()))?;
        serde_json::from_str(&text).map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("corrupt cached result: {e}"),
            )
        })
    })
    .await;
    match loaded {
        Ok(Ok(output)) => (StatusCode::OK, Json(output)).into_response(),
        Ok(Err((status, msg))) => json_error(status, msg),
        Err(e) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("cache task error: {e}"),
        ),
    }
}

async fn api_bench_preset(State(state): State<Arc<AppState>>) -> Response {
    let text = match tokio::fs::read_to_string(&state.preset_bench_path).await {
        Ok(t) => t,
        Err(_) => {
            return json_error(
                StatusCode::NOT_FOUND,
                "Preset docs/bench-1000.json not generated yet",
            )
        }
    };
    let summary: BenchSummary = match serde_json::from_str(&text) {
        Ok(s) => s,
        Err(e) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("invalid preset bench JSON: {e}"),
            )
        }
    };
    (StatusCode::OK, Json(summary)).into_response()
}

fn dev_cors_requested(env_value: Option<&str>, web_dist_exists: bool) -> bool {
    env_value == Some("1") || !web_dist_exists
}

/// Dev mode (Vite on `:5173`) is enabled by `NESTING_DEV_CORS=1` or when no built
/// SPA is available to serve; production single-binary mode never trusts `:5173`.
pub fn dev_cors_enabled(state: &AppState) -> bool {
    dev_cors_requested(
        std::env::var("NESTING_DEV_CORS").ok().as_deref(),
        state.web_dist_dir.exists(),
    )
}

fn cors_layer(policy: &HostPolicy) -> CorsLayer {
    let mut origins: Vec<String> = Vec::new();
    for &port in policy.allowed_ports.iter() {
        for host in LOOPBACK_ORIGIN_HOSTS {
            origins.push(format!("http://{host}:{port}"));
            if port == 80 {
                origins.push(format!("http://{host}"));
            }
        }
    }
    let origins: Arc<[String]> = origins.into();
    CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(move |origin, _parts| {
            origin
                .to_str()
                .is_ok_and(|o| origins.iter().any(|allowed| allowed == o))
        }))
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([
            header::CONTENT_TYPE,
            HeaderName::from_static("x-nesting-studio"),
        ])
}

/// Router for the default port `3001`; the binary uses [`build_router_with_port`].
#[cfg_attr(not(test), allow(dead_code))]
pub fn build_router(state: Arc<AppState>) -> Router {
    build_router_with_port(state, DEFAULT_PORT)
}

/// Router whose `Host` guard and CORS policy are bound to the listening `port`.
pub fn build_router_with_port(state: Arc<AppState>, port: u16) -> Router {
    let dev_cors = dev_cors_enabled(&state);
    build_router_with_policy(state, HostPolicy::new(port, dev_cors))
}

fn build_router_with_policy(state: Arc<AppState>, policy: HostPolicy) -> Router {
    let cors = cors_layer(&policy);

    let api_router = Router::new()
        .route("/health", get(api_health))
        .route("/validate", post(api_validate))
        .route("/solve", post(api_solve))
        .route("/solve/stop", post(api_solve_stop))
        .route("/bench", post(api_bench))
        .route("/bench/stop", post(api_bench_stop))
        .route("/bench/result/:name", get(api_bench_result))
        .route("/bench/preset", get(api_bench_preset))
        .route("/dataset", get(api_dataset_list))
        .route("/dataset/:name", get(api_dataset_get))
        .fallback(api_not_found)
        .layer(middleware::from_fn(csrf_header_middleware));

    let mut app = Router::new()
        .nest("/api", api_router)
        .with_state(Arc::clone(&state));

    if state.web_dist_dir.exists() {
        let index_file = state.web_dist_dir.join("index.html");
        let serve_dir = ServeDir::new(&state.web_dist_dir)
            .not_found_service(ServeFile::new(index_file));
        app = app.fallback_service(serve_dir);
    }

    app.layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(RequestBodyLimitLayer::new(MAX_BODY_BYTES))
        .layer(cors)
        .layer(middleware::from_fn_with_state(policy, host_allowlist_middleware))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use http_body_util::BodyExt;
    use nesting_core::model::{BudgetPreset, PieceDef, PieceShape, Placement, PlacementShape};
    use tower::ServiceExt;

    fn test_state() -> Arc<AppState> {
        AppState::discover()
    }

    fn simple_input() -> InputSpec {
        InputSpec {
            l: 300.0,
            w: 150.0,
            forbidden_zones: Vec::new(),
            pieces: vec![
                PieceDef {
                    id: "R1".into(),
                    quantity: 1,
                    allowed_angles_deg: None,
                    shape: PieceShape::Polygon {
                        vertices: vec![[0.0, 0.0], [50.0, 0.0], [50.0, 40.0], [0.0, 40.0]],
                    },
                },
                PieceDef {
                    id: "C1".into(),
                    quantity: 1,
                    allowed_angles_deg: None,
                    shape: PieceShape::Circle { radius: 20.0 },
                },
            ],
        }
    }

    #[tokio::test]
    async fn test_health_and_api_404_and_host_guard() {
        let app = build_router(test_state());

        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .header("host", "127.0.0.1:3001")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let val: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(val["status"], "ok");

        // Unmatched /api/* returns JSON 404 (not SPA HTML)
        let resp_404 = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/nonexistent")
                    .header("host", "127.0.0.1:3001")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_404.status(), StatusCode::NOT_FOUND);
        let bytes_404 = resp_404.into_body().collect().await.unwrap().to_bytes();
        let val_404: serde_json::Value = serde_json::from_slice(&bytes_404).unwrap();
        assert!(val_404["error"].as_str().is_some());

        // Foreign Host header rejected (DNS rebinding guard)
        let resp_host = app
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .header("host", "evil.example.com:3001")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_host.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn test_csrf_rejection_and_validate_witness() {
        let state = test_state();
        let app = build_router(Arc::clone(&state));
        let input = simple_input();
        let colliding_output = OutputSpec {
            placements: vec![
                Placement {
                    set_id: 1,
                    piece_id: "R1".into(),
                    shape: PlacementShape::Polygon {
                        vertices: vec![[10.0, 10.0], [60.0, 10.0], [60.0, 50.0], [10.0, 50.0]],
                    },
                },
                Placement {
                    set_id: 1,
                    piece_id: "C1".into(),
                    shape: PlacementShape::Circle {
                        center: [80.5, 30.0], // gap = 0.5 mm < 1.0 mm!
                    },
                },
            ],
        };
        let body = serde_json::json!({ "input": input, "output": colliding_output }).to_string();

        // Missing X-Nesting-Studio header -> 403
        let resp_no_csrf = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/validate")
                    .header("host", "127.0.0.1:3001")
                    .header("content-type", "application/json")
                    .body(Body::from(body.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_no_csrf.status(), StatusCode::FORBIDDEN);

        // With X-Nesting-Studio: 1 -> 200 with exact clearance violation witness
        let resp_ok = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/validate")
                    .header("host", "127.0.0.1:3001")
                    .header("content-type", "application/json")
                    .header("x-nesting-studio", "1")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_ok.status(), StatusCode::OK);
        let bytes = resp_ok.into_body().collect().await.unwrap().to_bytes();
        let rep: nesting_core::model::ValidationReport = serde_json::from_slice(&bytes).unwrap();
        assert!(!rep.valid);
        assert_eq!(rep.violations.len(), 1);
        assert!((rep.violations[0].distance_mm.unwrap() - 0.5).abs() < 1e-6);
        assert!(rep.violations[0].witness_a.is_some());
        assert!(rep.violations[0].witness_b.is_some());
        // The validation slot is released as soon as the blocking check finishes
        assert_eq!(state.validate_semaphore.available_permits(), 4);
    }

    #[tokio::test]
    async fn test_dataset_path_traversal_rejected_and_valid_file_loaded() {
        let app = build_router(test_state());

        let resp_bad = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/dataset/..%2FCargo.toml")
                    .header("host", "127.0.0.1:3001")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_bad.status(), StatusCode::BAD_REQUEST);

        let resp_good = app
            .oneshot(
                Request::builder()
                    .uri("/api/dataset/set_000000.json")
                    .header("host", "127.0.0.1:3001")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_good.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_solve_sse_completion_and_drop_cancel() {
        let state = test_state();
        let app = build_router(Arc::clone(&state));
        let req_body = serde_json::json!({
            "input": simple_input(),
            "config": {
                "preset": BudgetPreset::Custom,
                "timeout_ms": 400,
                "seed": 42,
                "early_stop": true,
                "locked_placements": []
            }
        })
        .to_string();

        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/solve")
                    .header("host", "127.0.0.1:3001")
                    .header("content-type", "application/json")
                    .header("x-nesting-studio", "1")
                    .body(Body::from(req_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let sse_text = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(
            sse_text.contains("event: complete"),
            "SSE must emit terminal complete event: {sse_text}"
        );

        // Stream Drop cancellation test: start long solve and drop body immediately
        let long_body = serde_json::json!({
            "input": simple_input(),
            "config": {
                "preset": BudgetPreset::Balanced30s,
                "timeout_ms": 30000,
                "seed": 42,
                "early_stop": false,
                "locked_placements": []
            }
        })
        .to_string();
        let resp_long = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/solve")
                    .header("host", "127.0.0.1:3001")
                    .header("content-type", "application/json")
                    .header("x-nesting-studio", "1")
                    .body(Body::from(long_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_long.status(), StatusCode::OK);
        let t0 = Instant::now();
        drop(resp_long); // triggers SseCancelOnDrop::drop()!
        let (job_id, _, done_tx) = state.start_new_job("probe").await;
        state.finish_job(job_id, done_tx).await;
        assert!(
            t0.elapsed() < Duration::from_secs(2),
            "dropping SSE response must cancel active solver promptly"
        );
    }

    #[tokio::test]
    async fn test_solve_with_locked_placements_sse() {
        let app = build_router(test_state());
        let input = simple_input();
        let locked_rect = Placement {
            set_id: 2,
            piece_id: "R1".into(),
            shape: PlacementShape::Polygon {
                vertices: vec![[240.0, 20.0], [290.0, 20.0], [290.0, 60.0], [240.0, 60.0]],
            },
        };
        let req_body = serde_json::json!({
            "input": input,
            "config": {
                "preset": BudgetPreset::Custom,
                "timeout_ms": 600,
                "seed": 42,
                "early_stop": true,
                "locked_placements": [locked_rect]
            }
        })
        .to_string();

        let resp = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/solve")
                    .header("host", "127.0.0.1:3001")
                    .header("content-type", "application/json")
                    .header("x-nesting-studio", "1")
                    .body(Body::from(req_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let sse_text = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(sse_text.contains("event: complete"), "SSE text: {sse_text}");

        // Parse terminal complete JSON and verify locked pose preserved within <= 1e-9 mm
        let data_line = sse_text
            .split("\n\n")
            .find(|frame| frame.contains("event: complete"))
            .and_then(|frame| frame.lines().find(|l| l.starts_with("data:")))
            .map(|l| l.trim_start_matches("data:").trim())
            .expect("complete data line");
        let outcome: nesting_core::model::SolveOutcome = serde_json::from_str(data_line).unwrap();
        assert!(outcome.report.valid);
        assert!(outcome.report.complete_sets >= 1);
        let kept = outcome.output.placements.iter().any(|p| {
            p.set_id == 2
                && p.piece_id == "R1"
                && matches!(
                    &p.shape,
                    PlacementShape::Polygon { vertices }
                        if (vertices[0][0] - 240.0).abs() <= 1e-9 && (vertices[0][1] - 20.0).abs() <= 1e-9
                )
        });
        assert!(kept, "locked placement must survive SSE solve verbatim");
    }

    #[tokio::test]
    async fn test_solve_invalid_locked_placements_returns_422() {
        let app = build_router(test_state());
        let input = simple_input();
        // Two overlapping locked pieces (< 1 mm gap) -> HTTP 422 before starting SSE
        let req_body = serde_json::json!({
            "input": input,
            "config": {
                "preset": BudgetPreset::Fast5s,
                "timeout_ms": 500,
                "seed": 42,
                "early_stop": true,
                "locked_placements": [
                    {
                        "set_id": 1,
                        "piece_id": "R1",
                        "vertices": [[10.0, 10.0], [60.0, 10.0], [60.0, 50.0], [10.0, 50.0]]
                    },
                    {
                        "set_id": 1,
                        "piece_id": "C1",
                        "center": [75.0, 30.0]
                    }
                ]
            }
        })
        .to_string();

        let resp = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/solve")
                    .header("host", "127.0.0.1:3001")
                    .header("content-type", "application/json")
                    .header("x-nesting-studio", "1")
                    .body(Body::from(req_body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let val: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(val["report"]["valid"], false);
        assert!(!val["report"]["violations"].as_array().unwrap().is_empty());
    }

    #[tokio::test]
    async fn test_bench_sse_and_stride_zero_rejected() {
        let tmp_base = std::env::temp_dir().join(format!(
            "nesting_bench_test_{}",
            std::process::id()
        ));
        let tmp_ds = tmp_base.join("train");
        let tmp_cache = tmp_base.join("cache");
        let _ = std::fs::remove_dir_all(&tmp_base);
        std::fs::create_dir_all(&tmp_ds).unwrap();

        let sample_json = serde_json::to_string(&simple_input()).unwrap();
        for i in 0..3 {
            std::fs::write(tmp_ds.join(format!("set_{i:06}.json")), &sample_json).unwrap();
        }

        let state = Arc::new(AppState::with_paths(
            tmp_ds.clone(),
            tmp_base.join("dist_missing"),
            tmp_base.join("bench-1000.json"),
            tmp_cache,
        ));
        let app = build_router(state);

        // stride: 0 must return 400 Bad Request
        let bad_req = serde_json::json!({
            "stride": 0,
            "limit": 3,
            "timeout_ms": 250,
            "seed": 42
        })
        .to_string();
        let resp_bad = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/bench")
                    .header("host", "127.0.0.1:3001")
                    .header("content-type", "application/json")
                    .header("x-nesting-studio", "1")
                    .body(Body::from(bad_req))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_bad.status(), StatusCode::BAD_REQUEST);

        // Valid 3-file SSE bench run
        let ok_req = serde_json::json!({
            "stride": 1,
            "limit": 3,
            "timeout_ms": 250,
            "seed": 42
        })
        .to_string();
        let resp_ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/bench")
                    .header("host", "127.0.0.1:3001")
                    .header("content-type", "application/json")
                    .header("x-nesting-studio", "1")
                    .body(Body::from(ok_req))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_ok.status(), StatusCode::OK);
        let bytes = resp_ok.into_body().collect().await.unwrap().to_bytes();
        let sse_text = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(sse_text.contains("event: complete"), "SSE: {sse_text}");
        let complete_line = sse_text
            .split("\n\n")
            .find(|f| f.contains("event: complete"))
            .and_then(|f| f.lines().find(|l| l.starts_with("data:")))
            .map(|l| l.trim_start_matches("data:").trim())
            .expect("complete summary");
        let summary: BenchSummary = serde_json::from_str(complete_line).unwrap();
        assert_eq!(summary.files_evaluated, 3);
        assert_eq!(summary.invalid_count, 0);

        // Fetch cached OutputSpec via GET /api/bench/result/set_000000.json
        let resp_cached = app
            .oneshot(
                Request::builder()
                    .uri("/api/bench/result/set_000000.json")
                    .header("host", "127.0.0.1:3001")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_cached.status(), StatusCode::OK);

        let _ = std::fs::remove_dir_all(&tmp_base);
    }

    fn scratch_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("nesting_routes_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// State over a scratch dataset; `with_dist` creates a built SPA directory
    /// so the router runs in production mode.
    fn scratch_state(base: &std::path::Path, with_dist: bool) -> Arc<AppState> {
        let dist = base.join("dist");
        if with_dist {
            std::fs::create_dir_all(&dist).unwrap();
            std::fs::write(dist.join("index.html"), "<!doctype html>").unwrap();
        }
        std::fs::create_dir_all(base.join("train")).unwrap();
        Arc::new(AppState::with_paths(
            base.join("train"),
            dist,
            base.join("bench-1000.json"),
            base.join("cache"),
        ))
    }

    async fn status_of(app: &Router, uri: &str, hosts: &[&str]) -> StatusCode {
        let mut builder = Request::builder().uri(uri);
        for h in hosts {
            builder = builder.header("host", *h);
        }
        app.clone()
            .oneshot(builder.body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status()
    }

    /// `Access-Control-Allow-Origin` returned for a GET carrying `origin`.
    async fn cors_allow_origin(app: &Router, host: &str, origin: &str) -> Option<String> {
        let resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/health")
                    .header("host", host)
                    .header("origin", origin)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        resp.headers()
            .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
            .map(|v| v.to_str().unwrap().to_string())
    }

    fn sse_frames<'a>(sse_text: &'a str, event: &str) -> Vec<&'a str> {
        let marker = format!("event: {event}");
        sse_text
            .split("\n\n")
            .filter(|f| f.lines().any(|l| l == marker))
            .filter_map(|f| f.lines().find(|l| l.starts_with("data:")))
            .map(|l| l.trim_start_matches("data:").trim())
            .collect()
    }

    async fn post_bench(app: &Router, limit: usize) -> Response {
        let body = serde_json::json!({
            "stride": 1,
            "limit": limit,
            "timeout_ms": 250,
            "seed": 42
        })
        .to_string();
        app.clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/bench")
                    .header("host", "127.0.0.1:3001")
                    .header("content-type", "application/json")
                    .header("x-nesting-studio", "1")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn test_host_guard_is_fail_closed() {
        let base = scratch_dir("host_guard");
        let app = build_router_with_policy(scratch_state(&base, true), HostPolicy::new(3001, false));
        let health = "/api/health";

        assert_eq!(status_of(&app, health, &["127.0.0.1:3001"]).await, StatusCode::OK);
        assert_eq!(status_of(&app, health, &["LOCALHOST:3001"]).await, StatusCode::OK);
        assert_eq!(status_of(&app, health, &["[::1]:3001"]).await, StatusCode::OK);

        // Missing Host and no absolute-form authority
        assert_eq!(status_of(&app, health, &[]).await, StatusCode::FORBIDDEN);
        // Duplicate Host headers
        assert_eq!(
            status_of(&app, health, &["127.0.0.1:3001", "127.0.0.1:3001"]).await,
            StatusCode::BAD_REQUEST
        );
        // Userinfo spoofing, malformed IPv6, whitespace, wrong or missing port
        for bad in [
            "127.0.0.1@evil.com:3001",
            "[::1].evil.com:3001",
            "[::2]:3001",
            "127.0.0.1 :3001",
            "127.0.0.1:8080",
            "127.0.0.1:5173",
            "127.0.0.1",
            "127.0.0.1:",
            "127.0.0.1:3001:1",
            "localhost.:3001",
        ] {
            assert_eq!(
                status_of(&app, health, &[bad]).await,
                StatusCode::FORBIDDEN,
                "Host '{bad}' must be rejected"
            );
        }

        // Absolute-form authority: userinfo spoof, conflicting Host, consistent pair
        assert_eq!(
            status_of(&app, "http://127.0.0.1@evil.com:3001/api/health", &[]).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            status_of(&app, "http://localhost:3001/api/health", &["127.0.0.1:3001"]).await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            status_of(&app, "http://127.0.0.1:3001/api/health", &["127.0.0.1:3001"]).await,
            StatusCode::OK
        );
        assert_eq!(
            status_of(&app, "http://127.0.0.1:3001/api/health", &[]).await,
            StatusCode::OK
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn test_dev_server_origin_allowed_only_in_dev_mode() {
        let base = scratch_dir("cors_mode");
        let state = scratch_state(&base, true);

        let prod = build_router_with_policy(Arc::clone(&state), HostPolicy::new(3001, false));
        assert_eq!(
            cors_allow_origin(&prod, "127.0.0.1:3001", "http://localhost:5173").await,
            None
        );
        assert_eq!(
            cors_allow_origin(&prod, "127.0.0.1:3001", "http://127.0.0.1:3001").await,
            Some("http://127.0.0.1:3001".to_string())
        );
        assert_eq!(
            cors_allow_origin(&prod, "127.0.0.1:3001", "http://evil.example:3001").await,
            None
        );
        assert_eq!(
            status_of(&prod, "/api/health", &["localhost:5173"]).await,
            StatusCode::FORBIDDEN
        );

        let dev = build_router_with_policy(Arc::clone(&state), HostPolicy::new(3001, true));
        assert_eq!(
            cors_allow_origin(&dev, "127.0.0.1:3001", "http://localhost:5173").await,
            Some("http://localhost:5173".to_string())
        );
        assert_eq!(
            status_of(&dev, "/api/health", &["localhost:5173"]).await,
            StatusCode::OK
        );

        // Mode selection: explicit opt-in or a missing SPA build
        assert!(dev_cors_requested(Some("1"), true));
        assert!(dev_cors_requested(None, false));
        assert!(!dev_cors_requested(None, true));
        assert!(!dev_cors_requested(Some("true"), true));

        // Without a built SPA the public constructor falls back to dev mode
        let no_dist_base = scratch_dir("cors_no_dist");
        let no_dist = build_router_with_port(scratch_state(&no_dist_base, false), 3001);
        assert_eq!(
            cors_allow_origin(&no_dist, "127.0.0.1:3001", "http://127.0.0.1:5173").await,
            Some("http://127.0.0.1:5173".to_string())
        );
        let _ = std::fs::remove_dir_all(&base);
        let _ = std::fs::remove_dir_all(&no_dist_base);
    }

    #[tokio::test]
    async fn test_custom_port_drives_cors_and_host_guard() {
        let base = scratch_dir("custom_port");
        let app = build_router_with_policy(scratch_state(&base, true), HostPolicy::new(4123, false));

        assert_eq!(
            cors_allow_origin(&app, "127.0.0.1:4123", "http://[::1]:4123").await,
            Some("http://[::1]:4123".to_string())
        );
        assert_eq!(
            cors_allow_origin(&app, "127.0.0.1:4123", "http://127.0.0.1:3001").await,
            None
        );
        assert_eq!(
            status_of(&app, "/api/health", &["localhost:4123"]).await,
            StatusCode::OK
        );
        assert_eq!(
            status_of(&app, "/api/health", &["127.0.0.1:3001"]).await,
            StatusCode::FORBIDDEN
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn test_stalled_sse_client_releases_active_job() {
        let base = scratch_dir("stalled");
        let state = scratch_state(&base, true);
        // More failing files than the channel holds: the progress buffer fills and
        // the terminal frame has to wait for a client that is not reading.
        let file_count = BENCH_CHANNEL_CAPACITY + 16;
        for i in 0..file_count {
            std::fs::write(base.join("train").join(format!("set_{i:06}.json")), "{corrupt").unwrap();
        }
        let app = build_router_with_policy(Arc::clone(&state), HostPolicy::new(3001, false));

        let resp = post_bench(&app, file_count).await;
        assert_eq!(resp.status(), StatusCode::OK);
        let job_id = state.last_bench_job_id.load(Ordering::SeqCst);
        assert!(job_id >= 1);

        // Body is held but never polled; the job slot must still be released.
        let released = tokio::time::timeout(Duration::from_secs(5), async {
            while state.active_job_id().await.is_some() {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await;
        assert!(released.is_ok(), "stalled SSE client must not wedge active_job");
        assert_eq!(state.last_completed_bench_job_id.load(Ordering::SeqCst), job_id);

        // Once the client resumes reading inside the flush window it still gets the summary.
        let bytes = tokio::time::timeout(Duration::from_secs(10), resp.into_body().collect())
            .await
            .expect("terminal frame must flush once the client reads")
            .unwrap()
            .to_bytes();
        let sse_text = String::from_utf8(bytes.to_vec()).unwrap();
        let complete = sse_frames(&sse_text, "complete");
        assert_eq!(complete.len(), 1, "SSE: {sse_text}");
        let summary: BenchSummary = serde_json::from_str(complete[0]).unwrap();
        assert_eq!(summary.files_evaluated, file_count);
        assert_eq!(summary.invalid_count, file_count);
        assert_eq!(summary.job_id, Some(job_id));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn test_bench_counts_corrupt_and_extreme_files_as_invalid() {
        let base = scratch_dir("bench_invalid");
        let state = scratch_state(&base, true);
        let train = base.join("train");
        std::fs::write(
            train.join("set_000000.json"),
            serde_json::to_string(&simple_input()).unwrap(),
        )
        .unwrap();
        let mut extreme = simple_input();
        extreme.l = 1e308;
        extreme.w = 1e308;
        std::fs::write(train.join("set_000001.json"), serde_json::to_string(&extreme).unwrap())
            .unwrap();
        let app = build_router_with_policy(Arc::clone(&state), HostPolicy::new(3001, false));

        for round in ["extreme", "corrupt"] {
            if round == "corrupt" {
                std::fs::write(train.join("set_000001.json"), "{\"L\": 300, \"W\":").unwrap();
            }
            let resp = post_bench(&app, 2).await;
            assert_eq!(resp.status(), StatusCode::OK);
            let bytes = resp.into_body().collect().await.unwrap().to_bytes();
            let sse_text = String::from_utf8(bytes.to_vec()).unwrap();
            assert!(sse_frames(&sse_text, "error").is_empty(), "{round}: {sse_text}");

            let complete = sse_frames(&sse_text, "complete");
            assert_eq!(complete.len(), 1, "{round}: {sse_text}");
            // Parsing into f64 fields proves every reported area is finite JSON.
            let summary: BenchSummary = serde_json::from_str(complete[0]).unwrap();
            let job_id = summary.job_id.expect("summary carries job_id");
            assert_eq!(summary.files_evaluated, 2, "{round}");
            assert_eq!(summary.invalid_count, 1, "{round}");
            let bad = &summary.records[1];
            assert!(!bad.valid);
            assert_eq!(bad.wasted_area_mm2, 0.0, "{round}");

            let progress = sse_frames(&sse_text, "progress");
            assert_eq!(progress.len(), 2, "{round}");
            for frame in &progress {
                let val: serde_json::Value = serde_json::from_str(frame).unwrap();
                assert_eq!(val["job_id"].as_u64(), Some(job_id), "{round}");
                assert!(val["record"]["file_name"].is_string());
            }
            let failed: serde_json::Value = serde_json::from_str(progress[1]).unwrap();
            assert!(failed["error"].is_string(), "{round}: failure reason reported");
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn test_bench_result_lookup_by_typed_job_id() {
        let base = scratch_dir("bench_result");
        let state = scratch_state(&base, true);
        std::fs::write(
            base.join("train").join("set_000000.json"),
            serde_json::to_string(&simple_input()).unwrap(),
        )
        .unwrap();
        let app = build_router_with_policy(Arc::clone(&state), HostPolicy::new(3001, false));

        let resp = post_bench(&app, 1).await;
        let bytes = resp.into_body().collect().await.unwrap().to_bytes();
        let sse_text = String::from_utf8(bytes.to_vec()).unwrap();
        let summary: BenchSummary =
            serde_json::from_str(sse_frames(&sse_text, "complete")[0]).unwrap();
        let job_id = summary.job_id.unwrap();

        let base_uri = "/api/bench/result/set_000000.json";
        let host = ["127.0.0.1:3001"];
        assert_eq!(
            status_of(&app, &format!("{base_uri}?job_id={job_id}"), &host).await,
            StatusCode::OK
        );
        assert_eq!(status_of(&app, base_uri, &host).await, StatusCode::OK);
        assert_eq!(
            status_of(&app, &format!("{base_uri}?job_id=0"), &host).await,
            StatusCode::BAD_REQUEST
        );
        for bad in ["abc", "-1", "1%2F..", "99999999999999999999999"] {
            assert_eq!(
                status_of(&app, &format!("{base_uri}?job_id={bad}"), &host).await,
                StatusCode::BAD_REQUEST,
                "job_id={bad}"
            );
        }
        assert_eq!(
            status_of(&app, &format!("{base_uri}?job_id={}", job_id + 100), &host).await,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            status_of(&app, &format!("/api/bench/result/set_000009.json?job_id={job_id}"), &host)
                .await,
            StatusCode::NOT_FOUND
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn test_solve_and_bench_refused_while_solver_permit_is_held() {
        let state = test_state();
        let app = build_router(Arc::clone(&state));
        let solve_req = || {
            let body = serde_json::json!({
                "input": simple_input(),
                "config": { "preset": BudgetPreset::Custom, "timeout_ms": 300, "seed": 42 }
            })
            .to_string();
            Request::builder()
                .method(Method::POST)
                .uri("/api/solve")
                .header("host", "127.0.0.1:3001")
                .header("content-type", "application/json")
                .header("x-nesting-studio", "1")
                .body(Body::from(body))
                .unwrap()
        };

        // A run that never releases the permit (a wedged solver thread) must not be overlapped.
        let held = Arc::clone(&state.solver_permit).try_acquire_owned().expect("permit free");
        let resp = app.clone().oneshot(solve_req()).await.unwrap();
        assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(state.active_job_id().await, None, "refused solve must free the job slot");
        if state.dataset_dir.exists() {
            assert_eq!(post_bench(&app, 1).await.status(), StatusCode::SERVICE_UNAVAILABLE);
            assert_eq!(state.active_job_id().await, None, "refused bench must free the job slot");
        }

        drop(held);
        let resp = app.clone().oneshot(solve_req()).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        let text = String::from_utf8_lossy(&body);
        assert_eq!(sse_frames(&text, "complete").len(), 1, "solve should complete: {text}");
        // The permit is released once the solver thread exits.
        let permit = tokio::time::timeout(
            Duration::from_secs(5),
            Arc::clone(&state.solver_permit).acquire_owned(),
        )
        .await
        .expect("permit released after the solve finished");
        drop(permit);
    }

    #[tokio::test]
    async fn test_solve_rejects_oversized_locked_placements() {
        let app = build_router(test_state());
        let locked: Vec<serde_json::Value> = (0..=MAX_HTTP_VALIDATE_PLACEMENTS)
            .map(|i| serde_json::json!({ "set_id": i + 1, "piece_id": "C1", "center": [25.0, 25.0] }))
            .collect();
        let body = serde_json::json!({
            "input": simple_input(),
            "config": { "timeout_ms": 200, "locked_placements": locked }
        })
        .to_string();
        let resp = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/api/solve")
                    .header("host", "127.0.0.1:3001")
                    .header("content-type", "application/json")
                    .header("x-nesting-studio", "1")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }
}
