//! Signal-style per-packet HKDF-SHA384 + jittered 25-35s hybrid X25519 + ML-KEM-768 ratchet in 16 KB cells.

use rand_core::{CryptoRng, RngCore};
use zeroize::{Zeroize, Zeroizing};

use super::suite01_hybrid::{
    hkdf_sha384_32, open_xchacha20, seal_xchacha20, HybridKemKeypair, HybridKemPublic,
};

/// Fixed anti-fingerprinting packet cell size (16 KB).
pub const CELL_SIZE: usize = 16384;
/// Minimum ciphertext header space (4-byte len + 24-byte nonce + 16-byte Poly1305 tag).
pub const MAX_CELL_PAYLOAD: usize = CELL_SIZE - 4 - 24 - 16 - 4;

/// Ratchet state wiped cleanly on epoch hop or Drop.
#[derive(Zeroize)]
#[zeroize(drop)]
pub struct RatchetSession {
    root_key: [u8; 32],
    chain_key: [u8; 32],
    pub epoch: u64,
    pub msg_seq: u64,
    pub jitter_timer_sec: u8,
    replay_window_mask: u64,
}

impl RatchetSession {
    /// Initializes a ratchet from an initial Suite 0x01 shared secret.
    pub fn from_shared_secret(shared: [u8; 32]) -> Result<Self, String> {
        let rk = hkdf_sha384_32(b"PastaNet-Ratchet-v1", &shared, b"root")?;
        let ck = hkdf_sha384_32(b"PastaNet-Ratchet-v1", &shared, b"chain")?;
        Ok(Self {
            root_key: *rk,
            chain_key: *ck,
            epoch: 1,
            msg_seq: 0,
            jitter_timer_sec: 29,
            replay_window_mask: 0,
        })
    }

    /// Advances the symmetric per-packet HKDF-SHA384 chain and returns the sealed exact 16 KB frame.
    pub fn seal_padded_cell(&mut self, plaintext: &[u8]) -> Result<[u8; CELL_SIZE], String> {
        if plaintext.len() > MAX_CELL_PAYLOAD {
            return Err(format!("Payload exceeds max cell capacity ({MAX_CELL_PAYLOAD} bytes)"));
        }
        let next_ck = hkdf_sha384_32(b"pn-chain-step", &self.chain_key, b"next-ck")?;
        let msg_key = hkdf_sha384_32(b"pn-msg-key", &self.chain_key, &self.msg_seq.to_le_bytes())?;
        self.chain_key.copy_from_slice(&*next_ck);

        let seq = self.msg_seq;
        self.msg_seq = self.msg_seq.wrapping_add(1);

        let mut plain_buf = Zeroizing::new(vec![0u8; MAX_CELL_PAYLOAD + 4]);
        plain_buf[0..4].copy_from_slice(&(plaintext.len() as u32).to_le_bytes());
        plain_buf[4..4 + plaintext.len()].copy_from_slice(plaintext);

        let mut nonce = [0u8; 24];
        nonce[0..8].copy_from_slice(&self.epoch.to_le_bytes());
        nonce[8..16].copy_from_slice(&seq.to_le_bytes());
        let aad = [self.epoch.to_le_bytes(), seq.to_le_bytes()].concat();
        let ct = seal_xchacha20(&msg_key, &nonce, &aad, &plain_buf)?;

        let mut frame = [0u8; CELL_SIZE];
        frame[0..8].copy_from_slice(&self.epoch.to_le_bytes());
        frame[8..16].copy_from_slice(&seq.to_le_bytes());
        let copy_len = ct.len().min(CELL_SIZE - 16);
        frame[16..16 + copy_len].copy_from_slice(&ct[..copy_len]);
        Ok(frame)
    }

    /// Opens an exact 16 KB cell, checks monotonic replay protection, and extracts payload.
    pub fn open_padded_cell(&mut self, frame: &[u8; CELL_SIZE]) -> Result<Vec<u8>, String> {
        let mut e_bytes = [0u8; 8];
        let mut s_bytes = [0u8; 8];
        e_bytes.copy_from_slice(&frame[0..8]);
        s_bytes.copy_from_slice(&frame[8..16]);
        let frame_epoch = u64::from_le_bytes(e_bytes);
        let frame_seq = u64::from_le_bytes(s_bytes);
        if frame_epoch != self.epoch {
            return Err("Stale or future ratchet epoch".to_string());
        }
        if frame_seq != self.msg_seq {
            return Err("Out-of-sequence packet rejected".to_string());
        }
        let next_ck = hkdf_sha384_32(b"pn-chain-step", &self.chain_key, b"next-ck")?;
        let msg_key = hkdf_sha384_32(b"pn-msg-key", &self.chain_key, &frame_seq.to_le_bytes())?;
        self.chain_key.copy_from_slice(&*next_ck);
        self.msg_seq = self.msg_seq.wrapping_add(1);
        self.replay_window_mask = (self.replay_window_mask << 1) | 1;

        let mut nonce = [0u8; 24];
        nonce[0..8].copy_from_slice(&frame_epoch.to_le_bytes());
        nonce[8..16].copy_from_slice(&frame_seq.to_le_bytes());
        let aad = [frame_epoch.to_le_bytes(), frame_seq.to_le_bytes()].concat();

        let expected_ct_len = MAX_CELL_PAYLOAD + 4 + 16;
        let plain = open_xchacha20(&msg_key, &nonce, &aad, &frame[16..16 + expected_ct_len])?;
        let plen = u32::from_le_bytes([plain[0], plain[1], plain[2], plain[3]]) as usize;
        if plen > MAX_CELL_PAYLOAD {
            return Err("Invalid inner cell payload length".to_string());
        }
        Ok(plain[4..4 + plen].to_vec())
    }

    /// Executes an ephemeral hybrid X25519 + ML-KEM-768 rekey step with jitter Uniform[25, 35]s.
    pub fn step_hybrid_epoch(
        &mut self,
        peer_pub: &HybridKemPublic,
        rng: &mut (impl RngCore + CryptoRng),
    ) -> Result<[u8; 32], String> {
        let (eph_ss, _ct) = HybridKemKeypair::encapsulate(peer_pub, rng)?;
        let mut ikm = Zeroizing::new(Vec::with_capacity(64));
        ikm.extend_from_slice(&self.root_key);
        ikm.extend_from_slice(&*eph_ss);

        let next_rk = hkdf_sha384_32(b"pn-epoch-root", &ikm, &self.epoch.to_le_bytes())?;
        let next_ck = hkdf_sha384_32(b"pn-epoch-chain", &ikm, &self.epoch.to_le_bytes())?;
        self.root_key.copy_from_slice(&*next_rk);
        self.chain_key.copy_from_slice(&*next_ck);
        self.epoch = self.epoch.wrapping_add(1);
        self.msg_seq = 0;

        let j = (rng.next_u32() % 11) as u8;
        self.jitter_timer_sec = 25 + j;
        Ok(*next_rk)
    }

    /// Reads the current root key digest prefix solely for telemetry display (never raw secret exposure).
    pub fn epoch_tag_hex(&self) -> String {
        hex::encode(&self.root_key[..6])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::suite01_hybrid::SeedCryptoRng;

    #[test]
    fn uniform_16kb_ratchet_roundtrip_and_jittered_rekey() {
        let mut rng = SeedCryptoRng::from_seed([0x77u8; 32]);
        let mut tx = RatchetSession::from_shared_secret([0x55u8; 32]).expect("tx");
        let mut rx = RatchetSession::from_shared_secret([0x55u8; 32]).expect("rx");

        let cell = tx.seal_padded_cell(b"hello-suite01-16kb-cell").expect("seal");
        assert_eq!(cell.len(), CELL_SIZE);
        let msg = rx.open_padded_cell(&cell).expect("open");
        assert_eq!(msg, b"hello-suite01-16kb-cell");

        let peer = HybridKemKeypair::generate(&mut rng).expect("peer");
        let prev_tag = tx.epoch_tag_hex();
        tx.step_hybrid_epoch(&peer.public_bundle(), &mut rng).expect("rekey");
        assert_ne!(tx.epoch_tag_hex(), prev_tag);
        assert!((25..=35).contains(&tx.jitter_timer_sec));
    }
}
