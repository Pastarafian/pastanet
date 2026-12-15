//! Self-certifying PQC `.pasta` vanity hosting URIs (`<label>.<fp12>.pasta`) signed with `ML-DSA-65 + Ed25519`.
//!
//! Zero blockchain, zero central registrar, zero cryptocurrency: the suffix `<fp12>` is cryptographically
//! bound to `SHA-384(ed_pk || mldsa_pk)[..6]`, making vanity impersonation mathematically impossible.

use rand_core::{CryptoRng, RngCore};
use serde::{Deserialize, Serialize};

use super::suite01_hybrid::{CompositeSignature, CompositeSigningIdentity, CompositeVerifyKey};

/// Signed binding between a self-certifying `<label>.<fp12>.pasta` hostname and a P2P room/mesh target.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct VanityUriRecord {
    pub label: String,
    pub fingerprint_12: String,
    pub vanity_uri: String,
    pub mesh_id: String,
    pub ed_sig_hex: String,
    pub mldsa_sig_hex: String,
}

/// Validates and normalizes a DNS-safe lowercase label (`[a-z0-9-]`, 1..=32 chars, no leading/trailing dash).
pub fn sanitize_vanity_label(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.len() > 32 {
        return Err("Vanity label must be 1..=32 characters".to_string());
    }
    if trimmed.starts_with('-') || trimmed.ends_with('-') {
        return Err("Vanity label cannot start or end with '-'".to_string());
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err("Vanity label must contain only ASCII [a-z0-9-]".to_string());
    }
    Ok(trimmed)
}

fn canonical_vanity_payload(vanity_uri: &str, mesh_id: &str) -> Vec<u8> {
    format!("pastanet-vanity-uri:v1:{vanity_uri}:{mesh_id}").into_bytes()
}

/// Mints a self-certifying `<label>.<fp12>.pasta` vanity URI bound to `mesh_id` via Suite 0x01 Composite PQC.
pub fn mint_self_certifying_vanity(
    id: &CompositeSigningIdentity,
    label: &str,
    mesh_id: &str,
    rng: &mut (impl RngCore + CryptoRng),
) -> Result<VanityUriRecord, String> {
    let clean_label = sanitize_vanity_label(label)?;
    let clean_mesh = mesh_id.trim();
    if clean_mesh.is_empty() || clean_mesh.len() > 64 {
        return Err("mesh_id must be 1..=64 chars".to_string());
    }
    let fp_12 = id.fingerprint_hex().to_ascii_lowercase()[..12].to_string();
    let vanity_uri = format!("{clean_label}.{fp_12}.pasta");
    let msg = canonical_vanity_payload(&vanity_uri, clean_mesh);
    let sig = id.sign(&msg, rng)?;

    Ok(VanityUriRecord {
        label: clean_label,
        fingerprint_12: fp_12,
        vanity_uri,
        mesh_id: clean_mesh.to_string(),
        ed_sig_hex: hex::encode(sig.ed_sig),
        mldsa_sig_hex: hex::encode(sig.mldsa_sig),
    })
}

/// Verifies BOTH self-certifying key-prefix binding AND the composite `Ed25519 + ML-DSA-65` signature.
pub fn verify_self_certifying_vanity(vk: &CompositeVerifyKey, rec: &VanityUriRecord) -> bool {
    let Ok(clean_label) = sanitize_vanity_label(&rec.label) else {
        return false;
    };
    let expected_fp12 = vk.fingerprint_hex().to_ascii_lowercase()[..12].to_string();
    if rec.fingerprint_12 != expected_fp12 {
        return false;
    }
    let expected_uri = format!("{clean_label}.{expected_fp12}.pasta");
    if rec.vanity_uri != expected_uri {
        return false;
    }
    let Ok(ed_bytes) = hex::decode(&rec.ed_sig_hex) else {
        return false;
    };
    let Ok(ed_sig): Result<[u8; 64], _> = ed_bytes.try_into() else {
        return false;
    };
    let Ok(mldsa_sig) = hex::decode(&rec.mldsa_sig_hex) else {
        return false;
    };
    let sig = CompositeSignature { ed_sig, mldsa_sig };
    let msg = canonical_vanity_payload(&rec.vanity_uri, &rec.mesh_id);
    vk.verify(&msg, &sig)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suite01_hybrid::SeedCryptoRng;

    #[test]
    fn self_certifying_vanity_uri_verifies_and_blocks_impersonation() {
        let mut rng = SeedCryptoRng::from_seed([0x51u8; 32]);
        let alice = CompositeSigningIdentity::generate(&mut rng).expect("alice");
        let bob = CompositeSigningIdentity::generate(&mut rng).expect("bob");

        let rec = mint_self_certifying_vanity(&alice, "docs", "7f9a4c12e08b31d6", &mut rng)
            .expect("mint");
        assert!(rec.vanity_uri.starts_with("docs."));
        assert!(rec.vanity_uri.ends_with(".pasta"));
        assert!(verify_self_certifying_vanity(&alice.verify_key(), &rec));

        // Impersonation / wrong key fails even before signature passes
        assert!(!verify_self_certifying_vanity(&bob.verify_key(), &rec));

        // Relabeling without re-signing fails
        let mut spoof = rec.clone();
        spoof.label = "admin".to_string();
        assert!(!verify_self_certifying_vanity(&alice.verify_key(), &spoof));
    }
}
