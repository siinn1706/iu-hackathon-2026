use std::convert::Infallible;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use axum::extract::{DefaultBodyLimit, Path, Request, State};
use axum::http::{header, HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use nesting_core::checker::{validate_exact, validate_input_spec, validate_locked_placements};
use nesting_core::model::{
    BenchFileRecord, BenchSummary, BudgetPreset, InputSpec, OutputSpec, PieceShape, SolveError,
    SolverConfig,
};
use nesting_core::solver::solve_with_callback;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::Stream;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::{ServeDir, ServeFile};

use crate::state::{is_valid_dataset_filename, AppState};

const MAX_BODY_BYTES: usize = 10 * 1024 * 1024;
const MAX_HTTP_VALIDATE_PLACEMENTS: usize = 5_000;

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
    report: Option<nesting_core::model::ValidationReport>,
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

async fn host_allowlist_middleware(req: Request, next: Next) -> Response {
    if let Some(host_val) = req.headers().get(header::HOST) {
        let Ok(host_str) = host_val.to_str() else {
            return json_error(StatusCode::FORBIDDEN, "Invalid Host header");
        };
        let host_only = if let Some(stripped) = host_str.strip_prefix('[') {
            stripped.split(']').next().unwrap_or("")
        } else {
            host_str.split(':').next().unwrap_or("")
        };
        let allowed = host_only.eq_ignore_ascii_case("127.0.0.1")
            || host_only.eq_ignore_ascii_case("localhost")
            || host_only == "::1";
        if !allowed {
            return json_error(
                StatusCode::FORBIDDEN,
                format!("Host '{host_str}' is not allowed; loopback only"),
            );
        }
    }
    next.run(req).await
}

async fn csrf_header_middleware(req: Request, next: Next) -> Response {
    if req.method() == Method::POST {
        let ok = req
            .headers()
            .get("x-nesting-studio")
            .and_then(|v| v.to_str().ok())
            .map_or(false, |v| v.trim() == "1");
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
    let (dataset_available, dataset_count) = state.count_dataset_files();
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

    let Ok(Ok(_permit)) = tokio::time::timeout(
        Duration::from_secs(2),
        state.validate_semaphore.clone().acquire_owned(),
    )
    .await
    else {
        return json_error(StatusCode::SERVICE_UNAVAILABLE, "validation busy");
    };

    let join_res = tokio::time::timeout(
        Duration::from_secs(5),
        tokio::task::spawn_blocking(move || validate_exact(&payload.input, &payload.output)),
    )
    .await;

    match join_res {
        Ok(Ok(report)) => (StatusCode::OK, Json(report)).into_response(),
        Ok(Err(e)) => json_error(StatusCode::INTERNAL_SERVER_ERROR, format!("validate task error: {e}")),
        Err(_) => json_error(StatusCode::GATEWAY_TIMEOUT, "validation timed out"),
    }
}

async fn api_solve(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<SolveRequest>,
) -> Response {
    // Synchronous pre-flight validation BEFORE upgrading to SSE
    if let Err(msg) = validate_input_spec(&payload.input) {
        return json_error(StatusCode::BAD_REQUEST, msg);
    }
    if !payload.config.locked_placements.is_empty() {
        let lock_report = validate_locked_placements(&payload.input, &payload.config.locked_placements);
        if !lock_report.valid {
            return (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(ErrorPayload {
                    error: "Locked placements contain geometric or cardinality conflicts"
                        .to_string(),
                    report: Some(lock_report),
                }),
            )
                .into_response();
        }
    }

    let (job_id, cancel, done_tx) = state.start_new_job("solve").await;
    let (tx, rx) = mpsc::channel::<Result<Event, Infallible>>(32);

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
    let tx_worker = tx.clone();

    tokio::spawn(async move {
        let input = payload.input;
        let config = payload.config;
        let cancel_inner = Arc::clone(&cancel_worker);
        let tx_prog = tx_worker.clone();

        let solve_res = tokio::task::spawn_blocking(move || {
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

        match solve_res {
            Ok(Ok(outcome)) => {
                if let Ok(json) = serde_json::to_string(&outcome) {
                    let ev = Event::default().event("complete").data(json);
                    let _ = tx_worker.send(Ok(ev)).await;
                }
            }
            Ok(Err(SolveError::UncompletableLockedSets(msg))) => {
                let data = serde_json::json!({
                    "kind": "UncompletableLockedSets",
                    "error": msg
                })
                .to_string();
                let ev = Event::default().event("error").data(data);
                let _ = tx_worker.send(Ok(ev)).await;
            }
            Ok(Err(SolveError::InvalidLockedPlacements(report))) => {
                let data = serde_json::json!({
                    "kind": "InvalidLockedPlacements",
                    "error": "Locked placements invalid",
                    "report": report
                })
                .to_string();
                let ev = Event::default().event("error").data(data);
                let _ = tx_worker.send(Ok(ev)).await;
            }
            Ok(Err(SolveError::InvalidInput(msg))) => {
                let data = serde_json::json!({
                    "kind": "InvalidInput",
                    "error": msg
                })
                .to_string();
                let ev = Event::default().event("error").data(data);
                let _ = tx_worker.send(Ok(ev)).await;
            }
            Err(join_err) => {
                let data = serde_json::json!({
                    "kind": "InternalError",
                    "error": format!("solver join error: {join_err}")
                })
                .to_string();
                let ev = Event::default().event("error").data(data);
                let _ = tx_worker.send(Ok(ev)).await;
            }
        }

        state_clone.finish_job(job_id, done_tx).await;
    });

    let stream = SseCancelOnDrop {
        inner: ReceiverStream::new(rx),
        cancel,
    };
    Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(10)))
        .into_response()
}

async fn api_solve_stop(State(state): State<Arc<AppState>>) -> Json<StopResponse> {
    let stopped = state.stop_active_job(Some("solve")).await;
    Json(StopResponse { stopped })
}

async fn api_dataset_list(State(state): State<Arc<AppState>>) -> Json<DatasetListResponse> {
    let files = state.list_dataset_files();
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
    let path = match state.resolve_dataset_file(&name) {
        Ok(p) => p,
        Err(msg) => {
            let status = if msg.contains("not found") {
                StatusCode::NOT_FOUND
            } else {
                StatusCode::BAD_REQUEST
            };
            return json_error(status, msg);
        }
    };
    let text = match tokio::fs::read_to_string(&path).await {
        Ok(t) => t,
        Err(e) => return json_error(StatusCode::NOT_FOUND, format!("read failed: {e}")),
    };
    let spec: InputSpec = match serde_json::from_str(&text) {
        Ok(s) => s,
        Err(e) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("corrupt dataset file: {e}"),
            )
        }
    };
    (StatusCode::OK, Json(spec)).into_response()
}

async fn api_not_found() -> Response {
    json_error(StatusCode::NOT_FOUND, "API endpoint not found")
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

    let all_files = state.list_dataset_files();
    if all_files.is_empty() {
        return json_error(
            StatusCode::NOT_FOUND,
            "Official dataset not available in dataset_dir",
        );
    }
    let mut selected: Vec<String> = all_files.into_iter().step_by(req.stride).collect();
    selected.truncate(req.limit);

    let (job_id, cancel, done_tx) = state.start_new_job("bench").await;
    let (tx, rx) = mpsc::channel::<Result<Event, Infallible>>(64);

    // Clean stale cache runs and prepare bounded per-job cache directory
    let _ = std::fs::remove_dir_all(&state.bench_cache_root);
    let cache_dir = state.bench_cache_root.join(job_id.to_string());
    let _ = std::fs::create_dir_all(&cache_dir);
    state.last_bench_job_id.store(job_id, Ordering::SeqCst);

    let state_clone = Arc::clone(&state);
    let cancel_worker = Arc::clone(&cancel);
    let dataset_dir = state.dataset_dir.clone();

    tokio::spawn(async move {
        let total = selected.len();
        let seed = req.seed;
        let timeout_ms = req.timeout_ms;
        let wall_deadline = Instant::now() + Duration::from_secs(360);

        let summary = tokio::task::spawn_blocking(move || {
            let cfg = SolverConfig {
                preset: BudgetPreset::Custom,
                timeout_ms: Some(timeout_ms),
                seed,
                early_stop: true,
                locked_placements: Vec::new(),
            };
            let mut records = Vec::with_capacity(total);
            for (idx, file_name) in selected.iter().enumerate() {
                if cancel_worker.load(Ordering::Relaxed) || Instant::now() >= wall_deadline {
                    break;
                }
                let path = dataset_dir.join(file_name);
                let text = match std::fs::read_to_string(&path) {
                    Ok(t) => t,
                    Err(_) => continue,
                };
                let spec: InputSpec = match serde_json::from_str(&text) {
                    Ok(s) => s,
                    Err(_) => continue,
                };

                let piece_types = spec.pieces.len();
                let pieces_per_set: u32 = spec.pieces.iter().map(|p| p.quantity).sum();
                let max_vertices = spec
                    .pieces
                    .iter()
                    .map(|p| match &p.shape {
                        PieceShape::Polygon { vertices } => vertices.len(),
                        PieceShape::Circle { .. } => 0,
                    })
                    .max()
                    .unwrap_or(0);

                let outcome = match solve_with_callback(&spec, &cfg, Some(&cancel_worker), |_| {}) {
                    Ok(o) => o,
                    Err(_) => continue,
                };

                let serialized = serde_json::to_string(&outcome.output).ok();
                let rt_report = serialized
                    .as_ref()
                    .and_then(|s| serde_json::from_str::<OutputSpec>(s).ok())
                    .map(|parsed| validate_exact(&spec, &parsed));

                if let Some(json_str) = &serialized {
                    let _ = std::fs::write(cache_dir.join(file_name), json_str);
                }

                let record = match rt_report {
                    Some(rep) => BenchFileRecord {
                        file_name: file_name.clone(),
                        piece_types,
                        pieces_per_set,
                        max_vertices,
                        set_area_mm2: rep.set_area_mm2,
                        n_max: rep.n_max,
                        complete_sets: rep.complete_sets,
                        wasted_area_mm2: rep.wasted_area_mm2,
                        utilization_pct: rep.utilization_pct,
                        elapsed_ms: outcome.elapsed_ms,
                        valid: rep.valid,
                    },
                    None => BenchFileRecord {
                        file_name: file_name.clone(),
                        piece_types,
                        pieces_per_set,
                        max_vertices,
                        set_area_mm2: 0.0,
                        n_max: 0,
                        complete_sets: 0,
                        wasted_area_mm2: spec.l * spec.w,
                        utilization_pct: 0.0,
                        elapsed_ms: outcome.elapsed_ms,
                        valid: false,
                    },
                };

                let payload = serde_json::json!({
                    "index": idx + 1,
                    "total": total,
                    "record": &record
                })
                .to_string();
                let _ = tx.try_send(Ok(Event::default().event("progress").data(payload)));
                records.push(record);
            }

            let summary = BenchSummary::from_records(records, seed, timeout_ms);
            if let Ok(json) = serde_json::to_string(&summary) {
                let _ = tx.blocking_send(Ok(Event::default().event("complete").data(json)));
            }
            summary
        })
        .await;

        let _ = summary;
        state_clone.finish_job(job_id, done_tx).await;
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
) -> Response {
    if !is_valid_dataset_filename(&name) {
        return json_error(StatusCode::BAD_REQUEST, "invalid dataset filename");
    }
    let job_id = state.last_bench_job_id.load(Ordering::SeqCst);
    if job_id == 0 {
        return json_error(StatusCode::NOT_FOUND, "no cached benchmark run available");
    }
    let path = state.bench_cache_root.join(job_id.to_string()).join(&name);
    let text = match tokio::fs::read_to_string(&path).await {
        Ok(t) => t,
        Err(_) => return json_error(StatusCode::NOT_FOUND, "cached result not found for file"),
    };
    let output: OutputSpec = match serde_json::from_str(&text) {
        Ok(o) => o,
        Err(e) => {
            return json_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("corrupt cached result: {e}"),
            )
        }
    };
    (StatusCode::OK, Json(output)).into_response()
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

pub fn build_router(state: Arc<AppState>) -> Router {
    let allowed_origins = [
        HeaderValue::from_static("http://127.0.0.1:3001"),
        HeaderValue::from_static("http://localhost:3001"),
        HeaderValue::from_static("http://127.0.0.1:5173"),
        HeaderValue::from_static("http://localhost:5173"),
    ];
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers([
            header::CONTENT_TYPE,
            HeaderName::from_static("x-nesting-studio"),
        ]);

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
        .layer(middleware::from_fn(host_allowlist_middleware))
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
            pieces: vec![
                PieceDef {
                    id: "R1".into(),
                    quantity: 1,
                    shape: PieceShape::Polygon {
                        vertices: vec![[0.0, 0.0], [50.0, 0.0], [50.0, 40.0], [0.0, 40.0]],
                    },
                },
                PieceDef {
                    id: "C1".into(),
                    quantity: 1,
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
        let app = build_router(test_state());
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
        assert!(val["report"]["violations"].as_array().unwrap().len() >= 1);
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
}
