//! Physically isolated Suite 0x01 AGILE_HYBRID_PQC primitives (zero Suite 0x02 imports, zero C FFI).

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use ed25519_dalek::{Signature as EdSig, Signer as _, SigningKey as EdSigningKey, Verifier as _, VerifyingKey as EdVerifyingKey};
use fips203::ml_kem_768;
use fips203::traits::{Decaps as _, Encaps as _, KeyGen as _, SerDes as KemSerDes};
use fips204::ml_dsa_65;
use fips204::traits::{SerDes as MldsaSerDes, Signer as _, Verifier as _};
use fips205::slh_dsa_sha2_128f;
use fips205::traits::{SerDes as SlhSerDes, Signer as _, Verifier as _};
use hkdf::Hkdf;
use rand_core::{CryptoRng, RngCore};
use sha2::{Digest, Sha384};
use subtle::Choice;
use x25519_dalek::{PublicKey as X25519PublicKey, StaticSecret as X25519StaticSecret};
use zeroize::{Zeroize, Zeroizing};

/// Suite identifier constant enforcing physical isolation.
pub const SUITE_ID: u8 = 0x01;
pub const SUITE_NAME: &str = "AGILE_HYBRID_PQC";

/// Domain-separated HKDF-SHA384 deterministic/caller-seeded CSPRNG implementing `CryptoRng` for native & WASM.
#[derive(Zeroize)]
#[zeroize(drop)]
pub struct SeedCryptoRng {
    key: [u8; 32],
    counter: u64,
}

impl SeedCryptoRng {
    /// Initializes from caller-supplied 32-byte entropy seed (e.g. `crypto.getRandomValues` or OS CSPRNG).
    pub fn from_seed(seed: [u8; 32]) -> Self {
        Self {
            key: seed,
            counter: 0,
        }
    }
}

impl RngCore for SeedCryptoRng {
    fn next_u32(&mut self) -> u32 {
        let mut buf = [0u8; 4];
        self.fill_bytes(&mut buf);
        u32::from_le_bytes(buf)
    }

    fn next_u64(&mut self) -> u64 {
        let mut buf = [0u8; 8];
        self.fill_bytes(&mut buf);
        u64::from_le_bytes(buf)
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        let mut offset = 0usize;
        while offset < dest.len() {
            self.counter = self.counter.wrapping_add(1);
            let mut hasher = Sha384::new();
            hasher.update(b"pastanet-suite01-drbg-v1");
            hasher.update(self.key);
            hasher.update(self.counter.to_le_bytes());
            let block = hasher.finalize();
            let take = (dest.len() - offset).min(block.len());
            dest[offset..offset + take].copy_from_slice(&block[..take]);
            offset += take;
        }
    }

    fn try_fill_bytes(&mut self, dest: &mut [u8]) -> Result<(), rand_core::Error> {
        self.fill_bytes(dest);
        Ok(())
    }
}

impl CryptoRng for SeedCryptoRng {}

/// Computes SHA-384 digest.
pub fn sha384(data: &[u8]) -> [u8; 48] {
    let mut h = Sha384::new();
    h.update(data);
    let out = h.finalize();
    let mut arr = [0u8; 48];
    arr.copy_from_slice(&out);
    arr
}

/// Derives a 32-byte key via HKDF-SHA384.
pub fn hkdf_sha384_32(salt: &[u8], ikm: &[u8], info: &[u8]) -> Result<Zeroizing<[u8; 32]>, String> {
    let hk = Hkdf::<Sha384>::new(Some(salt), ikm);
    let mut okm = Zeroizing::new([0u8; 32]);
    hk.expand(info, okm.as_mut())
        .map_err(|_| "HKDF-SHA384 expand failed".to_string())?;
    Ok(okm)
}

/// Derives a 32-byte boundary key via Argon2id (t=2, m=4096 KiB, p=1 WASM-tuned or custom).
pub fn derive_argon2id_key(secret: &[u8], salt: &[u8], m_cost_kib: u32) -> Result<Zeroizing<[u8; 32]>, String> {
    let params = Params::new(m_cost_kib.max(1024), 2, 1, Some(32))
        .map_err(|e| format!("Argon2 params error: {e}"))?;
    let a2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = Zeroizing::new([0u8; 32]);
    a2.hash_password_into(secret, salt, out.as_mut())
        .map_err(|e| format!("Argon2id failed: {e}"))?;
    Ok(out)
}

/// Seals plaintext under XChaCha20-Poly1305 (24-byte nonce + AAD).
pub fn seal_xchacha20(
    key: &[u8; 32],
    nonce24: &[u8; 24],
    aad: &[u8],
    plaintext: &[u8],
) -> Result<Vec<u8>, String> {
    let cipher = XChaCha20Poly1305::new(key.into());
    cipher
        .encrypt(XNonce::from_slice(nonce24), Payload { msg: plaintext, aad })
        .map_err(|_| "XChaCha20-Poly1305 encryption failed".to_string())
}

/// Opens ciphertext under XChaCha20-Poly1305 (24-byte nonce + AAD).
pub fn open_xchacha20(
    key: &[u8; 32],
    nonce24: &[u8; 24],
    aad: &[u8],
    ciphertext: &[u8],
) -> Result<Zeroizing<Vec<u8>>, String> {
    let cipher = XChaCha20Poly1305::new(key.into());
    cipher
        .decrypt(XNonce::from_slice(nonce24), Payload { msg: ciphertext, aad })
        .map(Zeroizing::new)
        .map_err(|_| "XChaCha20-Poly1305 authentication failed".to_string())
}

/// Hybrid X25519 + ML-KEM-768 public encapsulation bundle.
#[derive(Clone, Debug)]
pub struct HybridKemPublic {
    pub x25519_pk: [u8; 32],
    pub mlkem_ek: Vec<u8>,
}

/// Hybrid X25519 + ML-KEM-768 ciphertext bundle.
#[derive(Clone, Debug)]
pub struct HybridKemCiphertext {
    pub x25519_eph_pk: [u8; 32],
    pub mlkem_ct: Vec<u8>,
}

/// Hybrid X25519 + ML-KEM-768 keypair (`Zeroize` on drop for X25519 secret).
pub struct HybridKemKeypair {
    x25519_sk: X25519StaticSecret,
    pub x25519_pk: [u8; 32],
    mlkem_dk: ml_kem_768::DecapsKey,
    pub mlkem_ek: Vec<u8>,
}

impl HybridKemKeypair {
    /// Generates a fresh hybrid keypair using `rng`.
    pub fn generate(rng: &mut (impl RngCore + CryptoRng)) -> Result<Self, String> {
        let mut x_raw = Zeroizing::new([0u8; 32]);
        rng.fill_bytes(x_raw.as_mut());
        let x25519_sk = X25519StaticSecret::from(*x_raw);
        let x25519_pk = X25519PublicKey::from(&x25519_sk).to_bytes();

        let (ek, dk) = ml_kem_768::KG::try_keygen_with_rng(rng)
            .map_err(|e| format!("ML-KEM-768 keygen failed: {e}"))?;
        let mlkem_ek = ek.into_bytes().to_vec();

        Ok(Self {
            x25519_sk,
            x25519_pk,
            mlkem_dk: dk,
            mlkem_ek,
        })
    }

    pub fn public_bundle(&self) -> HybridKemPublic {
        HybridKemPublic {
            x25519_pk: self.x25519_pk,
            mlkem_ek: self.mlkem_ek.clone(),
        }
    }

    /// Hybrid encapsulation combining X25519 ECDH + ML-KEM-768 shared secret through HKDF-SHA384.
    pub fn encapsulate(
        peer: &HybridKemPublic,
        rng: &mut (impl RngCore + CryptoRng),
    ) -> Result<(Zeroizing<[u8; 32]>, HybridKemCiphertext), String> {
        let mut eph_raw = Zeroizing::new([0u8; 32]);
        rng.fill_bytes(eph_raw.as_mut());
        let eph_sk = X25519StaticSecret::from(*eph_raw);
        let eph_pk = X25519PublicKey::from(&eph_sk).to_bytes();
        let peer_xpk = X25519PublicKey::from(peer.x25519_pk);
        let ss_dh = eph_sk.diffie_hellman(&peer_xpk);

        let ek_arr: [u8; ml_kem_768::EK_LEN] = peer
            .mlkem_ek
            .clone()
            .try_into()
            .map_err(|_| "Invalid ML-KEM-768 public key length".to_string())?;
        let ek = ml_kem_768::EncapsKey::try_from_bytes(ek_arr)
            .map_err(|e| format!("Invalid ML-KEM-768 key: {e}"))?;
        let (ss_pq, ct) = ek
            .try_encaps_with_rng(rng)
            .map_err(|e| format!("ML-KEM-768 encaps failed: {e}"))?;

        let mut ikm = Zeroizing::new(Vec::with_capacity(64));
        ikm.extend_from_slice(ss_dh.as_bytes());
        ikm.extend_from_slice(&ss_pq.into_bytes());
        let combined = hkdf_sha384_32(b"Suite0x01-Hybrid-KEM", &ikm, b"X25519+MLKEM768")?;
        Ok((
            combined,
            HybridKemCiphertext {
                x25519_eph_pk: eph_pk,
                mlkem_ct: ct.into_bytes().to_vec(),
            },
        ))
    }

    /// Hybrid decapsulation yielding the identical HKDF-SHA384 combined 32-byte shared secret.
    pub fn decapsulate(&self, ct: &HybridKemCiphertext) -> Result<Zeroizing<[u8; 32]>, String> {
        let eph_pk = X25519PublicKey::from(ct.x25519_eph_pk);
        let ss_dh = self.x25519_sk.diffie_hellman(&eph_pk);

        let ct_arr: [u8; ml_kem_768::CT_LEN] = ct
            .mlkem_ct
            .clone()
            .try_into()
            .map_err(|_| "Invalid ML-KEM-768 ciphertext length".to_string())?;
        let ml_ct = ml_kem_768::CipherText::try_from_bytes(ct_arr)
            .map_err(|e| format!("Malformed ML-KEM-768 ciphertext: {e}"))?;
        let ss_pq = self
            .mlkem_dk
            .try_decaps(&ml_ct)
            .map_err(|e| format!("ML-KEM-768 decaps failed: {e}"))?;

        let mut ikm = Zeroizing::new(Vec::with_capacity(64));
        ikm.extend_from_slice(ss_dh.as_bytes());
        ikm.extend_from_slice(&ss_pq.into_bytes());
        hkdf_sha384_32(b"Suite0x01-Hybrid-KEM", &ikm, b"X25519+MLKEM768")
    }
}

/// Composite authentication identity (`Ed25519 + ML-DSA-65`). Both must validate via bitwise AND.
pub struct CompositeSigningIdentity {
    ed_sk: EdSigningKey,
    pub ed_pk: [u8; 32],
    mldsa_sk: ml_dsa_65::PrivateKey,
    pub mldsa_pk: Vec<u8>,
}

/// Serialized composite signature (`ed25519` 64 bytes + `ml_dsa_65` bytes).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompositeSignature {
    pub ed_sig: [u8; 64],
    pub mldsa_sig: Vec<u8>,
}

/// Composite verification public key.
#[derive(Clone, Debug)]
pub struct CompositeVerifyKey {
    pub ed_pk: [u8; 32],
    pub mldsa_pk: Vec<u8>,
}

impl CompositeSigningIdentity {
    pub fn generate(rng: &mut (impl RngCore + CryptoRng)) -> Result<Self, String> {
        let mut ed_seed = Zeroizing::new([0u8; 32]);
        rng.fill_bytes(ed_seed.as_mut());
        let ed_sk = EdSigningKey::from_bytes(&ed_seed);
        let ed_pk = ed_sk.verifying_key().to_bytes();

        let (ml_pk, ml_sk) = ml_dsa_65::try_keygen_with_rng(rng)
            .map_err(|e| format!("ML-DSA-65 keygen failed: {e}"))?;

        Ok(Self {
            ed_sk,
            ed_pk,
            mldsa_sk: ml_sk,
            mldsa_pk: ml_pk.into_bytes().to_vec(),
        })
    }

    pub fn verify_key(&self) -> CompositeVerifyKey {
        CompositeVerifyKey {
            ed_pk: self.ed_pk,
            mldsa_pk: self.mldsa_pk.clone(),
        }
    }

    /// Key fingerprint formatted as hex prefix.
    pub fn fingerprint_hex(&self) -> String {
        let mut combined = Vec::with_capacity(32 + self.mldsa_pk.len());
        combined.extend_from_slice(&self.ed_pk);
        combined.extend_from_slice(&self.mldsa_pk);
        hex::encode(&sha384(&combined)[..8]).to_uppercase()
    }

    /// Composite `Ed25519 + ML-DSA-65` signature over `msg`.
    pub fn sign(
        &self,
        msg: &[u8],
        rng: &mut (impl RngCore + CryptoRng),
    ) -> Result<CompositeSignature, String> {
        let ed_sig = self.ed_sk.sign(msg).to_bytes();
        let ml_sig = self
            .mldsa_sk
            .try_sign_with_rng(rng, msg, b"PastaNet-Suite01")
            .map_err(|e| format!("ML-DSA-65 sign failed: {e}"))?;
        Ok(CompositeSignature {
            ed_sig,
            mldsa_sig: ml_sig.to_vec(),
        })
    }
}

impl CompositeVerifyKey {
    /// Returns uppercase 16-char hex prefix of `SHA-384(ed_pk || mldsa_pk)`.
    pub fn fingerprint_hex(&self) -> String {
        let mut combined = Vec::with_capacity(32 + self.mldsa_pk.len());
        combined.extend_from_slice(&self.ed_pk);
        combined.extend_from_slice(&self.mldsa_pk);
        hex::encode(&sha384(&combined)[..8]).to_uppercase()
    }

    /// Verifies BOTH Ed25519 and ML-DSA-65 over `msg` without short-circuit leakage.
    pub fn verify(&self, msg: &[u8], sig: &CompositeSignature) -> bool {
        let ed_vk = match EdVerifyingKey::from_bytes(&self.ed_pk) {
            Ok(v) => v,
            Err(_) => return false,
        };
        let ed_s = EdSig::from_bytes(&sig.ed_sig);
        let ok_ed = Choice::from(ed_vk.verify(msg, &ed_s).is_ok() as u8);

        let ml_pk_arr: [u8; ml_dsa_65::PK_LEN] = match self.mldsa_pk.clone().try_into() {
            Ok(a) => a,
            Err(_) => return false,
        };
        let ml_pk = match ml_dsa_65::PublicKey::try_from_bytes(ml_pk_arr) {
            Ok(k) => k,
            Err(_) => return false,
        };
        let ml_sig_arr: [u8; ml_dsa_65::SIG_LEN] = match sig.mldsa_sig.clone().try_into() {
            Ok(a) => a,
            Err(_) => return false,
        };
        let ok_ml = Choice::from(ml_pk.verify(msg, &ml_sig_arr, b"PastaNet-Suite01") as u8);

        bool::from(ok_ed & ok_ml)
    }
}

/// Stateless FIPS 205 SLH-DSA root software & Git bundle signer (`slh_dsa_sha2_128f`).
pub struct SlhDsaBundleSigner {
    sk: slh_dsa_sha2_128f::PrivateKey,
    pub pk_bytes: Vec<u8>,
}

impl SlhDsaBundleSigner {
    pub fn generate(rng: &mut (impl RngCore + CryptoRng)) -> Result<Self, String> {
        let (pk, sk) = slh_dsa_sha2_128f::try_keygen_with_rng(rng)
            .map_err(|e| format!("SLH-DSA keygen failed: {e}"))?;
        Ok(Self {
            sk,
            pk_bytes: pk.into_bytes().to_vec(),
        })
    }

    pub fn sign(&self, payload: &[u8], rng: &mut (impl RngCore + CryptoRng)) -> Result<Vec<u8>, String> {
        let sig = self
            .sk
            .try_sign_with_rng(rng, payload, b"PastaNet-SLHDSA-Bundle", true)
            .map_err(|e| format!("SLH-DSA sign failed: {e}"))?;
        Ok(sig.to_vec())
    }

    pub fn verify(pk_bytes: &[u8], payload: &[u8], sig_bytes: &[u8]) -> bool {
        let pk_arr: [u8; slh_dsa_sha2_128f::PK_LEN] = match pk_bytes.to_vec().try_into() {
            Ok(a) => a,
            Err(_) => return false,
        };
        let pk = match slh_dsa_sha2_128f::PublicKey::try_from_bytes(&pk_arr) {
            Ok(k) => k,
            Err(_) => return false,
        };
        let sig_arr: [u8; slh_dsa_sha2_128f::SIG_LEN] = match sig_bytes.to_vec().try_into() {
            Ok(a) => a,
            Err(_) => return false,
        };
        pk.verify(payload, &sig_arr, b"PastaNet-SLHDSA-Bundle")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hybrid_kem_composite_sig_aead_and_slhdsa_work_end_to_end() {
        let mut rng = SeedCryptoRng::from_seed([0x42u8; 32]);
        let alice = HybridKemKeypair::generate(&mut rng).expect("alice kem");
        let (ssk_tx, ct) = HybridKemKeypair::encapsulate(&alice.public_bundle(), &mut rng).expect("encaps");
        let ssk_rx = alice.decapsulate(&ct).expect("decaps");
        assert_eq!(ssk_tx.as_slice(), ssk_rx.as_slice());

        let aead_ct = seal_xchacha20(&ssk_tx, &[0x19u8; 24], b"aad", b"secret-msg").expect("seal");
        let aead_pt = open_xchacha20(&ssk_rx, &[0x19u8; 24], b"aad", &aead_ct).expect("open");
        assert_eq!(aead_pt.as_slice(), b"secret-msg");

        let id = CompositeSigningIdentity::generate(&mut rng).expect("id");
        let sig = id.sign(b"pastanet-auth", &mut rng).expect("sign");
        assert!(id.verify_key().verify(b"pastanet-auth", &sig));
        assert!(!id.verify_key().verify(b"tampered", &sig));

        let bundle_signer = SlhDsaBundleSigner::generate(&mut rng).expect("slhdsa");
        let bsig = bundle_signer.sign(b"git-bundle-sha384", &mut rng).expect("slh sign");
        assert!(SlhDsaBundleSigner::verify(&bundle_signer.pk_bytes, b"git-bundle-sha384", &bsig));
        assert!(!SlhDsaBundleSigner::verify(&bundle_signer.pk_bytes, b"bad", &bsig));
    }
}
