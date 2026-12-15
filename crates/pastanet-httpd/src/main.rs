#![forbid(unsafe_code)]
//! PastaNet loopback-only Axum server entrypoint.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use pastanet_httpd::{build_router, validate_loopback_bind, AppState};

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("PASTANET_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(4190);
    let addr = validate_loopback_bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port))
        .expect("Loopback bind required");
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind 127.0.0.1 listener");
    let state = AppState::default();
    if std::env::args().any(|a| a == "--discoverable") {
        state.console.lock().expect("console mutex").discoverable = true;
    }
    let app = build_router(state);
    axum::serve(listener, app).await.expect("Server error");
}
