#![forbid(unsafe_code)]
//! Suite 0x01 AGILE_HYBRID_PQC cryptographic envelope, jittered ~30s 16 KB ratchet,
//! 5-zone mesh defense, and self-certifying PQC `.pasta` vanity URIs.

pub mod mesh;
pub mod ratchet;
pub mod suite01_hybrid;
pub mod vanity;
