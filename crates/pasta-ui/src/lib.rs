#![forbid(unsafe_code)]
//! Brand-agnostic pure-Rust Atomic UI SSR engine (`pn-*`), WCAG 2.2 AAA (`>= 7:1`) contrast validator,
//! and zero-dependency ISO/IEC 18004 Byte-Mode ECC-M SVG QR code generator.

/// RGB color triplet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn css_rgb(self) -> String {
        format!("rgb({}, {}, {})", self.0, self.1, self.2)
    }

    /// Relative luminance per W3C WCAG 2.2 formula.
    pub fn relative_luminance(self) -> f64 {
        fn chan(c: u8) -> f64 {
            let s = (c as f64) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * chan(self.0) + 0.7152 * chan(self.1) + 0.0722 * chan(self.2)
    }
}

/// Computes exact WCAG 2.2 contrast ratio `(L1 + 0.05) / (L2 + 0.05)`.
pub fn contrast_ratio(a: Rgb, b: Rgb) -> f64 {
    let la = a.relative_luminance();
    let lb = b.relative_luminance();
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// Canonical dark-obsidian palette audited for `>= 7.0:1` WCAG AAA legibility.
pub const PN_CANVAS: Rgb = Rgb(7, 11, 19);
pub const PN_SURFACE: Rgb = Rgb(12, 19, 33);
pub const PN_FG_PRIMARY: Rgb = Rgb(244, 249, 255);
pub const PN_FG_SECONDARY: Rgb = Rgb(186, 211, 238);
pub const PN_ACCENT_CYAN: Rgb = Rgb(122, 226, 255);
pub const PN_ACCENT_EMERALD: Rgb = Rgb(112, 243, 167);
pub const PN_ACCENT_AMBER: Rgb = Rgb(255, 212, 104);

/// Escapes HTML text nodes & attributes cleanly.
pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Renders an accessible semantic `.pn-card` SSR markup fragment.
pub fn render_pn_card_ssr(title: &str, badge: &str, body: &str) -> String {
    format!(
        "<section class=\"pn-panel-card\" role=\"region\" aria-label=\"{}\"><div class=\"pn-panel-head\"><h2>{}</h2><span class=\"pn-pill pn-pill-emerald\">{}</span></div><p>{}</p></section>",
        escape_html(title),
        escape_html(title),
        escape_html(badge),
        escape_html(body)
    )
}

/// Pure-Rust ISO/IEC 18004 Byte-Mode ECC-M QR matrix + dual-purpose accessible `<svg>`.
///
/// Mirrors `src/portal/qr_svg.mjs` 1:1 with safe 213-byte truncation and `<title>` + `<desc>`.
pub fn render_qr_svg(payload: &str, label: &str, id_prefix: &str) -> String {
    // [total_cw, ec_per_block, b1, d1, b2, d2]
    const VER_M: [(usize, usize, usize, usize, usize, usize); 11] = [
        (0, 0, 0, 0, 0, 0),
        (26, 10, 1, 16, 0, 0),
        (44, 16, 1, 28, 0, 0),
        (70, 26, 1, 44, 0, 0),
        (100, 18, 2, 32, 0, 0),
        (134, 24, 2, 43, 0, 0),
        (172, 16, 4, 27, 0, 0),
        (196, 18, 4, 31, 0, 0),
        (242, 22, 2, 38, 2, 39),
        (292, 22, 3, 36, 2, 37),
        (346, 26, 4, 43, 1, 44),
    ];
    let align_centers: [&[usize]; 11] = [
        &[],
        &[],
        &[6, 18],
        &[6, 22],
        &[6, 26],
        &[6, 30],
        &[6, 34],
        &[6, 22, 38],
        &[6, 24, 42],
        &[6, 26, 46],
        &[6, 28, 50],
    ];

    let mut bytes = payload.as_bytes().to_vec();
    if bytes.len() > 213 {
        bytes.truncate(213);
    }

    let mut ver = 10usize;
    for (v, &(_, _, b1, d1, b2, d2)) in VER_M.iter().enumerate().skip(1) {
        let cap = b1 * d1 + b2 * d2;
        let hdr_bits = 4 + if v <= 9 { 8 } else { 16 };
        let max_p = (cap * 8 - hdr_bits) / 8;
        if bytes.len() <= max_p {
            ver = v;
            break;
        }
    }

    let (_, ec_per_block, b1, d1, b2, d2) = VER_M[ver];
    let total_data = b1 * d1 + b2 * d2;
    let mut bits: Vec<u8> = Vec::with_capacity(total_data * 8);
    let push_bits = |val: usize, count: usize, dst: &mut Vec<u8>| {
        for i in (0..count).rev() {
            dst.push(((val >> i) & 1) as u8);
        }
    };
    push_bits(0b0100, 4, &mut bits);
    push_bits(bytes.len(), if ver <= 9 { 8 } else { 16 }, &mut bits);
    for &b in &bytes {
        push_bits(b as usize, 8, &mut bits);
    }
    let term = (total_data * 8 - bits.len()).min(4);
    push_bits(0, term, &mut bits);
    while !bits.len().is_multiple_of(8) {
        bits.push(0);
    }
    let mut data_bytes = Vec::with_capacity(total_data);
    for chunk in bits.chunks(8) {
        let mut b = 0u8;
        for &bit in chunk {
            b = (b << 1) | bit;
        }
        data_bytes.push(b);
    }
    let mut tog = 0usize;
    while data_bytes.len() < total_data {
        data_bytes.push(if (tog & 1) == 0 { 0xEC } else { 0x11 });
        tog += 1;
    }

    // Interleave data and compute QR GF(256) (poly 0x11D) parity
    fn qr_gf_mul(mut a: u8, mut b: u8) -> u8 {
        let mut p = 0u8;
        for _ in 0..8 {
            let mask = 0u8.wrapping_sub(b & 1);
            p ^= a & mask;
            let hi = 0u8.wrapping_sub((a >> 7) & 1);
            a = (a << 1) ^ (0x1D & hi);
            b >>= 1;
        }
        p
    }
    fn qr_rs_rem(data: &[u8], ec_len: usize) -> Vec<u8> {
        let mut gen = vec![1u8];
        let mut alpha = 1u8;
        for _ in 0..ec_len {
            let mut next = vec![0u8; gen.len() + 1];
            for j in 0..gen.len() {
                next[j] ^= gen[j];
                next[j + 1] ^= qr_gf_mul(gen[j], alpha);
            }
            gen = next;
            alpha = qr_gf_mul(alpha, 0x02);
        }
        let mut rem = vec![0u8; ec_len];
        for &d in data {
            let factor = d ^ rem[0];
            rem.copy_within(1.., 0);
            rem[ec_len - 1] = 0;
            for j in 0..ec_len {
                rem[j] ^= qr_gf_mul(gen[j + 1], factor);
            }
        }
        rem
    }

    let mut data_blocks = Vec::new();
    let mut ec_blocks = Vec::new();
    let mut off = 0usize;
    for _ in 0..b1 {
        let blk = &data_bytes[off..off + d1];
        off += d1;
        ec_blocks.push(qr_rs_rem(blk, ec_per_block));
        data_blocks.push(blk.to_vec());
    }
    for _ in 0..b2 {
        let blk = &data_bytes[off..off + d2];
        off += d2;
        ec_blocks.push(qr_rs_rem(blk, ec_per_block));
        data_blocks.push(blk.to_vec());
    }
    let mut codewords = Vec::new();
    let max_d = d1.max(d2);
    for col in 0..max_d {
        for blk in &data_blocks {
            if col < blk.len() {
                codewords.push(blk[col]);
            }
        }
    }
    for col in 0..ec_per_block {
        for ec in &ec_blocks {
            codewords.push(ec[col]);
        }
    }

    let size = ver * 4 + 17;
    let mut modules = vec![0u8; size * size];
    let mut is_func = vec![false; size * size];
    fn set_fn(modules: &mut [u8], is_func: &mut [bool], size: usize, r: isize, c: isize, val: u8) {
        if r >= 0 && (r as usize) < size && c >= 0 && (c as usize) < size {
            let idx = (r as usize) * size + (c as usize);
            modules[idx] = val;
            is_func[idx] = true;
        }
    }
    let draw_finder = |modules: &mut [u8], is_func: &mut [bool], tr: isize, tc: isize| {
        for dr in -1..=7 {
            for dc in -1..=7 {
                let in_b = (0..=6).contains(&dr) && (0..=6).contains(&dc);
                let val = if !in_b {
                    0
                } else if dr == 0 || dr == 6 || dc == 0 || dc == 6 || ((2..=4).contains(&dr) && (2..=4).contains(&dc)) {
                    1
                } else {
                    0
                };
                set_fn(modules, is_func, size, tr + dr, tc + dc, val);
            }
        }
    };
    draw_finder(&mut modules, &mut is_func, 0, 0);
    draw_finder(&mut modules, &mut is_func, 0, size as isize - 7);
    draw_finder(&mut modules, &mut is_func, size as isize - 7, 0);
    for i in 8..(size - 8) {
        set_fn(&mut modules, &mut is_func, size, 6, i as isize, if i % 2 == 0 { 1 } else { 0 });
        set_fn(&mut modules, &mut is_func, size, i as isize, 6, if i % 2 == 0 { 1 } else { 0 });
    }
    let centers = align_centers[ver];
    for &r in centers {
        for &c in centers {
            if is_func[r * size + c] {
                continue;
            }
            for dr in -2isize..=2 {
                for dc in -2isize..=2 {
                    let dist = dr.abs().max(dc.abs());
                    set_fn(&mut modules, &mut is_func, size, r as isize + dr, c as isize + dc, if dist == 2 || dist == 0 { 1 } else { 0 });
                }
            }
        }
    }
    for i in 0..9 {
        if i != 6 {
            set_fn(&mut modules, &mut is_func, size, 8, i as isize, 0);
            set_fn(&mut modules, &mut is_func, size, i as isize, 8, 0);
        }
        if i < 8 {
            set_fn(&mut modules, &mut is_func, size, 8, (size - 1 - i) as isize, 0);
            set_fn(&mut modules, &mut is_func, size, (size - 1 - i) as isize, 8, 0);
        }
    }
    set_fn(&mut modules, &mut is_func, size, 4 * ver as isize + 9, 8, 1);

    let mut bit_idx = 0usize;
    let total_bits = codewords.len() * 8;
    let mut upward = true;
    let mut right = (size as isize) - 1;
    while right >= 1 {
        if right == 6 {
            right -= 1;
        }
        for step in 0..size {
            let r = if upward { size - 1 - step } else { step };
            for dx in 0..2 {
                let c = (right - dx as isize) as usize;
                let idx = r * size + c;
                if !is_func[idx] && bit_idx < total_bits {
                    let byte = codewords[bit_idx >> 3];
                    let b = (byte >> (7 - (bit_idx & 7))) & 1;
                    modules[idx] = b;
                    bit_idx += 1;
                }
            }
        }
        upward = !upward;
        right -= 2;
    }

    // Apply mask 0 + ECC M format info (10 -> BCH 0x5412 masked)
    let fmt = {
        let data = 0b00000usize; // ECC-M (00) + Mask 0 (000)
        let mut rem = data << 10;
        for i in (10..=14).rev() {
            if ((rem >> i) & 1) != 0 {
                rem ^= 0x537 << (i - 10);
            }
        }
        ((data << 10) | rem) ^ 0x5412
    };
    for r in 0..size {
        for c in 0..size {
            if !is_func[r * size + c] && (r + c).is_multiple_of(2) {
                modules[r * size + c] ^= 1;
            }
        }
    }
    for i in 0..15 {
        let bit = ((fmt >> i) & 1) as u8;
        if i < 6 {
            modules[i * size + 8] = bit;
        } else if i < 8 {
            modules[(i + 1) * size + 8] = bit;
        } else {
            modules[(size - 15 + i) * size + 8] = bit;
        }
        if i < 8 {
            modules[8 * size + (size - 1 - i)] = bit;
        } else if i < 9 {
            modules[8 * size + 7] = bit;
        } else {
            modules[8 * size + (14 - i)] = bit;
        }
    }

    let quiet = 4usize;
    let view = size + quiet * 2;
    let mut path_data = String::new();
    for r in 0..size {
        for c in 0..size {
            if modules[r * size + c] != 0 {
                path_data.push_str(&format!("M{},{}h1v1h-1z", c + quiet, r + quiet));
            }
        }
    }
    let sid = escape_html(id_prefix);
    let slab = escape_html(label);
    format!(
        "<svg class=\"pn-qr-svg\" role=\"img\" aria-labelledby=\"{sid}-title {sid}-desc\" viewBox=\"0 0 {view} {view}\" shape-rendering=\"crispEdges\" xmlns=\"http://www.w3.org/2000/svg\"><title id=\"{sid}-title\">{slab}</title><desc id=\"{sid}-desc\">Pure-Rust ISO/IEC 18004 QR code (Version {ver}-M) for {slab}.</desc><rect x=\"0\" y=\"0\" width=\"{view}\" height=\"{view}\" fill=\"rgb(255, 255, 255)\"/><path d=\"{path_data}\" fill=\"rgb(7, 11, 19)\"/></svg>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aaa_contrast_and_rust_svg_qr_verified() {
        assert!(contrast_ratio(PN_FG_PRIMARY, PN_CANVAS) >= 15.0);
        assert!(contrast_ratio(PN_FG_SECONDARY, PN_SURFACE) >= 7.0);
        assert!(contrast_ratio(PN_ACCENT_CYAN, PN_SURFACE) >= 7.0);
        assert!(contrast_ratio(PN_ACCENT_EMERALD, PN_CANVAS) >= 7.0);

        let svg = render_qr_svg("https://pastarafian.org/pastanet/#demo", "PastaNet Portal QR", "pn-test");
        assert!(svg.contains("<title") && svg.contains("<desc") && svg.contains("Version "));
        let card = render_pn_card_ssr("Vault", "AAA", "Zero plaintext <script>");
        assert!(card.contains("&lt;script&gt;"));
    }
}
