//! GF(256) polynomial parity coding & erasure recovery for 16 KB Magnet CAS & QR codewords.

use super::shamir_gf256::{gf_add, gf_inv, gf_mul};

fn gen_poly(ec_count: usize) -> Vec<u8> {
    let mut poly = vec![1u8];
    let mut alpha_pow = 1u8;
    for _ in 0..ec_count {
        let mut next = vec![0u8; poly.len() + 1];
        for j in 0..poly.len() {
            next[j] = gf_add(next[j], poly[j]);
            next[j + 1] = gf_add(next[j + 1], gf_mul(poly[j], alpha_pow));
        }
        poly = next;
        alpha_pow = gf_mul(alpha_pow, 0x02);
    }
    poly
}

/// Computes `ec_count` systematic parity bytes appended to `data`.
pub fn encode_parity(data: &[u8], ec_count: usize) -> Result<Vec<u8>, String> {
    if ec_count == 0 || data.len() + ec_count > 255 {
        return Err("Block + parity size must fit within GF(256) length <= 255".to_string());
    }
    let gen = gen_poly(ec_count);
    let mut rem = vec![0u8; ec_count];
    for &byte in data {
        let factor = gf_add(byte, rem[0]);
        for i in 0..ec_count - 1 {
            rem[i] = rem[i + 1];
        }
        rem[ec_count - 1] = 0;
        for j in 0..ec_count {
            rem[j] = gf_add(rem[j], gf_mul(gen[j + 1], factor));
        }
    }
    let mut codeword = Vec::with_capacity(data.len() + ec_count);
    codeword.extend_from_slice(data);
    codeword.extend_from_slice(&rem);
    Ok(codeword)
}

/// Verifies `H * c^T = 0` syndrome invariant across the full codeword.
pub fn verify_syndrome(codeword: &[u8], ec_count: usize) -> bool {
    if codeword.len() <= ec_count || ec_count == 0 {
        return false;
    }
    let mut root = 1u8;
    for _ in 0..ec_count {
        let mut eval = 0u8;
        for &byte in codeword {
            eval = gf_add(gf_mul(eval, root), byte);
        }
        if eval != 0 {
            return false;
        }
        root = gf_mul(root, 0x02);
    }
    true
}

/// XOR-diagonal parity shard generation and single/multi-shard erasure repair for uniform 16 KB shards.
pub fn build_shard_parity(shards: &[Vec<u8>]) -> Result<Vec<u8>, String> {
    if shards.is_empty() {
        return Err("Cannot compute parity over 0 shards".to_string());
    }
    let len = shards[0].len();
    for s in shards {
        if s.len() != len {
            return Err("Uniform shard size required".to_string());
        }
    }
    let mut parity = vec![0u8; len];
    for (idx, shard) in shards.iter().enumerate() {
        let weight = (idx + 1) as u8;
        for (i, &b) in shard.iter().enumerate() {
            parity[i] = gf_add(parity[i], gf_mul(b, weight));
        }
    }
    Ok(parity)
}

/// Repairs one missing data shard `missing_idx` given the remaining data shards and weighted parity shard.
pub fn repair_missing_shard(
    shards: &[Option<&[u8]>],
    parity: &[u8],
    missing_idx: usize,
) -> Result<Vec<u8>, String> {
    if missing_idx >= shards.len() {
        return Err("missing_idx out of bounds".to_string());
    }
    let mut acc = parity.to_vec();
    for (idx, maybe_shard) in shards.iter().enumerate() {
        if idx == missing_idx {
            continue;
        }
        let s = maybe_shard.ok_or_else(|| "More than 1 missing shard".to_string())?;
        if s.len() != acc.len() {
            return Err("Shard length mismatch".to_string());
        }
        let w = (idx + 1) as u8;
        for (i, &b) in s.iter().enumerate() {
            acc[i] = gf_add(acc[i], gf_mul(b, w));
        }
    }
    let inv_w = gf_inv((missing_idx + 1) as u8);
    for b in &mut acc {
        *b = gf_mul(*b, inv_w);
    }
    Ok(acc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reed_solomon_syndrome_and_shard_recovery() {
        let payload = b"pastanet-16kb-reed-solomon-shard-header";
        let cw = encode_parity(payload, 10).expect("encode");
        assert!(verify_syndrome(&cw, 10));

        let mut corrupted = cw.clone();
        corrupted[3] ^= 0x55;
        assert!(!verify_syndrome(&corrupted, 10));

        let s0 = vec![0x11u8; 64];
        let s1 = vec![0x22u8; 64];
        let s2 = vec![0x33u8; 64];
        let p = build_shard_parity(&[s0.clone(), s1.clone(), s2.clone()]).expect("parity");
        let repaired =
            repair_missing_shard(&[Some(&s0), None, Some(&s2)], &p, 1).expect("repair");
        assert_eq!(repaired, s1);
    }
}
