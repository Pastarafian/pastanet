#![deny(unsafe_code)]
//! Standalone `wasm32-unknown-unknown` library with zero JS import shims and JSON buffer ABI.
//! All 6 sibling core workspace crates enforce `#![forbid(unsafe_code)]`; this WASM FFI boundary
//! uses `#![deny(unsafe_code)]` solely on the 4 `#[no_mangle]` ABI entrypoints (`0` unsafe blocks).

use std::sync::{Mutex, OnceLock};

use pastanet_algos::fano_burst::{fano_factor, recommend_pow_bits};
use pastanet_algos::keyed_fastcdc::chunk_keyed_fastcdc;
use pastanet_algos::rans_codec::{compress_frame, decompress_frame};
use pastanet_algos::shamir_gf256::split_secret;
use pastanet_algos::suurballe_paths::{find_disjoint_paths, MeshEdge};
use pastanet_core::ratchet::RatchetSession;
use pastanet_core::suite01_hybrid::{CompositeSigningIdentity, HybridKemKeypair, SeedCryptoRng};
use pastanet_core::vanity::{mint_self_certifying_vanity, verify_self_certifying_vanity};
use pasta_ui::render_qr_svg;
use serde::{Deserialize, Serialize};

struct WasmIo {
    input: Vec<u8>,
    output: Vec<u8>,
}

static IO_STATE: OnceLock<Mutex<WasmIo>> = OnceLock::new();

fn io_state() -> &'static Mutex<WasmIo> {
    IO_STATE.get_or_init(|| {
        Mutex::new(WasmIo {
            input: Vec::new(),
            output: Vec::new(),
        })
    })
}

fn parse_seed32(hex_seed: Option<&str>) -> [u8; 32] {
    let mut seed = [0x42u8; 32];
    if let Some(s) = hex_seed {
        if let Ok(decoded) = hex::decode(s.trim()) {
            let take = decoded.len().min(32);
            seed[..take].copy_from_slice(&decoded[..take]);
        }
    }
    seed
}

#[derive(Deserialize)]
struct DispatchRequest {
    op: String,
    seed_hex: Option<String>,
    text: Option<String>,
    label: Option<String>,
    mesh_id: Option<String>,
    counts: Option<Vec<u64>>,
}

#[derive(Serialize)]
struct DispatchResponse {
    ok: bool,
    op: String,
    suite: &'static str,
    summary: String,
    extra: Option<String>,
}

/// Pure-Rust dispatcher callable both directly in Rust tests and across the WASM boundary.
pub fn dispatch_json(req_json: &str) -> String {
    let req: DispatchRequest = match serde_json::from_str(req_json) {
        Ok(r) => r,
        Err(e) => {
            return serde_json::to_string(&DispatchResponse {
                ok: false,
                op: "parse".to_string(),
                suite: "0x01-AGILE_HYBRID_PQC",
                summary: format!("Invalid JSON request: {e}"),
                extra: None,
            })
            .expect("json serialize")
        }
    };

    let seed = parse_seed32(req.seed_hex.as_deref());
    let mut rng = SeedCryptoRng::from_seed(seed);

    let resp = match req.op.as_str() {
        "status" => DispatchResponse {
            ok: true,
            op: req.op,
            suite: "0x01-AGILE_HYBRID_PQC",
            summary: "Rust-WASM live (ML-KEM-768 + ML-DSA-65 + Argon2id + XChaCha20)".to_string(),
            extra: Some("pastanet-wasm v0.1.0 (lean core)".to_string()),
        },
        "ratchet_hop" => {
            let peer = HybridKemKeypair::generate(&mut rng).expect("kem");
            let mut session = RatchetSession::from_shared_secret(seed).expect("session");
            let _rk = session
                .step_hybrid_epoch(&peer.public_bundle(), &mut rng)
                .expect("step");
            DispatchResponse {
                ok: true,
                op: req.op,
                suite: "0x01-AGILE_HYBRID_PQC",
                summary: format!(
                    "Rust-WASM Ratchet Epoch #{} | Jitter Timer: {}s | Key Tag: {}... (prior zeroized)",
                    session.epoch,
                    session.jitter_timer_sec,
                    session.epoch_tag_hex()
                ),
                extra: Some(session.jitter_timer_sec.to_string()),
            }
        }
        "shamir_split" => {
            let entropy = vec![0x5Au8; 64];
            let shares = split_secret(seed.as_slice(), 3, 5, &entropy).expect("split");
            DispatchResponse {
                ok: true,
                op: req.op,
                suite: "0x01-AGILE_HYBRID_PQC",
                summary: format!(
                    "Rust-WASM Shamir 3-of-5 GF(256): k1={} k2={} k3={}",
                    hex::encode(&shares[0].data[..4]),
                    hex::encode(&shares[2].data[..4]),
                    hex::encode(&shares[4].data[..4])
                ),
                extra: None,
            }
        }
        "fano_analyze" => {
            let counts = req.counts.unwrap_or_else(|| vec![10, 11, 9, 10, 12, 10, 9]);
            let f = fano_factor(&counts);
            let bits = recommend_pow_bits(&counts);
            DispatchResponse {
                ok: true,
                op: req.op,
                suite: "0x01-AGILE_HYBRID_PQC",
                summary: format!("Rust-WASM Fano F={f:.2} -> Stateless Argon2id/SHA384 PoW={bits} bits"),
                extra: Some(bits.to_string()),
            }
        }
        "vanity_sign_pasta" => {
            let lbl = req.label.as_deref().unwrap_or("docs");
            let mesh = req.mesh_id.as_deref().unwrap_or("7f9a4c12e08b31d6");
            let id = CompositeSigningIdentity::generate(&mut rng).expect("id");
            match mint_self_certifying_vanity(&id, lbl, mesh, &mut rng) {
                Ok(rec) => {
                    let verified = verify_self_certifying_vanity(&id.verify_key(), &rec);
                    DispatchResponse {
                        ok: verified,
                        op: req.op,
                        suite: "0x01-AGILE_HYBRID_PQC",
                        summary: format!(
                            "https://{} -> #{} (VERIFIED ML-DSA-65+Ed25519)",
                            rec.vanity_uri, rec.mesh_id
                        ),
                        extra: Some(rec.vanity_uri),
                    }
                }
                Err(err) => DispatchResponse {
                    ok: false,
                    op: req.op,
                    suite: "0x01-AGILE_HYBRID_PQC",
                    summary: err,
                    extra: None,
                },
            }
        }
        "fastcdc_dedup_demo" => {
            let payload = req.text.unwrap_or_else(|| "pastanet-static-bundle-sample".repeat(48));
            let chunks = chunk_keyed_fastcdc(payload.as_bytes(), &seed, 128, 256, 1024);
            DispatchResponse {
                ok: true,
                op: req.op,
                suite: "0x01-AGILE_HYBRID_PQC",
                summary: format!(
                    "Rust-WASM Keyed FastCDC: {} chunk(s), first_id={}",
                    chunks.len(),
                    chunks.first().map(|c| hex::encode(&c.keyed_id[..6])).unwrap_or_default()
                ),
                extra: None,
            }
        }
        "rans_demo" => {
            let sample = b"pastanet-rans-16kb-padded-cell-sample-".repeat(24);
            let comp = compress_frame(&sample);
            let dec = decompress_frame(&comp).expect("rans decode");
            DispatchResponse {
                ok: dec == sample,
                op: req.op,
                suite: "0x01-AGILE_HYBRID_PQC",
                summary: format!("Order-0 rANS: {} -> {} bytes (lossless verified)", sample.len(), comp.len()),
                extra: None,
            }
        }
        "suurballe_demo" => {
            let trap = vec![
                MeshEdge { from: 0, to: 1, cost: 1 },
                MeshEdge { from: 1, to: 2, cost: 1 },
                MeshEdge { from: 2, to: 3, cost: 1 },
                MeshEdge { from: 1, to: 3, cost: 5 },
                MeshEdge { from: 0, to: 2, cost: 5 },
            ];
            let pair = find_disjoint_paths(4, &trap, 0, 3);
            DispatchResponse {
                ok: pair.is_some(),
                op: req.op,
                suite: "0x01-AGILE_HYBRID_PQC",
                summary: match pair {
                    Some((a, b)) => format!("Suurballe disjoint paths: {:?} & {:?}", a, b),
                    None => "No disjoint paths found".to_string(),
                },
                extra: None,
            }
        }
        "qr_svg" => {
            let payload = req.text.as_deref().unwrap_or("https://pastarafian.org/pastanet/");
            let label = req.label.as_deref().unwrap_or("Rust-WASM QR Code");
            let svg = render_qr_svg(payload, label, "pn-wasm-qr");
            DispatchResponse {
                ok: true,
                op: req.op,
                suite: "0x01-AGILE_HYBRID_PQC",
                summary: "Rendered pure-Rust ISO/IEC 18004 SVG QR".to_string(),
                extra: Some(svg),
            }
        }
        other => DispatchResponse {
            ok: false,
            op: other.to_string(),
            suite: "0x01-AGILE_HYBRID_PQC",
            summary: format!("Unsupported WASM op: {other}"),
            extra: None,
        },
    };
    serde_json::to_string(&resp).expect("json serialize")
}

/// Allocates input buffer inside WASM linear memory for JS caller to write UTF-8 JSON.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn wasm_alloc_input(len: usize) -> usize {
    let mut guard = io_state().lock().expect("io lock");
    guard.input.resize(len, 0);
    guard.input.as_mut_ptr() as usize
}

/// Executes `dispatch_json` over the written input buffer and returns output byte length.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn wasm_invoke() -> usize {
    let mut guard = io_state().lock().expect("io lock");
    let req = String::from_utf8_lossy(&guard.input).to_string();
    let res = dispatch_json(&req);
    guard.output = res.into_bytes();
    guard.output.len()
}

/// Returns pointer to last output buffer.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn wasm_output_ptr() -> usize {
    let guard = io_state().lock().expect("io lock");
    guard.output.as_ptr() as usize
}

/// Returns byte length of last output buffer.
#[allow(unsafe_code)]
#[no_mangle]
pub extern "C" fn wasm_output_len() -> usize {
    let guard = io_state().lock().expect("io lock");
    guard.output.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_dispatcher_exercises_lean_ops() {
        for op in [
            "status",
            "ratchet_hop",
            "shamir_split",
            "fano_analyze",
            "vanity_sign_pasta",
            "fastcdc_dedup_demo",
            "rans_demo",
            "suurballe_demo",
            "qr_svg",
        ] {
            let req = format!("{{\"op\":\"{op}\",\"seed_hex\":\"0123456789abcdef\"}}");
            let raw = dispatch_json(&req);
            assert!(raw.contains("\"ok\":true"), "failed op={op}: {raw}");
        }
    }
}
