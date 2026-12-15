//! Five-zone zero-port mesh peer diversity, Dandelion++ relay, MeshQuorum finality & RFC 9577 Privacy Pass.

use std::collections::{HashMap, HashSet};

use hmac::{Hmac, Mac};
use sha2::Sha384;
use subtle::ConstantTimeEq;

use super::suite01_hybrid::{CompositeSignature, CompositeVerifyKey};

type HmacSha384 = Hmac<Sha384>;

/// The 5 zero-inbound-port transport zones in PastaNet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeshZone {
    WebRtc,
    BlindMesh,
    ArtiOnion,
    EmissaryI2p,
    HeadscaleCgnat,
}

impl MeshZone {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WebRtc => "Zone 0x01 WebRTC",
            Self::BlindMesh => "Zone 0x02 Blind Mesh (Dandelion++)",
            Self::ArtiOnion => "Zone 0x03 Arti Tor v3 .onion",
            Self::EmissaryI2p => "Zone 0x04 emissary I2P .b32.i2p",
            Self::HeadscaleCgnat => "Zone 0x05 Headscale CGNAT",
        }
    }
}

/// Candidate relay peer descriptor for Cuprate-style ASN /24 Sybil resistance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeerDescriptor {
    pub peer_id: String,
    pub asn: u32,
    pub subnet_24: String,
    pub zone: MeshZone,
}

/// Peer bucket table enforcing per-/24 subnet and per-ASN diversity caps to defeat Eclipse attacks.
pub struct PeerBucketTable {
    max_per_subnet: usize,
    max_per_asn: usize,
    subnet_counts: HashMap<String, usize>,
    asn_counts: HashMap<u32, usize>,
    accepted: Vec<PeerDescriptor>,
}

impl PeerBucketTable {
    pub fn new(max_per_subnet: usize, max_per_asn: usize) -> Self {
        Self {
            max_per_subnet,
            max_per_asn,
            subnet_counts: HashMap::new(),
            asn_counts: HashMap::new(),
            accepted: Vec::new(),
        }
    }

    pub fn try_admit(&mut self, peer: PeerDescriptor) -> bool {
        let s_cnt = self.subnet_counts.get(&peer.subnet_24).copied().unwrap_or(0);
        let a_cnt = self.asn_counts.get(&peer.asn).copied().unwrap_or(0);
        if s_cnt >= self.max_per_subnet || a_cnt >= self.max_per_asn {
            return false;
        }
        self.subnet_counts.insert(peer.subnet_24.clone(), s_cnt + 1);
        self.asn_counts.insert(peer.asn, a_cnt + 1);
        self.accepted.push(peer);
        true
    }

    pub fn accepted_len(&self) -> usize {
        self.accepted.len()
    }
}

/// Composite Suite 0x01 MeshQuorum checkpoint preventing eclipse/split-brain partitions.
pub struct MeshQuorumCheckpoint {
    pub epoch: u64,
    pub state_hash: [u8; 48],
    pub signatures: Vec<(CompositeVerifyKey, CompositeSignature)>,
}

impl MeshQuorumCheckpoint {
    /// Verifies quorum (`>= required_quorum` distinct validator fingerprints) over checkpoint state.
    pub fn verify_quorum(&self, required_quorum: usize) -> bool {
        if self.signatures.len() < required_quorum {
            return false;
        }
        let mut payload = Vec::with_capacity(56);
        payload.extend_from_slice(&self.epoch.to_le_bytes());
        payload.extend_from_slice(&self.state_hash);
        let mut seen = HashSet::new();
        let mut valid = 0usize;
        for (vk, sig) in &self.signatures {
            let key_id = vk.ed_pk;
            if seen.insert(key_id) && vk.verify(&payload, sig) {
                valid += 1;
            }
        }
        valid >= required_quorum
    }
}

/// Dandelion++ routing state (stem phase hops before fluff broadcast).
pub fn dandelion_should_fluff(entropy_byte: u8) -> bool {
    (entropy_byte % 10) == 0 // 10% fluff probability per stem hop -> avg 10 hops
}

/// Verifies a deterministic RFC 9577 Privacy Pass token using constant-time HMAC-SHA384.
pub fn mint_privacy_pass_mac(issuer_secret: &[u8; 32], unblinded_serial: &[u8]) -> [u8; 48] {
    let mut mac = HmacSha384::new_from_slice(issuer_secret).expect("HMAC key accepts any size");
    mac.update(b"pastanet-rfc9577-privacy-pass-v1");
    mac.update(unblinded_serial);
    let out = mac.finalize().into_bytes();
    let mut arr = [0u8; 48];
    arr.copy_from_slice(&out);
    arr
}

pub fn verify_privacy_pass_mac(
    issuer_secret: &[u8; 32],
    unblinded_serial: &[u8],
    presented_mac: &[u8; 48],
) -> bool {
    let expected = mint_privacy_pass_mac(issuer_secret, unblinded_serial);
    bool::from(expected.ct_eq(presented_mac))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suite01_hybrid::{sha384, CompositeSigningIdentity, SeedCryptoRng};

    #[test]
    fn sybil_200_peers_same_subnet_rejected() {
        let mut table = PeerBucketTable::new(2, 4);
        for i in 0..200 {
            table.try_admit(PeerDescriptor {
                peer_id: format!("sybil-{i}"),
                asn: 64512,
                subnet_24: "198.51.100.0/24".to_string(),
                zone: MeshZone::BlindMesh,
            });
        }
        assert_eq!(table.accepted_len(), 2);
    }

    #[test]
    fn mesh_quorum_and_privacy_pass_verify() {
        let mut rng = SeedCryptoRng::from_seed([0x99u8; 32]);
        let v1 = CompositeSigningIdentity::generate(&mut rng).expect("v1");
        let v2 = CompositeSigningIdentity::generate(&mut rng).expect("v2");
        let epoch = 1024u64;
        let state_hash = sha384(b"mesh-epoch-1024");
        let msg = [epoch.to_le_bytes().as_slice(), state_hash.as_slice()].concat();

        let cp = MeshQuorumCheckpoint {
            epoch,
            state_hash,
            signatures: vec![
                (v1.verify_key(), v1.sign(&msg, &mut rng).expect("s1")),
                (v2.verify_key(), v2.sign(&msg, &mut rng).expect("s2")),
            ],
        };
        assert!(cp.verify_quorum(2));
        assert!(!cp.verify_quorum(3));

        let secret = [0x33u8; 32];
        let mac = mint_privacy_pass_mac(&secret, b"pass-serial-abc");
        assert!(verify_privacy_pass_mac(&secret, b"pass-serial-abc", &mac));
        assert!(!verify_privacy_pass_mac(&secret, b"pass-tampered", &mac));
    }
}
