mod routes;
mod state;

use std::net::SocketAddr;
use std::sync::Arc;

use tokio::net::TcpListener;

use crate::routes::{build_router_with_port, dev_cors_enabled};
use crate::state::AppState;

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("NESTING_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3001);

    let state = AppState::discover();
    let (avail, count) = state.count_dataset_files();

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = TcpListener::bind(addr)
        .await
        .unwrap_or_else(|e| panic!("failed to bind {addr}: {e}"));
    // Guard Host/CORS with the port actually bound (differs when NESTING_PORT=0).
    let addr = listener.local_addr().unwrap_or(addr);
    let app = build_router_with_port(Arc::clone(&state), addr.port());

    println!("nesting-server listening on http://{addr}");
    println!("  dataset_dir: {} (available={avail}, count={count})", state.dataset_dir.display());
    println!("  web_dist:    {} (exists={})", state.web_dist_dir.display(), state.web_dist_dir.exists());
    println!("  dev_cors:    {} (Vite :5173 origin and Host allowed)", dev_cors_enabled(&state));

    let shutdown_state = Arc::clone(&state);
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let _ = tokio::signal::ctrl_c().await;
            println!("Shutting down nesting-server...");
            let _ = shutdown_state.stop_active_job(None).await;
        })
        .await
        .expect("server error");
}
