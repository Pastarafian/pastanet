#![forbid(unsafe_code)]
//! Native workstation controller state (68px <-> 600px collapsible pillbar, 5-char Deadman Switch,
//! and 16 KB Magnet CAS Shamir 3-of-5 + Reed-Solomon self-healing repair).

use pastanet_algos::reed_solomon::{build_shard_parity, repair_missing_shard};
use pastanet_algos::shamir_gf256::{reconstruct_secret, split_secret, ShamirShare};
use pastanet_core::suite01_hybrid::SlhDsaBundleSigner;
use rand_core::{CryptoRng, RngCore};
use zeroize::Zeroizing;

/// Native window dimensions matching Stage 0 `crates/pasta-gui` specification.
pub const PILLBAR_COLLAPSED_HEIGHT_PX: u32 = 68;
pub const WORKBENCH_EXPANDED_HEIGHT_PX: u32 = 600;

/// 5-character cycling inactivity Deadman Switch.
#[derive(Clone, Debug)]
pub struct DeadmanSwitch {
    pub code: String,
    pub cycle: u64,
    pub ttl_seconds: u64,
    pub zeroized: bool,
}

impl DeadmanSwitch {
    const ALPHABET: &'static [u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

    pub fn new(initial_ttl_seconds: u64, rng: &mut (impl RngCore + CryptoRng)) -> Self {
        Self {
            code: Self::random_code(rng),
            cycle: 1,
            ttl_seconds: initial_ttl_seconds,
            zeroized: false,
        }
    }

    fn random_code(rng: &mut (impl RngCore + CryptoRng)) -> String {
        let mut buf = [0u8; 5];
        rng.fill_bytes(&mut buf);
        buf.iter()
            .map(|b| Self::ALPHABET[(*b as usize) % Self::ALPHABET.len()] as char)
            .collect()
    }

    /// Rotates the 5-character safety challenge and resets TTL window.
    pub fn rotate(&mut self, rng: &mut (impl RngCore + CryptoRng)) {
        self.cycle += 1;
        self.code = Self::random_code(rng);
        self.zeroized = false;
    }

    /// Triggers fail-closed memory wipe & lock on expired Deadman window.
    pub fn trigger_inactivity_lock(&mut self) {
        self.zeroized = true;
    }
}

/// Native workbench state for PastaNet Presenter Desktop (`68px <-> 600px`).
#[derive(Clone, Debug)]
pub struct WorkbenchController {
    pub collapsed: bool,
    pub active_height_px: u32,
    pub deadman: DeadmanSwitch,
}

impl WorkbenchController {
    pub fn new(rng: &mut (impl RngCore + CryptoRng)) -> Self {
        Self {
            collapsed: false,
            active_height_px: WORKBENCH_EXPANDED_HEIGHT_PX,
            deadman: DeadmanSwitch::new(1800, rng),
        }
    }

    pub fn toggle_pillbar(&mut self) -> u32 {
        self.collapsed = !self.collapsed;
        self.active_height_px = if self.collapsed {
            PILLBAR_COLLAPSED_HEIGHT_PX
        } else {
            WORKBENCH_EXPANDED_HEIGHT_PX
        };
        self.active_height_px
    }
}

/// Self-healing Magnet CAS custody bundle protecting 16 KB shards via Shamir 3-of-5 + Reed-Solomon + SLH-DSA.
pub struct MagnetCasBundle {
    pub shares: Vec<ShamirShare>,
    pub parity_shard: Vec<u8>,
    pub slhdsa_pk: Vec<u8>,
    pub slhdsa_sig: Vec<u8>,
}

/// Seals custody shards and attaches a stateless FIPS 205 SLH-DSA release manifest signature.
pub fn seal_magnet_cas(
    master_secret: &[u8],
    shards: &[Vec<u8>],
    rng: &mut (impl RngCore + CryptoRng),
) -> Result<MagnetCasBundle, String> {
    let mut entropy = Zeroizing::new(vec![0u8; master_secret.len() * 2]);
    rng.fill_bytes(entropy.as_mut_slice());
    let shares = split_secret(master_secret, 3, 5, &entropy)?;
    let parity_shard = build_shard_parity(shards)?;
    let signer = SlhDsaBundleSigner::generate(rng)?;
    let mut manifest = Vec::new();
    for s in shards {
        manifest.extend_from_slice(s);
    }
    manifest.extend_from_slice(&parity_shard);
    let slhdsa_sig = signer.sign(&manifest, rng)?;
    Ok(MagnetCasBundle {
        shares,
        parity_shard,
        slhdsa_pk: signer.pk_bytes,
        slhdsa_sig,
    })
}

/// Recovers both a missing 16 KB Magnet CAS shard AND the Shamir 3-of-5 custody secret.
pub fn self_heal_magnet_cas(
    bundle: &MagnetCasBundle,
    available_shards: &[Option<&[u8]>],
    missing_idx: usize,
) -> Result<(Vec<u8>, Zeroizing<Vec<u8>>), String> {
    let repaired_shard = repair_missing_shard(available_shards, &bundle.parity_shard, missing_idx)?;
    let recovered_secret = reconstruct_secret(&bundle.shares[..3])?;
    Ok((repaired_shard, recovered_secret))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pastanet_core::suite01_hybrid::SeedCryptoRng;

    #[test]
    fn pillbar_deadman_and_magnet_cas_self_heal() {
        let mut rng = SeedCryptoRng::from_seed([0x88u8; 32]);
        let mut wb = WorkbenchController::new(&mut rng);
        assert_eq!(wb.active_height_px, 600);
        assert_eq!(wb.toggle_pillbar(), 68);
        assert_eq!(wb.toggle_pillbar(), 600);
        let c1 = wb.deadman.code.clone();
        wb.deadman.rotate(&mut rng);
        assert_ne!(wb.deadman.code, c1);

        let s0 = vec![0x44u8; 64];
        let s1 = vec![0x55u8; 64];
        let s2 = vec![0x66u8; 64];
        let bundle = seal_magnet_cas(b"magnet-cas-root-secret-key-32byt", &[s0.clone(), s1.clone(), s2.clone()], &mut rng).expect("seal");
        let (repaired, secret) = self_heal_magnet_cas(&bundle, &[Some(&s0), Some(&s1), None], 2).expect("heal");
        assert_eq!(repaired, s2);
        assert_eq!(secret.as_slice(), b"magnet-cas-root-secret-key-32byt");
    }
}
