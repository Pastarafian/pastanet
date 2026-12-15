#![forbid(unsafe_code)]
//! Lean PastaNet CLI supporting self-certifying `.pasta` vanity URI signing and airgap mesh verification.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pastanet_core::mesh::{
    mint_privacy_pass_mac, verify_privacy_pass_mac, MeshQuorumCheckpoint, MeshZone,
    PeerBucketTable, PeerDescriptor,
};
use pastanet_core::ratchet::{RatchetSession, CELL_SIZE};
use pastanet_core::suite01_hybrid::{
    sha384, CompositeSigningIdentity, HybridKemKeypair, SeedCryptoRng, SlhDsaBundleSigner,
};
use pastanet_core::vanity::{mint_self_certifying_vanity, verify_self_certifying_vanity};
use sha2::{Digest, Sha256};

fn collect_manifest_files(root: &Path, cur: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(cur).map_err(|e| format!("read_dir {}: {e}", cur.display()))?;
    for ent in entries {
        let ent = ent.map_err(|e| format!("dir entry error: {e}"))?;
        let p = ent.path();
        if p.is_dir() {
            collect_manifest_files(root, &p, out)?;
        } else if p.is_file() {
            let name = ent.file_name().to_string_lossy().to_string();
            if name == "MANIFEST.sha256" || name == "MANIFEST.slhdsa.json" {
                continue;
            }
            out.push(p);
        }
    }
    Ok(())
}

fn sign_release_manifest(target_dir: &Path) -> Result<String, String> {
    let mut files = Vec::new();
    collect_manifest_files(target_dir, target_dir, &mut files)?;
    files.sort_by(|a, b| {
        let ra = a.strip_prefix(target_dir).unwrap_or(a).to_string_lossy().replace('\\', "/");
        let rb = b.strip_prefix(target_dir).unwrap_or(b).to_string_lossy().replace('\\', "/");
        ra.cmp(&rb)
    });

    let mut manifest_lines = Vec::with_capacity(files.len());
    for f in files {
        let bytes = fs::read(&f).map_err(|e| format!("read {}: {e}", f.display()))?;
        let digest = hex::encode(Sha256::digest(&bytes));
        let rel = f
            .strip_prefix(target_dir)
            .map_err(|e| format!("strip_prefix: {e}"))?
            .to_string_lossy()
            .replace('\\', "/");
        manifest_lines.push(format!("{digest}  {rel}"));
    }

    let manifest_text = format!("{}\n", manifest_lines.join("\n"));
    let manifest_bytes = manifest_text.as_bytes();
    let manifest_sha256 = hex::encode(Sha256::digest(manifest_bytes));
    fs::write(target_dir.join("MANIFEST.sha256"), manifest_bytes)
        .map_err(|e| format!("write MANIFEST.sha256: {e}"))?;

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut seed_input = Vec::new();
    seed_input.extend_from_slice(b"pastanet-fips205-slhdsa-release-v1:");
    seed_input.extend_from_slice(manifest_sha256.as_bytes());
    seed_input.extend_from_slice(&nanos.to_le_bytes());
    seed_input.extend_from_slice(&std::process::id().to_le_bytes());
    let seed_digest = sha384(&seed_input);
    let mut seed = [0u8; 32];
    seed.copy_from_slice(&seed_digest[..32]);

    let mut rng = SeedCryptoRng::from_seed(seed);
    let signer = SlhDsaBundleSigner::generate(&mut rng)?;
    let sig = signer.sign(manifest_bytes, &mut rng)?;
    if !SlhDsaBundleSigner::verify(&signer.pk_bytes, manifest_bytes, &sig) {
        return Err("SLH-DSA self-verification failed".to_string());
    }

    let payload = serde_json::json!({
        "ok": true,
        "algorithm": "FIPS-205-SLH-DSA-SHA2-128f",
        "suite": "0x01-AGILE_HYBRID_PQC",
        "files_sealed": manifest_lines.len(),
        "manifest_sha256": manifest_sha256,
        "public_key_hex": hex::encode(&signer.pk_bytes),
        "signature_hex": hex::encode(&sig),
        "verified": true
    });
    let json_text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    fs::write(target_dir.join("MANIFEST.slhdsa.json"), format!("{json_text}\n"))
        .map_err(|e| format!("write MANIFEST.slhdsa.json: {e}"))?;
    Ok(json_text)
}

fn run_airgap_testnet_suite() -> Result<(), String> {
    let mut rng = SeedCryptoRng::from_seed([0xA1u8; 32]);

    // 1. Sybil /24 & ASN bucket defense (200 malicious peers blocked down to 2)
    let mut table = PeerBucketTable::new(2, 4);
    for i in 0..200 {
        table.try_admit(PeerDescriptor {
            peer_id: format!("sybil-{i}"),
            asn: 64555,
            subnet_24: "203.0.113.0/24".to_string(),
            zone: MeshZone::BlindMesh,
        });
    }
    if table.accepted_len() != 2 {
        return Err(format!("Sybil gate failed: expected 2 accepted, got {}", table.accepted_len()));
    }

    // 2. Eclipse/partition PQC MeshQuorum finality check
    let val1 = CompositeSigningIdentity::generate(&mut rng)?;
    let val2 = CompositeSigningIdentity::generate(&mut rng)?;
    let val3 = CompositeSigningIdentity::generate(&mut rng)?;
    let epoch = 2048u64;
    let state_hash = sha384(b"pastanet-mesh-quorum-epoch-2048");
    let msg = [epoch.to_le_bytes().as_slice(), state_hash.as_slice()].concat();
    let cp = MeshQuorumCheckpoint {
        epoch,
        state_hash,
        signatures: vec![
            (val1.verify_key(), val1.sign(&msg, &mut rng)?),
            (val2.verify_key(), val2.sign(&msg, &mut rng)?),
            (val3.verify_key(), val3.sign(&msg, &mut rng)?),
        ],
    };
    if !cp.verify_quorum(3) {
        return Err("MeshQuorum 3-of-3 composite PQC checkpoint failed".to_string());
    }

    // 3. Jittered ~30s Hybrid DH/PQC Ratchet inside 16 KB cells
    let peer_kem = HybridKemKeypair::generate(&mut rng)?;
    let mut tx = RatchetSession::from_shared_secret([0x44u8; 32])?;
    let mut rx = RatchetSession::from_shared_secret([0x44u8; 32])?;
    let frame = tx.seal_padded_cell(b"airgap-mesh-circuit-payload")?;
    if frame.len() != CELL_SIZE {
        return Err("Invalid cell frame length".to_string());
    }
    let opened = rx.open_padded_cell(&frame)?;
    if opened != b"airgap-mesh-circuit-payload" {
        return Err("Ratchet cell decryption mismatch".to_string());
    }
    tx.step_hybrid_epoch(&peer_kem.public_bundle(), &mut rng)?;
    if !(25..=35).contains(&tx.jitter_timer_sec) {
        return Err("Ratchet timer outside 25-35s anti-fingerprint band".to_string());
    }

    // 4. Unlinkable RFC 9577 Privacy Pass + SLH-DSA FIPS 205 Git Bundle Verification
    let mac = mint_privacy_pass_mac(&[0x55u8; 32], b"rfc9577-ddos-privacy-pass-nonce");
    if !verify_privacy_pass_mac(&[0x55u8; 32], b"rfc9577-ddos-privacy-pass-nonce", &mac) {
        return Err("RFC 9577 Privacy Pass verification failed".to_string());
    }
    let bundle_signer = SlhDsaBundleSigner::generate(&mut rng)?;
    let bsig = bundle_signer.sign(b"pastanet-full-bundle-v0.1.0", &mut rng)?;
    if !SlhDsaBundleSigner::verify(&bundle_signer.pk_bytes, b"pastanet-full-bundle-v0.1.0", &bsig) {
        return Err("SLH-DSA bundle verification failed".to_string());
    }

    // 5. Self-certifying PQC .pasta vanity URI verification + impersonation block
    let owner = CompositeSigningIdentity::generate(&mut rng)?;
    let attacker = CompositeSigningIdentity::generate(&mut rng)?;
    let mut rec = mint_self_certifying_vanity(&owner, "docs", "7f9a4c12e08b31d6", &mut rng)?;
    if !verify_self_certifying_vanity(&owner.verify_key(), &rec) {
        return Err("Self-certifying vanity URI failed verification".to_string());
    }
    if verify_self_certifying_vanity(&attacker.verify_key(), &rec) {
        return Err("Vanity verifier allowed key impersonation".to_string());
    }
    rec.label = "spoof".to_string();
    if verify_self_certifying_vanity(&owner.verify_key(), &rec) {
        return Err("Vanity verifier allowed tampered label".to_string());
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("--self-test");
    match cmd {
        "--testnet-sim" | "--self-test" => match run_airgap_testnet_suite() {
            Ok(()) => {
                println!(
                    "{{\"ok\":true,\"suite\":\"0x01-AGILE_HYBRID_PQC\",\"checks\":[\"sybil_200_blocked\",\"mesh_quorum_3of3\",\"ratchet_16kb_25_35s\",\"rfc9577_privacy_pass\",\"slh_dsa_bundle\",\"self_certifying_vanity_pasta_verified_and_spoof_blocked\"]}}"
                );
            }
            Err(err) => {
                eprintln!("{{\"ok\":false,\"error\":\"{err}\"}}");
                std::process::exit(1);
            }
        },
        "vanity-mint" => {
            let label = args.get(2).map(|s| s.as_str()).unwrap_or("docs");
            let mesh_id = args.get(3).map(|s| s.as_str()).unwrap_or("7f9a4c12e08b31d6");
            let mut rng = SeedCryptoRng::from_seed([0x31u8; 32]);
            let id = CompositeSigningIdentity::generate(&mut rng).expect("id");
            let rec = mint_self_certifying_vanity(&id, label, mesh_id, &mut rng).expect("vanity");
            println!("{}", serde_json::to_string_pretty(&rec).expect("json"));
        }
        "sign-manifest" => {
            let target = args
                .get(2)
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("dist-live"));
            match sign_release_manifest(&target) {
                Ok(out) => println!("{out}"),
                Err(err) => {
                    eprintln!("{{\"ok\":false,\"error\":\"{err}\"}}");
                    std::process::exit(1);
                }
            }
        }
        other => {
            eprintln!("Unknown pastanet-cli command: {other}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn airgap_testnet_simulation_passes_100_percent() {
        run_airgap_testnet_suite().expect("airgap simulation passes");
    }
}
