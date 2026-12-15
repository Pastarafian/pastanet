#![forbid(unsafe_code)]
//! Pure-Rust Axum server with loopback-only bind enforcement, constant-time Argon2id PAKE verification,
//! Fano DDoS shield, self-certifying `.pasta` vanity verifier, mounted `/site` hosting, internal
//! container `/upstream` proxying, production security headers, and `127.0.0.1` Presenter Console.

use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::{
    body::Body,
    extract::State,
    http::{header, HeaderName, HeaderValue, Response, StatusCode, Uri},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use pasta_ui::{render_pn_card_ssr, render_qr_svg};
use pastanet_algos::fano_burst::{fano_factor, recommend_pow_bits};
use pastanet_core::ratchet::CELL_SIZE;
use pastanet_core::suite01_hybrid::{derive_argon2id_key, hkdf_sha384_32};
use pastanet_core::vanity::sanitize_vanity_label;
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use zeroize::Zeroizing;

const PAKE_SALT: &[u8] = b"pastanet-pake-v1-salt";
const PAKE_M_COST_KIB: u32 = 4096;
const MAX_UPSTREAM_BYTES: u64 = 4 * 1024 * 1024;
const CSP_POLICY: &str = "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self'; connect-src 'self'; worker-src 'self'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'; object-src 'none'";
const PERMISSIONS_POLICY: &str = "camera=(), microphone=(), geolocation=(), payment=(), usb=()";

/// Derives the zeroized 32-byte `Argon2id` verifier key from a normalized access code.
pub fn derive_pake_verifier(code: &str) -> Zeroizing<[u8; 32]> {
    let normalized = Zeroizing::new(code.trim().to_ascii_uppercase());
    derive_argon2id_key(normalized.as_bytes(), PAKE_SALT, PAKE_M_COST_KIB)
        .expect("fixed PAKE Argon2id parameters are valid")
}

/// Shared runtime state for the local loopback PastaNet server & Presenter Console.
#[derive(Clone)]
pub struct AppState {
    pub console: Arc<Mutex<ConsoleState>>,
    pub static_dir: PathBuf,
    pub site_dir: Option<PathBuf>,
    pub upstream_addr: Option<String>,
    pub pake_verifier: Arc<Zeroizing<[u8; 32]>>,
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

        let site_dir = std::env::var("PASTANET_SITE_DIR")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                let default_srv = PathBuf::from("/srv/www");
                default_srv.exists().then_some(default_srv)
            });

        let upstream_addr = std::env::var("PASTANET_UPSTREAM")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let access_code = Zeroizing::new(
            std::env::var("PASTANET_ACCESS_CODE")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "P7Q9X2".to_string()),
        );
        let pake_verifier = Arc::new(derive_pake_verifier(&access_code));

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
            site_dir,
            upstream_addr,
            pake_verifier,
        }
    }
}

/// Hard-enforces loopback-only binding: refuses wildcard or public listener addresses at runtime.
pub fn validate_loopback_bind(addr: SocketAddr) -> Result<SocketAddr, String> {
    if !addr.ip().is_loopback() {
        return Err(format!(
            "Loopback violation: refused public/non-loopback bind address {}",
            addr.ip()
        ));
    }
    Ok(addr)
}

/// Validates secondary container-bridge bindings: allows private RFC1918 IPv4 strictly inside
/// an isolated Linux container namespace while unconditionally blocking wildcard and public IPs.
pub fn validate_container_bridge_bind(addr: SocketAddr, in_container: bool) -> Result<SocketAddr, String> {
    if addr.ip().is_unspecified() {
        return Err("Bind violation: unspecified wildcard address refused".to_string());
    }
    if addr.ip().is_loopback() {
        return Ok(addr);
    }
    match addr.ip() {
        std::net::IpAddr::V4(v4) if in_container && v4.is_private() => Ok(addr),
        _ => Err(format!(
            "Bind violation: refused non-loopback address {} (in_container={in_container})",
            addr.ip()
        )),
    }
}

/// Extracts private RFC1918 container bridge IPv4 addresses matching `hostname` from `/etc/hosts`.
pub fn detect_container_private_ipv4s(hostname: &str, hosts_txt: &str) -> Vec<std::net::Ipv4Addr> {
    let target = hostname.trim();
    if target.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for raw_line in hosts_txt.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut tokens = line.split_whitespace();
        let Some(ip_tok) = tokens.next() else {
            continue;
        };
        let Ok(v4) = ip_tok.parse::<std::net::Ipv4Addr>() else {
            continue;
        };
        if !v4.is_private() || v4.is_loopback() || v4.is_unspecified() {
            continue;
        }
        if tokens.any(|alias| alias == target) && !out.contains(&v4) {
            out.push(v4);
        }
    }
    out
}

fn build_secured_response(
    status: StatusCode,
    content_type: &str,
    discoverable: bool,
    body: Body,
) -> Response<Body> {
    let ct_val = HeaderValue::from_str(content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let x_robots = if discoverable {
        HeaderValue::from_static("index, follow")
    } else {
        HeaderValue::from_static("noindex, nofollow, noarchive")
    };

    (
        status,
        [
            (header::CONTENT_TYPE, ct_val),
            (
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static(CSP_POLICY),
            ),
            (
                HeaderName::from_static("permissions-policy"),
                HeaderValue::from_static(PERMISSIONS_POLICY),
            ),
            (header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY")),
            (
                HeaderName::from_static("cross-origin-opener-policy"),
                HeaderValue::from_static("same-origin"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            (header::REFERRER_POLICY, HeaderValue::from_static("no-referrer")),
            (HeaderName::from_static("x-robots-tag"), x_robots),
        ],
        body,
    )
        .into_response()
}

fn tombstone_response(discoverable: bool) -> Response<Body> {
    let card_html = render_pn_card_ssr(
        "Showcase Expired (404 Tombstone)",
        "TOMBSTONE",
        "This PastaNet tunnel has been revoked or reached its time-to-expiry.",
    );
    let doc = format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"UTF-8\"><title>404 Tombstone -- PastaNet</title></head><body><main>{card_html}</main></body></html>"
    );
    build_secured_response(
        StatusCode::NOT_FOUND,
        "text/html; charset=utf-8",
        discoverable,
        Body::from(doc),
    )
}

fn mime_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js" | "mjs") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("wasm") => "application/wasm",
        Some("txt") => "text/plain; charset=utf-8",
        Some("xml") => "application/xml; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[derive(Serialize)]
struct HealthResponse<'a> {
    status: &'a str,
    suite: &'a str,
    loopback_only: bool,
}

async fn healthz() -> Response<Body> {
    let payload = serde_json::to_vec(&HealthResponse {
        status: "ok",
        suite: "0x01-AGILE_HYBRID_PQC",
        loopback_only: true,
    })
    .unwrap_or_default();
    build_secured_response(
        StatusCode::OK,
        "application/json; charset=utf-8",
        false,
        Body::from(payload),
    )
}

async fn get_console_state(State(state): State<AppState>) -> impl IntoResponse {
    let cs = state.console.lock().expect("console mutex").clone();
    if cs.tombstone_404 {
        return tombstone_response(cs.discoverable);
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
struct PakeVerifyReq {
    code: String,
}

#[derive(Serialize)]
struct PakeVerifyResp {
    ok: bool,
    session_proof: Option<String>,
    cell_bytes: usize,
    error: Option<String>,
}

async fn verify_pake_code(
    State(state): State<AppState>,
    Json(req): Json<PakeVerifyReq>,
) -> impl IntoResponse {
    let trimmed = req.code.trim().to_ascii_uppercase();
    if trimmed.is_empty() || trimmed.len() > 64 {
        return (
            StatusCode::BAD_REQUEST,
            Json(PakeVerifyResp {
                ok: false,
                session_proof: None,
                cell_bytes: CELL_SIZE,
                error: Some("Access Code must be 1-64 characters".to_string()),
            }),
        );
    }

    let verifier = Arc::clone(&state.pake_verifier);
    let candidate = Zeroizing::new(trimmed);
    let result = tokio::task::spawn_blocking(move || {
        let derived = derive_argon2id_key(candidate.as_bytes(), PAKE_SALT, PAKE_M_COST_KIB)
            .map_err(|e| e)?;
        let matches = bool::from(derived.as_slice().ct_eq(&verifier[..]));
        if !matches {
            return Ok::<Option<String>, String>(None);
        }
        let proof = hkdf_sha384_32(b"pastanet-session-v1", derived.as_ref(), b"pake-unlock")?;
        Ok(Some(hex::encode(&proof[..16])))
    })
    .await;

    match result {
        Ok(Ok(Some(session_proof))) => (
            StatusCode::OK,
            Json(PakeVerifyResp {
                ok: true,
                session_proof: Some(session_proof),
                cell_bytes: CELL_SIZE,
                error: None,
            }),
        ),
        Ok(Ok(None)) => (
            StatusCode::UNAUTHORIZED,
            Json(PakeVerifyResp {
                ok: false,
                session_proof: None,
                cell_bytes: CELL_SIZE,
                error: Some("Access Code mismatch".to_string()),
            }),
        ),
        _ => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(PakeVerifyResp {
                ok: false,
                session_proof: None,
                cell_bytes: CELL_SIZE,
                error: Some("PAKE verification unavailable".to_string()),
            }),
        ),
    }
}

#[derive(Deserialize)]
struct QrSvgReq {
    payload: String,
    label: Option<String>,
}

#[derive(Serialize)]
struct QrSvgResp {
    ok: bool,
    svg: Option<String>,
    error: Option<String>,
}

async fn generate_qr_svg(Json(req): Json<QrSvgReq>) -> impl IntoResponse {
    let trimmed = req.payload.trim();
    if trimmed.is_empty() || trimmed.len() > 512 {
        return (
            StatusCode::BAD_REQUEST,
            Json(QrSvgResp {
                ok: false,
                svg: None,
                error: Some("QR payload must be 1-512 bytes".to_string()),
            }),
        );
    }
    let label = req
        .label
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("PastaNet QR");
    let svg = render_qr_svg(trimmed, label, "pn-api-qr");
    (
        StatusCode::OK,
        Json(QrSvgResp {
            ok: true,
            svg: Some(svg),
            error: None,
        }),
    )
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
        return tombstone_response(discoverable);
    }

    if file_name == "robots.txt" {
        if !discoverable {
            return build_secured_response(
                StatusCode::OK,
                "text/plain; charset=utf-8",
                false,
                Body::from("User-agent: *\nDisallow: /\n"),
            );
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
        return build_secured_response(
            StatusCode::OK,
            "text/plain; charset=utf-8",
            true,
            Body::from(body_bytes),
        );
    }

    let full_path = state.static_dir.join(file_name);
    let read_res = tokio::task::spawn_blocking(move || std::fs::read(&full_path)).await;
    match read_res {
        Ok(Ok(bytes)) => {
            build_secured_response(StatusCode::OK, content_type, discoverable, Body::from(bytes))
        }
        _ => (StatusCode::NOT_FOUND, "Static asset missing").into_response(),
    }
}

fn sanitize_site_relpath(raw: &str) -> Option<PathBuf> {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("%2e") || lower.contains("%2f") || lower.contains("%5c") || raw.contains('\\') || raw.contains('\0') {
        return None;
    }
    let trimmed = raw.trim_start_matches('/');
    let rel_str = if trimmed.is_empty() {
        "index.html".to_string()
    } else if trimmed.ends_with('/') {
        format!("{trimmed}index.html")
    } else {
        trimmed.to_string()
    };
    let rel = PathBuf::from(&rel_str);
    if rel.as_os_str().is_empty() {
        return None;
    }
    for comp in rel.components() {
        match comp {
            Component::Normal(_) => {}
            _ => return None,
        }
    }
    Some(rel)
}

async fn serve_mounted_site(State(state): State<AppState>, uri: Uri) -> impl IntoResponse {
    let (tombstone_404, discoverable) = {
        let cs = state.console.lock().expect("console mutex");
        (cs.tombstone_404, cs.discoverable)
    };
    if tombstone_404 {
        return tombstone_response(discoverable);
    }
    let Some(site_root) = state.site_dir.clone() else {
        return (StatusCode::NOT_FOUND, "No mounted site directory configured").into_response();
    };
    let Some(rel) = sanitize_site_relpath(uri.path()) else {
        return (StatusCode::BAD_REQUEST, "Invalid site path").into_response();
    };

    let io_res = tokio::task::spawn_blocking(move || {
        let canon_root = std::fs::canonicalize(&site_root).ok()?;
        let mut target = canon_root.join(&rel);
        if target.is_dir() {
            target = target.join("index.html");
        }
        let canon_target = std::fs::canonicalize(&target).ok()?;
        if !canon_target.starts_with(&canon_root) || !canon_target.is_file() {
            return None;
        }
        let mime = mime_for_path(&canon_target);
        let bytes = std::fs::read(&canon_target).ok()?;
        Some((mime, bytes))
    })
    .await;

    match io_res {
        Ok(Some((mime, bytes))) => {
            build_secured_response(StatusCode::OK, mime, discoverable, Body::from(bytes))
        }
        _ => (StatusCode::NOT_FOUND, "Site file not found").into_response(),
    }
}

fn parse_http_upstream_response(raw: &[u8]) -> Option<(StatusCode, String, Vec<u8>)> {
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&raw[..split]).ok()?;
    let body = raw[split + 4..].to_vec();
    let mut lines = head.split("\r\n");
    let status_line = lines.next()?;
    let status_code: u16 = status_line.split_whitespace().nth(1)?.parse().ok()?;
    let status = StatusCode::from_u16(status_code).ok()?;
    let mut content_type = "application/octet-stream".to_string();
    for line in lines {
        if let Some((name, val)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-type") {
                content_type = val.trim().to_string();
            }
        }
    }
    Some((status, content_type, body))
}

async fn proxy_internal_upstream(State(state): State<AppState>, uri: Uri) -> impl IntoResponse {
    let (tombstone_404, discoverable) = {
        let cs = state.console.lock().expect("console mutex");
        (cs.tombstone_404, cs.discoverable)
    };
    if tombstone_404 {
        return tombstone_response(discoverable);
    }
    let Some(upstream) = state.upstream_addr.clone() else {
        return (StatusCode::BAD_GATEWAY, "No PASTANET_UPSTREAM configured").into_response();
    };

    let path_q = uri.path_and_query().map(|pq| pq.as_str()).unwrap_or("/");
    if !path_q.starts_with('/') || path_q.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return (StatusCode::BAD_REQUEST, "Invalid upstream path").into_response();
    }

    let req_bytes = format!(
        "GET {path_q} HTTP/1.0\r\nHost: {upstream}\r\nConnection: close\r\n\r\n"
    );

    let io = tokio::time::timeout(Duration::from_secs(5), async {
        let mut stream = TcpStream::connect(&upstream).await?;
        stream.write_all(req_bytes.as_bytes()).await?;
        stream.shutdown().await?;
        let mut buf = Vec::new();
        stream.take(MAX_UPSTREAM_BYTES + 1).read_to_end(&mut buf).await?;
        Ok::<Vec<u8>, std::io::Error>(buf)
    })
    .await;

    let raw = match io {
        Ok(Ok(bytes)) if (bytes.len() as u64) <= MAX_UPSTREAM_BYTES => bytes,
        _ => return (StatusCode::BAD_GATEWAY, "Upstream unreachable or response too large").into_response(),
    };

    match parse_http_upstream_response(&raw) {
        Some((status, content_type, body)) => {
            build_secured_response(status, &content_type, discoverable, Body::from(body))
        }
        None => (StatusCode::BAD_GATEWAY, "Malformed upstream HTTP response").into_response(),
    }
}

/// Builds the lean PastaNet Axum router.
pub fn build_router(state: AppState) -> Router {
    let site_router = Router::new()
        .route("/", get(serve_mounted_site))
        .route("/*path", get(serve_mounted_site));
    let upstream_router = Router::new()
        .route("/", get(proxy_internal_upstream))
        .route("/*path", get(proxy_internal_upstream));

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
        .route("/api/pake/verify", post(verify_pake_code))
        .route("/api/qr/svg", post(generate_qr_svg))
        .route("/api/ddos/verify", post(check_ddos_burst))
        .route("/api/vanity/verify", post(check_vanity_uri))
        .nest("/site", site_router)
        .nest("/upstream", upstream_router)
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
        assert!(health.headers().contains_key(header::CONTENT_SECURITY_POLICY));
        assert!(health.headers().contains_key("permissions-policy"));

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
        let blocked_body = axum::body::to_bytes(blocked.into_body(), 8192)
            .await
            .expect("bytes");
        assert!(String::from_utf8_lossy(&blocked_body).contains("Showcase Expired"));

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
        assert!(html_resp.headers().contains_key(header::CONTENT_SECURITY_POLICY));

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

    #[tokio::test]
    async fn pake_argon2id_verify_and_qr_svg_endpoint() {
        let mut state = AppState::default();
        state.pake_verifier = Arc::new(derive_pake_verifier("A1B2C3"));
        let app = build_router(state);

        let ok_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/pake/verify")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"code":"a1b2c3"}"#))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(ok_resp.status(), StatusCode::OK);
        let ok_body = axum::body::to_bytes(ok_resp.into_body(), 4096)
            .await
            .expect("bytes");
        let parsed: serde_json::Value = serde_json::from_slice(&ok_body).expect("json");
        assert_eq!(parsed["ok"], true);
        assert_eq!(parsed["cell_bytes"], CELL_SIZE);
        assert!(parsed["session_proof"].as_str().is_some_and(|s| s.len() == 32));

        let bad_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/pake/verify")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"code":"WRONG1"}"#))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(bad_resp.status(), StatusCode::UNAUTHORIZED);

        let qr_resp = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/qr/svg")
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(r#"{"payload":"https://github.com/Pastarafian/pastanet","label":"Repo QR"}"#))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(qr_resp.status(), StatusCode::OK);
        let qr_body = axum::body::to_bytes(qr_resp.into_body(), 32768)
            .await
            .expect("bytes");
        let qr_json: serde_json::Value = serde_json::from_slice(&qr_body).expect("json");
        assert_eq!(qr_json["ok"], true);
        assert!(qr_json["svg"].as_str().is_some_and(|s| s.contains("<svg") && s.contains(">Repo QR</title>")));
    }

    #[tokio::test]
    async fn mounted_site_dir_serves_files_and_blocks_traversal() {
        let base = std::env::temp_dir().join(format!("pastanet_site_mount_{}", std::process::id()));
        let site = base.join("www");
        std::fs::create_dir_all(&site).expect("mkdir site");
        std::fs::write(base.join("secret.txt"), b"outside").expect("write outside");
        std::fs::write(site.join("index.html"), b"<h1>Mounted Private Site</h1>").expect("write idx");
        std::fs::write(site.join("sub.txt"), b"hello-sub").expect("write sub");

        let mut state = AppState::default();
        state.site_dir = Some(site.clone());
        let app = build_router(state);

        let root_resp = app
            .clone()
            .oneshot(Request::builder().uri("/site").body(Body::empty()).expect("req"))
            .await
            .expect("resp");
        assert_eq!(root_resp.status(), StatusCode::OK);
        let root_body = axum::body::to_bytes(root_resp.into_body(), 4096)
            .await
            .expect("bytes");
        assert!(String::from_utf8_lossy(&root_body).contains("Mounted Private Site"));

        let sub_resp = app
            .clone()
            .oneshot(Request::builder().uri("/site/sub.txt").body(Body::empty()).expect("req"))
            .await
            .expect("resp");
        assert_eq!(sub_resp.status(), StatusCode::OK);
        assert_eq!(
            sub_resp.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()),
            Some("text/plain; charset=utf-8")
        );

        let trav_resp = app
            .clone()
            .oneshot(Request::builder().uri("/site/../secret.txt").body(Body::empty()).expect("req"))
            .await
            .expect("resp");
        assert!(trav_resp.status() == StatusCode::BAD_REQUEST || trav_resp.status() == StatusCode::NOT_FOUND);

        let _ = app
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
        let tomb_site = app
            .oneshot(Request::builder().uri("/site/sub.txt").body(Body::empty()).expect("req"))
            .await
            .expect("resp");
        assert_eq!(tomb_site.status(), StatusCode::NOT_FOUND);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn upstream_reverse_proxy_forwards_loopback_container() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock upstream");
        let addr = listener.local_addr().expect("local_addr");
        let srv = tokio::spawn(async move {
            if let Ok((mut sock, _)) = listener.accept().await {
                let mut req_buf = [0u8; 512];
                let _ = sock.read(&mut req_buf).await;
                let req_str = String::from_utf8_lossy(&req_buf);
                let body = if req_str.starts_with("GET /hello") {
                    "{\"upstream\":\"hello-world\"}"
                } else {
                    "{\"upstream\":\"root\"}"
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.shutdown().await;
            }
        });

        let mut state = AppState::default();
        state.upstream_addr = Some(addr.to_string());
        let app = build_router(state);

        let proxied = app
            .oneshot(Request::builder().uri("/upstream/hello").body(Body::empty()).expect("req"))
            .await
            .expect("resp");
        assert_eq!(proxied.status(), StatusCode::OK);
        assert!(proxied.headers().contains_key(header::CONTENT_SECURITY_POLICY));
        assert_eq!(
            proxied.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()),
            Some("application/json")
        );
        let bytes = axum::body::to_bytes(proxied.into_body(), 4096)
            .await
            .expect("bytes");
        assert_eq!(&bytes[..], br#"{"upstream":"hello-world"}"#);

        let _ = srv.await;
    }

    #[test]
    fn container_bridge_bind_allows_rfc1918_only_in_container_and_never_wildcard() {
        let wildcard = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 4190);
        assert!(validate_container_bridge_bind(wildcard, false).is_err());
        assert!(validate_container_bridge_bind(wildcard, true).is_err());

        let rfc1918 = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(172, 17, 0, 2)), 4190);
        assert!(validate_container_bridge_bind(rfc1918, false).is_err());
        assert!(validate_container_bridge_bind(rfc1918, true).is_ok());

        let public_ip = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)), 4190);
        assert!(validate_container_bridge_bind(public_ip, true).is_err());

        let hosts_sample = "127.0.0.1\tlocalhost\n172.17.0.2\tc5b24224d1af\n8.8.8.8\tc5b24224d1af\n";
        let ips = detect_container_private_ipv4s("c5b24224d1af\n", hosts_sample);
        assert_eq!(ips, vec![Ipv4Addr::new(172, 17, 0, 2)]);
    }
}
