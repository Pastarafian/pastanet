//! Constant-time Shamir (k, n) Secret Sharing over GF(256) with AES field polynomial 0x11B.

use zeroize::Zeroizing;

/// GF(256) addition (XOR).
#[inline]
pub fn gf_add(a: u8, b: u8) -> u8 {
    a ^ b
}

/// Constant-time Russian peasant multiplication over GF(256) mod 0x11B.
pub fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut p: u8 = 0;
    for _ in 0..8 {
        let mask = 0u8.wrapping_sub(b & 1);
        p ^= a & mask;
        let hi_bit = 0u8.wrapping_sub((a >> 7) & 1);
        a = (a << 1) ^ (0x1B & hi_bit);
        b >>= 1;
    }
    p
}

/// Multiplicative inverse over GF(256) via Fermat's Little Theorem (a^254). Zero maps to zero.
pub fn gf_inv(a: u8) -> u8 {
    let mut res = 1u8;
    let mut base = a;
    let mut exp = 254u8;
    for _ in 0..8 {
        let bit = 0u8.wrapping_sub(exp & 1);
        let mul = gf_mul(res, base);
        res = (res & !bit) | (mul & bit);
        base = gf_mul(base, base);
        exp >>= 1;
    }
    let nz = 0u8.wrapping_sub(if a == 0 { 0 } else { 1 });
    res & nz
}

/// A single Shamir share tuple: `(x_index, share_bytes)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShamirShare {
    pub x: u8,
    pub data: Vec<u8>,
}

/// Deterministically or entropy-seeded Shamir `(k, n)` split over GF(256).
///
/// `entropy` must be >= `secret.len() * (k - 1)` pseudo-random bytes from Suite 0x01 DRBG.
pub fn split_secret(
    secret: &[u8],
    k: u8,
    n: u8,
    entropy: &[u8],
) -> Result<Vec<ShamirShare>, String> {
    if k < 2 || k > n {
        return Err(format!("Invalid threshold (k={k}, n={n})"));
    }
    let coeffs_per_byte = (k - 1) as usize;
    let needed = secret.len() * coeffs_per_byte;
    if entropy.len() < needed {
        return Err(format!(
            "Insufficient CSPRNG entropy: need {needed} bytes, got {}",
            entropy.len()
        ));
    }

    let mut shares: Vec<ShamirShare> = (1..=n)
        .map(|x| ShamirShare {
            x,
            data: Vec::with_capacity(secret.len()),
        })
        .collect();

    for (idx, &byte) in secret.iter().enumerate() {
        let mut poly = Zeroizing::new(Vec::with_capacity(k as usize));
        poly.push(byte);
        let start = idx * coeffs_per_byte;
        poly.extend_from_slice(&entropy[start..start + coeffs_per_byte]);

        for share in &mut shares {
            let mut acc = 0u8;
            for &coeff in poly.iter().rev() {
                acc = gf_add(gf_mul(acc, share.x), coeff);
            }
            share.data.push(acc);
        }
    }

    Ok(shares)
}

/// Lagrange interpolation at `x = 0` recovering the secret from any `>= k` distinct shares.
pub fn reconstruct_secret(shares: &[ShamirShare]) -> Result<Zeroizing<Vec<u8>>, String> {
    if shares.len() < 2 {
        return Err("At least 2 shares required to reconstruct".to_string());
    }
    let len = shares[0].data.len();
    for (i, s) in shares.iter().enumerate() {
        if s.x == 0 || s.data.len() != len {
            return Err("Malformed share index or length".to_string());
        }
        for other in &shares[i + 1..] {
            if s.x == other.x {
                return Err("Duplicate share x-coordinate".to_string());
            }
        }
    }

    let mut out = Zeroizing::new(vec![0u8; len]);
    for (i, si) in shares.iter().enumerate() {
        let mut li = 1u8;
        for (j, sj) in shares.iter().enumerate() {
            if i == j {
                continue;
            }
            let num = sj.x;
            let den = gf_add(si.x, sj.x);
            li = gf_mul(li, gf_mul(num, gf_inv(den)));
        }
        for b in 0..len {
            out[b] = gf_add(out[b], gf_mul(si.data[b], li));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shamir_3_of_5_exact_roundtrip() {
        let secret = b"suite01-magnet-cas-master-key-32";
        let entropy = vec![0xA7u8; secret.len() * 2];
        let shares = split_secret(secret, 3, 5, &entropy).expect("split");
        assert_eq!(shares.len(), 5);

        let subset = vec![shares[0].clone(), shares[2].clone(), shares[4].clone()];
        let recovered = reconstruct_secret(&subset).expect("reconstruct");
        assert_eq!(recovered.as_slice(), secret);

        // Fewer than k shares yields wrong secret.
        let insufficient = vec![shares[0].clone(), shares[1].clone()];
        let wrong = reconstruct_secret(&insufficient).expect("runs math");
        assert_ne!(wrong.as_slice(), secret);
    }
}
