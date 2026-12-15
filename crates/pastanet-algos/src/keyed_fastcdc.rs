//! Secret-seeded Keyed FastCDC content-defined chunking for distributed static bundles & Magnet CAS.

use hmac::{Hmac, Mac};
use sha2::Sha384;

type HmacSha384 = Hmac<Sha384>;

/// A single deduplicated chunk descriptor keyed under the caller's swarm/repo key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyedChunk {
    pub offset: usize,
    pub len: usize,
    pub keyed_id: [u8; 32],
}

fn derive_gear_seed(swarm_key: &[u8; 32]) -> u32 {
    let mut mac = HmacSha384::new_from_slice(swarm_key).expect("HMAC key accepts any size");
    mac.update(b"pastanet-fastcdc-gear-seed-v1");
    let tag = mac.finalize().into_bytes();
    u32::from_le_bytes([tag[0], tag[1], tag[2], tag[3]])
}

/// Splits `data` using a swarm-key-seeded rolling hash and computes `HMAC-SHA384(swarm_key, len || chunk)[..32]`.
///
/// Keying BOTH the rolling boundary seed and chunk MAC hides cut lengths across independent swarms.
pub fn chunk_keyed_fastcdc(
    data: &[u8],
    swarm_key: &[u8; 32],
    min_size: usize,
    avg_size: usize,
    max_size: usize,
) -> Vec<KeyedChunk> {
    if data.is_empty() {
        return Vec::new();
    }
    let min_sz = min_size.max(64);
    let avg_sz = avg_size.max(min_sz);
    let max_sz = max_size.max(avg_sz);
    let mask_bits = (avg_sz as f64).log2().round().clamp(6.0, 20.0) as u32;
    let mask = (1u32 << mask_bits) - 1;
    let gear_seed = derive_gear_seed(swarm_key);

    let mut chunks = Vec::new();
    let mut start = 0usize;
    while start < data.len() {
        let remain = data.len() - start;
        let limit = remain.min(max_sz);
        let mut end = start + limit;
        if limit > min_sz {
            let mut h: u32 = gear_seed;
            for pos in (start + min_sz)..(start + limit) {
                h = h.wrapping_mul(0x9E3779B1).wrapping_add(data[pos] as u32);
                if (h & mask) == 0 {
                    end = pos + 1;
                    break;
                }
            }
        }
        let slice = &data[start..end];
        let mut mac = HmacSha384::new_from_slice(swarm_key).expect("HMAC key accepts any size");
        mac.update(&(slice.len() as u64).to_le_bytes());
        mac.update(slice);
        let tag = mac.finalize().into_bytes();
        let mut keyed_id = [0u8; 32];
        keyed_id.copy_from_slice(&tag[..32]);
        chunks.push(KeyedChunk {
            offset: start,
            len: slice.len(),
            keyed_id,
        });
        start = end;
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyed_fastcdc_deduplicates_shared_edits_under_same_key() {
        let mut v1 = vec![0x3Au8; 4096];
        v1.extend_from_slice(&vec![0x7Cu8; 4096]);
        let mut v2 = b"prefix-edit-".to_vec();
        v2.extend_from_slice(&v1);
        let k1 = [0x11u8; 32];
        let k2 = [0x22u8; 32];
        let c1 = chunk_keyed_fastcdc(&v1, &k1, 256, 512, 2048);
        let c2 = chunk_keyed_fastcdc(&v2, &k1, 256, 512, 2048);
        let c_other = chunk_keyed_fastcdc(&v1, &k2, 256, 512, 2048);
        assert_ne!(c1[0].keyed_id, c_other[0].keyed_id);
        let ids1: std::collections::HashSet<_> = c1.iter().map(|c| c.keyed_id).collect();
        let shared = c2.iter().filter(|c| ids1.contains(&c.keyed_id)).count();
        assert!(shared >= 1);
    }
}
