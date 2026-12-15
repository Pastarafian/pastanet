//! Fano factor burstiness & Kullback-Leibler divergence governor for stateless WASM PoW DDoS defense.

/// Computes mean, variance, and Fano factor `F = sigma^2 / mu` over arrival bucket counts.
pub fn fano_factor(counts: &[u64]) -> f64 {
    if counts.is_empty() {
        return 1.0;
    }
    let n = counts.len() as f64;
    let sum: f64 = counts.iter().map(|&c| c as f64).sum();
    let mean = sum / n;
    if mean <= 1e-12 {
        return 0.0;
    }
    let var: f64 = counts
        .iter()
        .map(|&c| {
            let diff = (c as f64) - mean;
            diff * diff
        })
        .sum::<f64>()
        / n;
    var / mean
}

/// Discrete Kullback-Leibler divergence `D_KL(P || Q)` with Laplace smoothing.
pub fn kl_divergence(observed: &[f64], baseline: &[f64]) -> f64 {
    if observed.len() != baseline.len() || observed.is_empty() {
        return 0.0;
    }
    let eps = 1e-9;
    let sum_p: f64 = observed.iter().map(|v| v.max(0.0) + eps).sum();
    let sum_q: f64 = baseline.iter().map(|v| v.max(0.0) + eps).sum();
    observed
        .iter()
        .zip(baseline.iter())
        .map(|(po, qo)| {
            let p = (po.max(0.0) + eps) / sum_p;
            let q = (qo.max(0.0) + eps) / sum_q;
            p * (p / q).ln()
        })
        .sum()
}

/// Scales stateless Argon2id/SHA384 client puzzle leading-zero bit difficulty without CAPTCHAs.
pub fn recommend_pow_bits(counts: &[u64]) -> u8 {
    let f = fano_factor(counts);
    if f <= 1.5 {
        8 // Silent ~20ms baseline pass
    } else if f <= 4.0 {
        12
    } else if f <= 12.0 {
        16
    } else {
        20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fano_detects_botnet_burst() {
        let baseline = [10, 11, 9, 10, 12, 10, 9];
        let spike = [10, 11, 180, 210, 195, 12, 9];
        assert!(fano_factor(&baseline) < 1.5);
        assert_eq!(recommend_pow_bits(&baseline), 8);
        assert!(fano_factor(&spike) > 12.0);
        assert_eq!(recommend_pow_bits(&spike), 20);
        assert!(kl_divergence(&[0.9, 0.1], &[0.5, 0.5]) > 0.3);
    }
}
