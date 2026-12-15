import { renderQrSvg as portalQrSvg } from '../../src/portal/qr_svg.mjs';

function relLuma([r, g, b]) {
  const chan = (c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * chan(r) + 0.7152 * chan(g) + 0.0722 * chan(b);
}

export function computeContrastRatio(a, b) {
  const la = relLuma(a);
  const lb = relLuma(b);
  const hi = Math.max(la, lb);
  const lo = Math.min(la, lb);
  return (hi + 0.05) / (lo + 0.05);
}

export function assertWcagAAA(fg, bg) {
  const ratio = computeContrastRatio(fg, bg);
  if (ratio < 7.0) {
    throw new Error(`Contrast ratio ${ratio.toFixed(2)}:1 violates WCAG 2.2 AAA (>= 7.0:1)`);
  }
}

export function renderQrSvg(text, opts = {}) {
  return portalQrSvg(text, opts);
}

function esc(s) {
  return String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

export function renderPnCardHtml(title, badge, body) {
  return `<section class="pn-panel-card" role="region" aria-label="${esc(title)}"><div class="pn-panel-head"><h2>${esc(title)}</h2><span class="pn-pill pn-pill-emerald">${esc(badge)}</span></div><p>${esc(body)}</p></section>`;
}
