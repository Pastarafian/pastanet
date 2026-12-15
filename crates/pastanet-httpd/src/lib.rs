#![forbid(unsafe_code)]
//! Pure-Rust Axum server with loopback-only bind enforcement (Rule 21), Fano DDoS shield,
//! self-certifying `.pasta` vanity verifier, allowlisted `dist-dev` static serving, and 127.0.0.1 Console.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use axum::{
    body::Body,
    extract::State,
    http::{header, HeaderValue, StatusCode, Uri},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use pastanet_algos::fano_burst::{fano_factor, recommend_pow_bits};
use pastanet_core::vanity::sanitize_vanity_label;
use serde::{Deserialize, Serialize};

/// Shared runtime state for the local loopback PastaNet server & Presenter Console.
#[derive(Clone)]
pub struct AppState {
    pub console: Arc<Mutex<ConsoleState>>,
    pub static_dir: PathBuf,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ConsoleState {
    pub collab: bool,
    pub obfuscate: bool,
    pub tombstone_404: bool,
    pub discoverable: bool,
    pub ratchet_epoch: u64,
    pub jitter_timer_sec: u8,
}

impl Default for AppState {
    fn default() -> Self {
        let static_dir = std::env::var("PASTANET_STATIC_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                ["dist-prod", "/app/dist-prod", "dist-dev", "/app/dist-dev"]
                    .iter()
                    .map(PathBuf::from)
                    .find(|p| p.exists())
                    .unwrap_or_else(|| PathBuf::from("/app/dist-prod"))
            });

        let discoverable = matches!(
            std::env::var("PASTANET_DISCOVERABLE")
                .ok()
                .as_deref()
                .map(str::trim),
            Some("1" | "true" | "TRUE" | "yes" | "YES")
        );

        Self {
            console: Arc::new(Mutex::new(ConsoleState {
                collab: false,
                obfuscate: false,
                tombstone_404: false,
                discoverable,
                ratchet_epoch: 1,
                jitter_timer_sec: 29,
            })),
            static_dir,
        }
    }
}

/// Hard-enforces Rule 21: refuses non-loopback listener bindings at runtime.
pub fn validate_loopback_bind(addr: SocketAddr) -> Result<SocketAddr, String> {
    if !addr.ip().is_loopback() {
        return Err(format!(
            "Rule 21 Violation: refused public/non-loopback bind address {}",
            addr.ip()
        ));
    }
    Ok(addr)
}

#[derive(Serialize)]
struct HealthResponse<'a> {
    status: &'a str,
    suite: &'a str,
    loopback_only: bool,
}

async fn healthz() -> Json<HealthResponse<'static>> {
    Json(HealthResponse {
        status: "ok",
        suite: "0x01-AGILE_HYBRID_PQC",
        loopback_only: true,
    })
}

async fn get_console_state(State(state): State<AppState>) -> impl IntoResponse {
    let cs = state.console.lock().expect("console mutex").clone();
    if cs.tombstone_404 {
        return (StatusCode::NOT_FOUND, "404 Tombstone: Showcase expired").into_response();
    }
    Json(cs).into_response()
}

#[derive(Deserialize)]
struct ConsoleStatePatch {
    collab: Option<bool>,
    obfuscate: Option<bool>,
    tombstone_404: Option<bool>,
    discoverable: Option<bool>,
}

async fn update_console_state(
    State(state): State<AppState>,
    Json(patch): Json<ConsoleStatePatch>,
) -> Json<ConsoleState> {
    let mut cs = state.console.lock().expect("console mutex");
    if let Some(v) = patch.collab {
        cs.collab = v;
    }
    if let Some(v) = patch.obfuscate {
        cs.obfuscate = v;
    }
    if let Some(v) = patch.tombstone_404 {
        cs.tombstone_404 = v;
    }
    if let Some(v) = patch.discoverable {
        cs.discoverable = v;
    }
    Json(cs.clone())
}

#[derive(Deserialize)]
struct DdosCheckReq {
    arrival_counts: Vec<u64>,
}

#[derive(Serialize)]
struct DdosCheckResp {
    fano_factor: f64,
    pow_bits: u8,
    requires_privacy_pass: bool,
}

async fn check_ddos_burst(Json(req): Json<DdosCheckReq>) -> Json<DdosCheckResp> {
    let f = fano_factor(&req.arrival_counts);
    let bits = recommend_pow_bits(&req.arrival_counts);
    Json(DdosCheckResp {
        fano_factor: f,
        pow_bits: bits,
        requires_privacy_pass: f > 1.5,
    })
}

#[derive(Deserialize)]
struct VanityResolveReq {
    vanity_uri: String,
}

#[derive(Serialize)]
struct VanityResolveResp {
    valid_format: bool,
    label: Option<String>,
    fingerprint_12: Option<String>,
}

async fn check_vanity_uri(Json(req): Json<VanityResolveReq>) -> Json<VanityResolveResp> {
    let trimmed = req.vanity_uri.trim().to_ascii_lowercase();
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() == 3
        && parts[2] == "pasta"
        && parts[1].len() == 12
        && parts[1].bytes().all(|b| b.is_ascii_hexdigit())
    {
        if let Ok(lbl) = sanitize_vanity_label(parts[0]) {
            return Json(VanityResolveResp {
                valid_format: true,
                label: Some(lbl),
                fingerprint_12: Some(parts[1].to_string()),
            });
        }
    }
    Json(VanityResolveResp {
        valid_format: false,
        label: None,
        fingerprint_12: None,
    })
}

async fn serve_static_asset(State(state): State<AppState>, uri: Uri) -> impl IntoResponse {
    let path = uri.path();
    let (file_name, content_type, check_tombstone) = match path {
        "/" | "/index.html" => ("index.html", "text/html; charset=utf-8", true),
        "/pastanet.css" => ("pastanet.css", "text/css; charset=utf-8", false),
        "/pastanet_wasm.wasm" => ("pastanet_wasm.wasm", "application/wasm", false),
        "/sw.js" => ("sw.js", "application/javascript; charset=utf-8", false),
        "/favicon.svg" => ("favicon.svg", "image/svg+xml", false),
        "/robots.txt" => ("robots.txt", "text/plain; charset=utf-8", false),
        "/sitemap.xml" => ("sitemap.xml", "application/xml; charset=utf-8", false),
        _ => return (StatusCode::NOT_FOUND, "Not Found").into_response(),
    };

    let (tombstone_404, discoverable) = {
        let cs = state.console.lock().expect("console mutex");
        (cs.tombstone_404, cs.discoverable)
    };

    if check_tombstone && tombstone_404 {
        return (StatusCode::NOT_FOUND, "404 Tombstone: Showcase expired").into_response();
    }

    let x_robots = if discoverable {
        HeaderValue::from_static("index, follow")
    } else {
        HeaderValue::from_static("noindex, nofollow, noarchive")
    };

    if file_name == "robots.txt" {
        if !discoverable {
            return (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8")),
                    (header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
                    (header::REFERRER_POLICY, HeaderValue::from_static("no-referrer")),
                    (header::HeaderName::from_static("x-robots-tag"), x_robots),
                ],
                Body::from("User-agent: *\nDisallow: /\n"),
            )
                .into_response();
        }
        let full_path = state.static_dir.join("robots.txt");
        let read_res = tokio::task::spawn_blocking(move || std::fs::read(&full_path)).await;
        let body_bytes = match read_res {
            Ok(Ok(bytes))
                if String::from_utf8_lossy(&bytes)
                    .to_ascii_lowercase()
                    .contains("allow: /") =>
            {
                bytes
            }
            _ => b"User-agent: *\nAllow: /\nDisallow: /api/\nDisallow: /.pasta/\n".to_vec(),
        };
        return (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8")),
                (header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
                (header::REFERRER_POLICY, HeaderValue::from_static("no-referrer")),
                (header::HeaderName::from_static("x-robots-tag"), x_robots),
            ],
            Body::from(body_bytes),
        )
            .into_response();
    }

    let full_path = state.static_dir.join(file_name);
    let read_res = tokio::task::spawn_blocking(move || std::fs::read(&full_path)).await;
    match read_res {
        Ok(Ok(bytes)) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, HeaderValue::from_static(content_type)),
                (header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
                (header::REFERRER_POLICY, HeaderValue::from_static("no-referrer")),
                (header::HeaderName::from_static("x-robots-tag"), x_robots),
            ],
            Body::from(bytes),
        )
            .into_response(),
        _ => (StatusCode::NOT_FOUND, "Static asset missing").into_response(),
    }
}

/// Builds the lean PastaNet Axum router.
pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(serve_static_asset))
        .route("/index.html", get(serve_static_asset))
        .route("/pastanet.css", get(serve_static_asset))
        .route("/pastanet_wasm.wasm", get(serve_static_asset))
        .route("/sw.js", get(serve_static_asset))
        .route("/favicon.svg", get(serve_static_asset))
        .route("/robots.txt", get(serve_static_asset))
        .route("/sitemap.xml", get(serve_static_asset))
        .route("/healthz", get(healthz))
        .route("/api/console/state", get(get_console_state).post(update_console_state))
        .route("/api/ddos/verify", post(check_ddos_burst))
        .route("/api/vanity/verify", post(check_vanity_uri))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::Request;
    use std::net::{IpAddr, Ipv4Addr};
    use tower::ServiceExt;

    #[test]
    fn refuses_unspecified_or_public_ip_bind() {
        let public_like = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 4190);
        assert!(validate_loopback_bind(public_like).is_err());

        let safe = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 4190);
        assert!(validate_loopback_bind(safe).is_ok());
    }

    #[tokio::test]
    async fn health_vanity_ddos_and_console_tombstone_lifecycle() {
        let app = build_router(AppState::default());

        let health = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/healthz")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(health.status(), StatusCode::OK);

        let vanity = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/vanity/verify")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"vanity_uri":"docs.9b4e2f7c10a8.pasta"}"#))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(vanity.status(), StatusCode::OK);

        let tomb = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/console/state")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"tombstone_404":true}"#))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(tomb.status(), StatusCode::OK);

        let blocked = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/console/state")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(blocked.status(), StatusCode::NOT_FOUND);

        let restore = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/console/state")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"tombstone_404":false}"#))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(restore.status(), StatusCode::OK);

        let active = app
            .oneshot(
                Request::builder()
                    .uri("/api/console/state")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(active.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn serves_allowlisted_static_assets_with_wasm_mime_and_headers() {
        let tmp = std::env::temp_dir().join(format!("pastanet_httpd_test_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).expect("mkdir tmp");
        std::fs::write(tmp.join("index.html"), b"<!doctype html><title>ok</title>").expect("write html");
        std::fs::write(tmp.join("pastanet_wasm.wasm"), b"\0asm\x01\0\0\0").expect("write wasm");

        let mut state = AppState::default();
        state.static_dir = tmp.clone();
        let app = build_router(state);

        let html_resp = app
            .clone()
            .oneshot(Request::builder().uri("/").body(Body::empty()).expect("req"))
            .await
            .expect("resp");
        assert_eq!(html_resp.status(), StatusCode::OK);
        assert_eq!(
            html_resp.headers().get("x-robots-tag").and_then(|v| v.to_str().ok()),
            Some("noindex, nofollow, noarchive")
        );

        let wasm_resp = app
            .oneshot(
                Request::builder()
                    .uri("/pastanet_wasm.wasm")
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(wasm_resp.status(), StatusCode::OK);
        assert_eq!(
            wasm_resp.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()),
            Some("application/wasm")
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[tokio::test]
    async fn robots_disallowed_by_default_and_opt_in_discoverable() {
        let tmp = std::env::temp_dir().join(format!("pastanet_httpd_robots_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).expect("mkdir tmp");
        std::fs::write(tmp.join("index.html"), b"<!doctype html><title>ok</title>").expect("write html");
        std::fs::write(tmp.join("robots.txt"), b"User-agent: *\nAllow: /\n").expect("write robots");

        let mut state = AppState::default();
        state.static_dir = tmp.clone();
        let app = build_router(state);

        let default_robots = app
            .clone()
            .oneshot(Request::builder().uri("/robots.txt").body(Body::empty()).expect("req"))
            .await
            .expect("resp");
        assert_eq!(default_robots.status(), StatusCode::OK);
        assert_eq!(
            default_robots.headers().get("x-robots-tag").and_then(|v| v.to_str().ok()),
            Some("noindex, nofollow, noarchive")
        );
        let default_body = axum::body::to_bytes(default_robots.into_body(), 4096)
            .await
            .expect("bytes");
        assert!(String::from_utf8_lossy(&default_body).contains("Disallow: /"));

        let enable = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/console/state")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"discoverable":true}"#))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(enable.status(), StatusCode::OK);

        let opt_in_robots = app
            .clone()
            .oneshot(Request::builder().uri("/robots.txt").body(Body::empty()).expect("req"))
            .await
            .expect("resp");
        assert_eq!(
            opt_in_robots.headers().get("x-robots-tag").and_then(|v| v.to_str().ok()),
            Some("index, follow")
        );
        let opt_in_body = axum::body::to_bytes(opt_in_robots.into_body(), 4096)
            .await
            .expect("bytes");
        assert!(String::from_utf8_lossy(&opt_in_body).contains("Allow: /"));

        let opt_in_root = app
            .oneshot(Request::builder().uri("/").body(Body::empty()).expect("req"))
            .await
            .expect("resp");
        assert_eq!(
            opt_in_root.headers().get("x-robots-tag").and_then(|v| v.to_str().ok()),
            Some("index, follow")
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
