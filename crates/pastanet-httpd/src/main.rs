#![forbid(unsafe_code)]
//! PastaNet loopback-only Axum server entrypoint with optional container-bridge RFC1918 support.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;

use pastanet_httpd::{
    build_router, detect_container_private_ipv4s, validate_container_bridge_bind,
    validate_loopback_bind, AppState,
};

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

    let in_container = Path::new("/.dockerenv").exists() || Path::new("/run/.containerenv").exists();
    if in_container {
        if let (Ok(hostname), Ok(hosts_txt)) = (
            std::fs::read_to_string("/etc/hostname"),
            std::fs::read_to_string("/etc/hosts"),
        ) {
            for bridge_ip in detect_container_private_ipv4s(&hostname, &hosts_txt) {
                let bridge_addr = SocketAddr::new(IpAddr::V4(bridge_ip), port);
                if validate_container_bridge_bind(bridge_addr, true).is_ok() {
                    if let Ok(bridge_listener) = tokio::net::TcpListener::bind(bridge_addr).await {
                        let app_clone = app.clone();
                        tokio::spawn(async move {
                            let _ = axum::serve(bridge_listener, app_clone).await;
                        });
                    }
                }
            }
        }
    }

    axum::serve(listener, app).await.expect("Server error");
}
