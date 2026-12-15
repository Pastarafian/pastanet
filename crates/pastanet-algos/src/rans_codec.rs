//! Deterministic Order-0 Range Asymmetric Numeral Systems (rANS) lossless codec with fail-closed decode bounds.

const RANS_BYTE_L: u32 = 1 << 16;
const PROB_BITS: u32 = 12;
const PROB_SCALE: u32 = 1 << PROB_BITS; // 4096
const MAX_DECODED_BYTES: usize = 16 * 1024 * 1024;

fn build_normalized_freqs(input: &[u8]) -> [u16; 256] {
    let mut raw = [0u64; 256];
    for &b in input {
        raw[b as usize] += 1;
    }
    let total = input.len() as u64;
    let mut freq = [0u16; 256];
    let mut sum: u32 = 0;
    let mut max_sym = 0usize;
    let mut max_count = 0u64;

    for (sym, &cnt) in raw.iter().enumerate() {
        if cnt == 0 {
            continue;
        }
        if cnt > max_count {
            max_count = cnt;
            max_sym = sym;
        }
        let scaled = ((cnt * (PROB_SCALE as u64)) / total).max(1) as u16;
        freq[sym] = scaled;
        sum += scaled as u32;
    }

    // Adjust residual frequency difference onto the dominant symbol so sum(freq) == 4096.
    if sum < PROB_SCALE {
        freq[max_sym] += (PROB_SCALE - sum) as u16;
    } else if sum > PROB_SCALE {
        let mut excess = sum - PROB_SCALE;
        // Trim non-dominant symbols >= 2 first, then dominant symbol if needed.
        for sym in 0..256 {
            if excess == 0 {
                break;
            }
            if sym != max_sym && freq[sym] > 1 {
                let take = (freq[sym] - 1) as u32;
                let drop = take.min(excess);
                freq[sym] -= drop as u16;
                excess -= drop;
            }
        }
        freq[max_sym] -= excess as u16;
    }
    freq
}

/// Encodes `input` into a deterministic Order-0 rANS compressed frame.
pub fn compress_frame(input: &[u8]) -> Vec<u8> {
    if input.is_empty() {
        return vec![0u8; 4];
    }

    let freq = build_normalized_freqs(input);
    let mut cum = [0u32; 256];
    let mut running = 0u32;
    for s in 0..256 {
        cum[s] = running;
        running += freq[s] as u32;
    }

    let mut renorm_bytes: Vec<u8> = Vec::new();
    let mut state: u32 = RANS_BYTE_L;

    // Reverse scan for LIFO decode order
    for &b in input.iter().rev() {
        let f = freq[b as usize] as u32;
        let c = cum[b as usize];
        let max_state = ((RANS_BYTE_L >> PROB_BITS) << 8) * f;
        while state >= max_state {
            renorm_bytes.push((state & 0xFF) as u8);
            state >>= 8;
        }
        state = ((state / f) << PROB_BITS) + (state % f) + c;
    }

    let active_syms: Vec<(u8, u16)> = freq
        .iter()
        .enumerate()
        .filter(|(_, &f)| f > 0)
        .map(|(s, &f)| (s as u8, f))
        .collect();

    let mut out = Vec::with_capacity(10 + active_syms.len() * 3 + renorm_bytes.len());
    out.extend_from_slice(&(input.len() as u32).to_le_bytes());
    out.extend_from_slice(&(active_syms.len() as u16).to_le_bytes());
    for (s, f) in active_syms {
        out.push(s);
        out.extend_from_slice(&f.to_le_bytes());
    }
    out.extend_from_slice(&state.to_le_bytes());
    for &rb in renorm_bytes.iter().rev() {
        out.push(rb);
    }
    out
}

/// Decodes and validates an Order-0 rANS compressed frame with strict fail-closed length and frequency checks.
pub fn decompress_frame(encoded: &[u8]) -> Result<Vec<u8>, String> {
    if encoded.len() < 4 {
        return Err("Truncated frame header".to_string());
    }
    let expected_len = u32::from_le_bytes([encoded[0], encoded[1], encoded[2], encoded[3]]) as usize;
    if expected_len == 0 {
        if encoded.len() == 4 {
            return Ok(Vec::new());
        }
        return Err("Unexpected trailing bytes on zero-length frame".to_string());
    }
    if expected_len > MAX_DECODED_BYTES {
        return Err("Frame length exceeds safe ceiling".to_string());
    }
    if encoded.len() < 10 {
        return Err("Truncated rANS frequency table header".to_string());
    }

    let num_syms = u16::from_le_bytes([encoded[4], encoded[5]]) as usize;
    if num_syms == 0 || num_syms > 256 {
        return Err("Invalid active symbol count".to_string());
    }
    let table_end = 6 + num_syms * 3;
    if encoded.len() < table_end + 4 {
        return Err("Truncated rANS symbol table or state".to_string());
    }

    let mut freq = [0u16; 256];
    let mut sum_f: u32 = 0;
    for i in 0..num_syms {
        let base = 6 + i * 3;
        let sym = encoded[base] as usize;
        let f = u16::from_le_bytes([encoded[base + 1], encoded[base + 2]]);
        if f == 0 || freq[sym] != 0 {
            return Err("Invalid or duplicate rANS symbol frequency".to_string());
        }
        freq[sym] = f;
        sum_f += f as u32;
    }
    if sum_f != PROB_SCALE {
        return Err("rANS probability table does not sum to 4096".to_string());
    }

    let mut cum_to_sym = [0u8; PROB_SCALE as usize];
    let mut cum = [0u32; 256];
    let mut running = 0usize;
    for s in 0..256 {
        let f = freq[s] as usize;
        if f > 0 {
            cum[s] = running as u32;
            for slot in running..(running + f) {
                cum_to_sym[slot] = s as u8;
            }
            running += f;
        }
    }

    let mut state = u32::from_le_bytes([
        encoded[table_end],
        encoded[table_end + 1],
        encoded[table_end + 2],
        encoded[table_end + 3],
    ]);
    let mut cursor = table_end + 4;
    let mask = PROB_SCALE - 1;
    let mut out = Vec::with_capacity(expected_len);

    for _ in 0..expected_len {
        let slot = (state & mask) as usize;
        let sym = cum_to_sym[slot];
        let f = freq[sym as usize] as u32;
        let c = cum[sym as usize];
        out.push(sym);
        state = f * (state >> PROB_BITS) + (slot as u32 - c);
        while state < RANS_BYTE_L {
            if cursor >= encoded.len() {
                if out.len() == expected_len {
                    break;
                }
                return Err("Unexpected EOF inside rANS bitstream".to_string());
            }
            state = (state << 8) | (encoded[cursor] as u32);
            cursor += 1;
        }
    }

    if out.len() != expected_len || state != RANS_BYTE_L || cursor != encoded.len() {
        return Err("Decoded rANS stream integrity check failed".to_string());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lossless_cell_roundtrip_and_malformed_abort() {
        let mut cell = vec![0x41u8; 4096];
        cell.extend_from_slice(b"pastanet-suite01-payload-header");
        cell.extend(std::iter::repeat(0x00u8).take(16384 - cell.len()));
        let enc = compress_frame(&cell);
        assert!(enc.len() < cell.len());
        let dec = decompress_frame(&enc).expect("decode");
        assert_eq!(dec, cell);

        // Fail closed on corrupted header sum
        let mut bad = enc.clone();
        bad[7] ^= 0x05;
        assert!(decompress_frame(&bad).is_err());
    }
}
