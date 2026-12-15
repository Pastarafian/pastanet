#!/usr/bin/env node
/**
 * PastaNet Stage 1 (build:hero v0.0.1) Static Generator & Self-Test (3-Surface Lean Core).
 *
 * Emits:
 *   dist-hero/robots.txt (Disallow: / per Rule 9)
 *   dist-hero/favicon.svg
 *   dist-hero/hero.css   (WCAG 2.2 AAA dark obsidian monospace styles)
 *   dist-hero/hero.html  (Self-contained Stage 1 3-Surface Lean Core Hero Workbench)
 */

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { renderQrSvg } from '../src/portal/qr_svg.mjs';
import { PASTANET_DONATION_METHODS } from '../src/portal/donations.config.mjs';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');
const SRC_PORTAL = path.join(ROOT_DIR, 'src', 'portal');
const DIST_HERO = path.join(ROOT_DIR, 'dist-hero');

function escHtml(s) {
  return String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function assertBuildSelfTest() {
  for (const method of PASTANET_DONATION_METHODS) {
    const svg = renderQrSvg(method.qrPayload, { label: `${method.ticker} QR`, idPrefix: `test-${method.id}` });
    if (!svg.includes('<svg') || !svg.includes('<title') || !svg.includes('<desc') || !svg.includes('</svg>')) {
      throw new Error(`QR self-test failed for ${method.ticker}`);
    }
  }
}

function inlinePortalModules() {
  const qrSrc = fs.readFileSync(path.join(SRC_PORTAL, 'qr_svg.mjs'), 'utf8')
    .replace(/^export\s+(?=function\s+)/gm, '');
  const cfgSrc = fs.readFileSync(path.join(SRC_PORTAL, 'donations.config.mjs'), 'utf8')
    .replace(/^export\s+(?=const\s+)/gm, '');
  const ecoSrc = fs.readFileSync(path.join(SRC_PORTAL, 'ecosystem_data.mjs'), 'utf8')
    .replace(/^export\s+(?=const\s+)/gm, '');
  const appSrc = fs.readFileSync(path.join(SRC_PORTAL, 'hero_app.mjs'), 'utf8')
    .replace(/^\s*import\s+[^;]+;\s*\r?\n/gm, '')
    .replace(/^export\s+(?=function\s+)/gm, '');

  return [
    '(function () {',
    '  "use strict";',
    qrSrc,
    cfgSrc,
    ecoSrc,
    appSrc,
    '  function boot() {',
    '    mountPastaNetHero();',
    '  }',
    '  if (document.readyState === "loading") {',
    '    document.addEventListener("DOMContentLoaded", boot);',
    '  } else {',
    '    boot();',
    '  }',
    '})();'
  ].join('\n').replace(/<\/script>/gi, '<\\/script>');
}

function buildHeroHtml(initialQrSvg) {
  const placeholderInputs = PASTANET_DONATION_METHODS.map((m) => `
    <div class="pn-placeholder-field">
      <label for="ph-${escHtml(m.id)}">${escHtml(m.ticker)} (${escHtml(m.name)}) — ${m.isPlaceholder ? 'placeholder handle' : 'verified endpoint'}</label>
      <input id="ph-${escHtml(m.id)}" class="pn-input" type="text" maxlength="140" data-placeholder-method="${escHtml(m.id)}" placeholder="${escHtml(m.address)}" autocomplete="off">
    </div>
  `).join('\n');

  const currencyTabs = PASTANET_DONATION_METHODS.map((m, idx) => `
    <button type="button" role="tab" class="pn-currency-tab" data-method-id="${escHtml(m.id)}" aria-selected="${idx === 0 ? 'true' : 'false'}">${escHtml(m.ticker)}</button>
  `).join('\n');

  const firstMethod = PASTANET_DONATION_METHODS[0];
  const bundledJs = inlinePortalModules();

  return `<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <meta name="robots" content="noindex, nofollow, noarchive, nosnippet">
  <meta name="referrer" content="no-referrer">
  <meta name="description" content="PastaNet Stage 1 3-surface Lean Core workbench showcasing 6-char PAKE, ~30s Hybrid Ratchet, self-certifying .pasta vanity URIs, pasta-ui/algos, starter templates, and 127.0.0.1 Presenter Console.">
  <link rel="canonical" href="https://pastarafian.org/pastanet/">
  <link rel="icon" type="image/svg+xml" href="./favicon.svg">
  <meta property="og:type" content="website">
  <meta property="og:title" content="PastaNet -- Lean Core P2P Mesh, Vanity URIs &amp; Presenter Freehost (Stage 1 v0.0.1)">
  <meta property="og:description" content="PastaNet Stage 1 3-surface Lean Core workbench showcasing 6-char PAKE, ~30s Hybrid Ratchet, self-certifying .pasta vanity URIs, pasta-ui/algos, starter templates, and 127.0.0.1 Presenter Console.">
  <meta property="og:url" content="https://pastarafian.org/pastanet/">
  <meta property="og:image" content="https://pastarafian.org/pastanet/favicon.svg">
  <meta name="twitter:card" content="summary">
  <meta name="twitter:title" content="PastaNet -- Lean Core P2P Mesh, Vanity URIs &amp; Presenter Freehost (Stage 1 v0.0.1)">
  <meta name="twitter:description" content="PastaNet Stage 1 3-surface Lean Core workbench showcasing 6-char PAKE, ~30s Hybrid Ratchet, self-certifying .pasta vanity URIs, pasta-ui/algos, starter templates, and 127.0.0.1 Presenter Console.">
  <meta name="twitter:image" content="https://pastarafian.org/pastanet/favicon.svg">
  <title>PastaNet -- Lean Core P2P Mesh, Vanity URIs &amp; Presenter Freehost (Stage 1 v0.0.1)</title>
  <link rel="stylesheet" href="./hero.css">
</head>
<body>
  <a class="pn-skip-link" href="#main-content">Skip to main workbench</a>

  <div class="pn-shell">
    <!-- Native Rust Collapsible Pillbar / 5-Char Deadman Switch Header -->
    <div class="pn-pillbar-shell" role="region" aria-label="Workstation Pillbar Controls">
      <div class="pn-pillbar-left">
        <span class="pn-pill">STAGE 1 // build:hero v0.0.1</span>
        <span class="pn-pill pn-pill-emerald">SUITE 0x01 HYBRID-PQC</span>
        <span id="pn-deadman-badge" class="pn-pill pn-pill-amber">DEADMAN: K7X9Q // CYCLE #1</span>
      </div>
      <div class="pn-pillbar-right">
        <button id="pn-deadman-cycle" type="button" class="pn-btn pn-btn-compact">Cycle Deadman</button>
        <button id="pn-cmd-open" type="button" class="pn-btn pn-btn-compact">Command Palette (Ctrl+K)</button>
        <button id="pn-pillbar-toggle" type="button" class="pn-btn pn-btn-compact" aria-expanded="true" aria-controls="pn-workbench-container">Collapse to 68px Pillbar</button>
      </div>
      <div id="pn-pillbar-status" class="pn-live-region" aria-live="polite"></div>
    </div>

    <!-- Stage 1 (build:hero v0.0.1) Mandatory 01..06 Consultation Header -->
    <section class="pn-consult-wrap" aria-label="Stage 1 Consultation Header">
      <div class="pn-consult-top">
        <div class="pn-consult-title-row">
          <span class="pn-pill">01..06 STAGE 1 CONSULTATION</span>
          <span class="pn-pill pn-pill-emerald">APACHE-2.0 // LEAN CORE 3-SURFACE</span>
        </div>
        <button id="pn-consult-toggle" type="button" class="pn-btn pn-btn-compact" aria-expanded="true" aria-controls="pn-consult-body">Hide Stage 1 Consultation Bar</button>
      </div>

      <div id="pn-consult-body">
        <div class="pn-slot-bar" role="tablist" aria-label="Consultation Sections 01 through 06">
          <button type="button" role="tab" class="pn-slot-btn" data-slot="placeholders" aria-selected="true">01 // PLACEHOLDERS</button>
          <button type="button" role="tab" class="pn-slot-btn" data-slot="privacy" aria-selected="false">02 // PRIVACY &amp; SECURITY</button>
          <button type="button" role="tab" class="pn-slot-btn" data-slot="regulations" aria-selected="false">03 // REGULATIONS</button>
          <button type="button" role="tab" class="pn-slot-btn" data-slot="design" aria-selected="false">04 // DESIGN CHOICES</button>
          <button type="button" role="tab" class="pn-slot-btn" data-slot="features" aria-selected="false">05 // FEATURES (3 SURFACES)</button>
          <button type="button" role="tab" class="pn-slot-btn" data-slot="issues" aria-selected="false">06 // KNOWN ISSUES</button>
        </div>

        <div class="pn-consult-panel pn-slot-panel" data-slot-panel="placeholders">
          <h2>01 // PLACEHOLDERS -- Passive Voluntary Support Handles (pastarafian.org)</h2>
          <p>PastaNet itself contains zero wallets, miners, swaps, or payment code (100% cleanroom P2P transport &amp; freehost). Passive voluntary community donation handles on <code>pastarafian.org/pastanet/</code> are loaded from <code>src/portal/donations.config.mjs</code>. Type any handle below to test offline bottom-right Donate card QR rendering.</p>
          <div class="pn-placeholder-grid">
            ${placeholderInputs}
          </div>
        </div>

        <div class="pn-consult-panel pn-slot-panel pn-hidden" data-slot-panel="privacy">
          <h2>02 // PRIVACY &amp; SECURITY -- Suite 0x01 Ratchet, Self-Certifying Vanity URIs &amp; Zero Telemetry</h2>
          <ul>
            <li><strong>Jittered ~30s Hybrid DH/PQC Ratchet:</strong> Per-packet <code>HKDF-SHA384</code> + 25-35s ephemeral <code>X25519 + ML-KEM-768</code> ratchets inside uniform 16 KB cells + Suurballe ASN-disjoint relay hopping across WebRTC / Blind Mesh / <code>Arti</code> / <code>emissary</code> / Headscale.</li>
            <li><strong>Self-Certifying <code>.pasta</code> Vanity URIs:</strong> Hostnames formatted as <code>&lt;label&gt;.&lt;key-fp&gt;.pasta</code> bound mathematically via <code>ML-DSA-65 + Ed25519</code> signatures inside the browser Service Worker (zero central registrar).</li>
            <li><strong>Zero External Beacons:</strong> Offline SVG QR rendering, Fano DDoS charts, and 6-char PAKE unlock run 100% client-side.</li>
          </ul>
        </div>

        <div class="pn-consult-panel pn-slot-panel pn-hidden" data-slot-panel="regulations">
          <h2>03 // REGULATIONS -- Rule 5 Cleanroom Scope &amp; Crawl Lock</h2>
          <ul>
            <li><strong>100% Cryptocurrency-Free Core:</strong> Zero wallets, miners, tokens, exchanges, stores, or commercial billing inside <code>PastaNet</code>; passive community donation QRs stay strictly separated on <code>pastarafian.org</code>.</li>
            <li><strong>Crawl Lock (Rule 9):</strong> Staging builds ship <code>Disallow: /</code>; live portal deploys scope <code>Disallow: /pastanet/</code> + <code>X-Robots-Tag: noindex, nofollow, noarchive</code>.</li>
          </ul>
        </div>

        <div class="pn-consult-panel pn-slot-panel pn-hidden" data-slot-panel="design">
          <h2>04 // DESIGN CHOICES -- &gt;= 7.0:1 WCAG AAA Palette &amp; Dual Rust/TS Parity</h2>
          <div class="pn-table-wrap">
            <table class="pn-table">
              <caption>Verified Foreground/Background Contrast Tokens and Clean URL Hierarchy</caption>
              <thead>
                <tr>
                  <th scope="col">Surface / Route</th>
                  <th scope="col">Foreground / Path</th>
                  <th scope="col">Contrast / Behavior</th>
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td><span class="pn-swatch-dot pn-swatch-canvas"></span><code>rgb(7, 11, 19)</code> Canvas</td>
                  <td><code>rgb(244, 249, 255)</code> Primary Text</td>
                  <td>17.2:1 WCAG AAA</td>
                </tr>
                <tr>
                  <td><span class="pn-swatch-dot pn-swatch-surface"></span><code>rgb(12, 19, 33)</code> Surface</td>
                  <td><code>rgb(122, 226, 255)</code> Cyan Accent</td>
                  <td>10.6:1 WCAG AAA</td>
                </tr>
                <tr>
                  <td><code>/pastanet/#&lt;hash&gt;</code> &amp; IPFS</td>
                  <td>Static 6-Char PAKE Gate &amp; Vanity Resolver</td>
                  <td><code>&lt;label&gt;.&lt;fp&gt;.pasta</code> + offline SDP fallback</td>
                </tr>
                <tr>
                  <td><code>127.0.0.1:4190</code></td>
                  <td>Local Container Presenter Web Console</td>
                  <td>Zero <code>0.0.0.0</code> public ports; <code>httpd</code> / <code>Axum</code> / Sidecar</td>
                </tr>
              </tbody>
            </table>
          </div>
        </div>

        <div class="pn-consult-panel pn-slot-panel pn-hidden" data-slot-panel="features">
          <h2>05 // FEATURES -- Lean Core 3-Surface PastaNet Architecture</h2>
          <ul>
            <li><strong>01 // Auth, Mesh &amp; Vanity:</strong> 6-char PAKE unlock, jittered ~30s Hybrid Ratchet across 5 zones, IPFS <code>CIDv1</code> &amp; Offline Manual SDP fallback, plus self-certifying <code>&lt;label&gt;.&lt;key-fp&gt;.pasta</code> vanity URIs.</li>
            <li><strong>02 // pasta-ui &amp; Algos:</strong> 4-target parity (<code>0-JS</code> CSS / <code>pasta-ui</code> Rust / <code>pasta-gui</code> 68px-&gt;600px Desktop / <code>pasta-ui-ts</code>) + Zero-CAPTCHA Fano DDoS shield + all 7 formally audited <code>pastanet-algos</code> + <code>PyTin</code> pipeline.</li>
            <li><strong>03 // Templates &amp; Console:</strong> 4 starter container templates (<code>Static/Docs Showcase</code>, <code>PastaChat + AI Chat</code>, <code>PastaDB</code>, <code>Universal Sidecar</code>) + <code>127.0.0.1:4190</code> Presenter Console + Dual-Forge &amp; Airgap Mesh Lab.</li>
          </ul>
        </div>

        <div class="pn-consult-panel pn-slot-panel pn-hidden" data-slot-panel="issues">
          <h2>06 // KNOWN ISSUES -- Stage 1 Simulation Boundaries</h2>
          <p>Stage 1 (<code>build:hero v0.0.1</code>) simulates P2P PAKE unlocks, vanity signing, and Fano burst metrics in client JS (Demo Code: <code>P7Q9X2</code>). Live Rust workspaces (<code>crates/*</code>), <code>Suite 0x01</code> WASM crypto, and the <code>--internal</code> pure-P2P Docker mesh lab run in Stage 2 (<code>build:dev v0.1.0</code>).</p>
        </div>
      </div>
    </section>

    <div id="pn-workbench-container">
      <!-- Primary Top Navigation & 3-Surface Switcher -->
      <header class="pn-surface-nav">
        <div class="pn-surface-top">
          <div class="pn-brand-lockup">
            <svg width="32" height="32" viewBox="0 0 32 32" role="img" aria-labelledby="pn-logo-title pn-logo-desc" xmlns="http://www.w3.org/2000/svg">
              <title id="pn-logo-title">PastaNet Encrypted Mesh Emblem</title>
              <desc id="pn-logo-desc">Interlocking hexagonal mesh icon representing peer-to-peer Suite 0x01 encrypted transport.</desc>
              <rect x="1" y="1" width="30" height="30" rx="7" fill="rgb(12, 19, 33)" stroke="rgb(122, 226, 255)" stroke-width="2"/>
              <path d="M10 11L16 7L22 11V19L16 25L10 19Z" fill="none" stroke="rgb(112, 243, 167)" stroke-width="2"/>
              <circle cx="16" cy="15" r="3" fill="rgb(122, 226, 255)"/>
            </svg>
            <div>
              <h1>PastaNet</h1>
              <div class="pn-brand-sub">Lean Core Suite 0x01 P2P Mesh, .pasta Vanity URIs, Website Templates &amp; Freehost // pastarafian.org/pastanet/</div>
            </div>
          </div>
          <span class="pn-pill pn-pill-emerald">0 PORTS ON 0.0.0.0</span>
        </div>

        <nav class="pn-primary-nav" aria-label="Primary Workbench Navigation">
          <div class="pn-surface-tabs" role="tablist" aria-label="PastaNet 3-Surface Lean Workbench">
            <button type="button" role="tab" class="pn-surface-tab" data-surface="vault" aria-selected="true">01 // Auth, Mesh &amp; Vanity</button>
            <button type="button" role="tab" class="pn-surface-tab" data-surface="pastaui" aria-selected="false">02 // pasta-ui &amp; Algos</button>
            <button type="button" role="tab" class="pn-surface-tab" data-surface="console" aria-selected="false">03 // Templates &amp; Console</button>
          </div>
        </nav>
      </header>

      <main id="main-content">
        <!-- Surface 01: 6-Char PAKE Auth, ~30s Hybrid Ratchet, IPFS/SDP Mirrors & Self-Certifying .pasta Vanity -->
        <section id="pn-panel-vault" data-surface-panel="vault" class="pn-vault-stage" aria-label="Auth Gate, Hybrid Ratchet and Vanity URIs">
          <div class="pn-vault-card">
            <div class="pn-panel-head">
              <div>
                <h2>Encrypted Peer Showcase Login (6-Char PAKE)</h2>
                <p>Zero files stored on this domain. Enter the single-use 6-character PAKE Access Code to unlock the P2P tunnel (Demo Code: <code>P7Q9X2</code>).</p>
              </div>
              <span class="pn-pill pn-pill-emerald">ARGON2ID PAKE</span>
            </div>

            <div class="pn-status-strip">
              <span id="pn-hash-status">Room Hash Extracted &amp; Scrubbed</span>
              <span>|</span>
              <span>Suite 0x01: X25519 + ML-KEM-768</span>
            </div>

            <form id="pn-code-form" class="pn-code-form" novalidate>
              <label class="pn-code-label" for="pn-access-code">6-Character Showcase Access Code (or Demo Code)</label>
              <input id="pn-access-code" class="pn-code-input" type="text" maxlength="6" minlength="6" inputmode="text" autocomplete="one-time-code" placeholder="------" required>
              <div class="pn-form-actions">
                <button id="pn-unlock-btn" type="submit" class="pn-btn pn-btn-primary">Unlock Peer Showcase</button>
                <button id="pn-fill-demo" type="button" class="pn-btn">Try Demo Code: P7Q9X2</button>
              </div>
              <div id="pn-auth-alert" class="pn-alert pn-hidden" role="alert" aria-live="assertive"></div>
            </form>

            <div id="pn-unlocked-state" class="pn-unlocked-box pn-hidden" aria-live="polite">
              <h3>Suite 0x01 P2P Tunnel Unlocked</h3>
              <p>Access Code verified cleanly against local PAKE transcript. The Service Worker mounts the peer container (<code>pastanet-httpd</code>, <code>httpd:2.4-alpine</code>, or sidecar) across all 5 mesh zones.</p>
              <div class="pn-form-actions">
                <button id="pn-lock-btn" type="button" class="pn-btn">Lock &amp; Return to Login Gate</button>
              </div>
            </div>

            <div class="pn-liability-box" role="note" aria-label="No-Liability and Zero-Custody Notice">
              <p><strong>NO-LIABILITY &amp; ZERO-CUSTODY NOTICE:</strong> This portal on <code>pastarafian.org/pastanet/</code> provides free open-source encrypted transport bootstrap code only. Neither <strong>Pastarafian</strong> nor <code>pastarafian.org</code> hosts cleartext user files or endorses peer content, and both accept <strong>zero liability</strong> for peer-streamed material.</p>
            </div>
          </div>

          <div class="pn-vault-card">
            <div class="pn-panel-head">
              <div>
                <h2>~30s Hybrid Ratchet, Mirrors &amp; <code>.pasta</code> Vanity URIs</h2>
                <p>Signal-style per-packet HKDF + jittered 25-35s X25519+ML-KEM-768 inside 16 KB cells + self-certifying PQC vanity URIs.</p>
              </div>
              <span class="pn-pill">ANTI-FINGERPRINT</span>
            </div>
            <code id="pn-ratchet-summary" class="pn-mono-val">Epoch #1 | Jittered Timer: 29s | Path: WebRTC (Zone 0x01)</code>
            <div class="pn-form-actions">
              <button id="pn-ratchet-hop-btn" type="button" class="pn-btn pn-btn-emerald">Trigger Make-Before-Break Hop &amp; Zeroize Key</button>
            </div>

            <div class="pn-subcard">
              <h3>Portal Mirror &amp; Offline Copy/Paste SDP Fallback</h3>
              <div class="pn-toggle-row" role="group" aria-label="Bootstrap Mirror Transport">
                <button type="button" class="pn-btn pn-btn-compact pn-mirror-btn" data-mirror="static" aria-pressed="true">pastarafian.org Static</button>
                <button type="button" class="pn-btn pn-btn-compact pn-mirror-btn" data-mirror="ipfs" aria-pressed="false">IPFS CIDv1 Mirror</button>
                <button type="button" class="pn-btn pn-btn-compact pn-mirror-btn" data-mirror="sdp" aria-pressed="false">Offline Manual SDP (0 Relays)</button>
              </div>
              <code id="pn-mirror-status" class="pn-mono-val">Origin: https://pastarafian.org/pastanet/ (Service Worker + Disallow: /pastanet/)</code>
            </div>

            <div class="pn-subcard">
              <h3>Self-Certifying <code>.pasta</code> Vanity URI (Zero Crypto / Zero Registrar)</h3>
              <label class="pn-field-label" for="pn-vanity-label">Preferred Label (bound to <code>ML-DSA-65 + Ed25519</code> key fingerprint)</label>
              <input id="pn-vanity-label" class="pn-input" type="text" maxlength="32" value="docs">
              <button id="pn-vanity-mint-btn" type="button" class="pn-btn pn-btn-primary pn-btn-compact">Mint &amp; Verify .pasta Vanity URI</button>
              <code id="pn-vanity-out" class="pn-mono-val"></code>
            </div>
          </div>
        </section>

        <!-- Surface 02: pasta-ui Dual Rust/Desktop/TS Engine, Fano DDoS Shield & Algos/PyTin -->
        <section id="pn-panel-pastaui" data-surface-panel="pastaui" class="pn-panel-card pn-hidden" aria-label="pasta-ui Dual Engine, DDoS Shield and Algos">
          <div class="pn-panel-head">
            <div>
              <h2><code>pasta-ui</code> Dual Rust/Desktop/TS Workbench, DDoS Shield &amp; <code>pastanet-algos</code></h2>
              <p>1:1 parity across progressive 0-JS CSS, Rust Axum/WASM, native Desktop GUI (68px-&gt;600px + Magnet CAS), and TypeScript.</p>
            </div>
            <span class="pn-pill pn-pill-emerald">WCAG 2.2 AAA &gt;= 7:1</span>
          </div>

          <div class="pn-grid-2">
            <div class="pn-subcard">
              <h3>4-Target Parity Inspector (Web SSR, Desktop GUI, TypeScript)</h3>
              <div class="pn-toggle-row" role="group" aria-label="Parity Target">
                <button type="button" class="pn-btn pn-btn-compact pn-parity-btn" data-parity="css" aria-pressed="true">0-JS CSS</button>
                <button type="button" class="pn-btn pn-btn-compact pn-parity-btn" data-parity="rust" aria-pressed="false">Rust Web (pasta-ui)</button>
                <button type="button" class="pn-btn pn-btn-compact pn-parity-btn" data-parity="gui" aria-pressed="false">Rust Desktop (pasta-gui)</button>
                <button type="button" class="pn-btn pn-btn-compact pn-parity-btn" data-parity="ts" aria-pressed="false">TypeScript (pasta-ui-ts)</button>
              </div>
              <pre id="pn-parity-code" class="pn-code-pre">/* Progressive 0-JS CSS Core (Tor Safest Mode Ready) */
.pn-card {
  background: rgb(12, 19, 33);
  border: 1px solid rgb(56, 92, 138);
  color: rgb(244, 249, 255); /* 16.0:1 AAA */
}
details.pn-drawer &gt; summary { min-height: 46px; }</pre>
            </div>

            <div class="pn-subcard">
              <h3>Zero-CAPTCHA 3-Layer DDoS &amp; Bot Shield (L1/L2/L3)</h3>
              <div id="pn-ddos-chart-mount"></div>
              <p id="pn-ddos-status">Baseline Poisson arrival F=0.92: legitimate browsers pass stateless WASM puzzle silently in ~22ms.</p>
              <button id="pn-ddos-burst-btn" type="button" class="pn-btn pn-btn-compact" aria-pressed="false">Simulate Botnet Spike (Fano + RFC 9577)</button>
            </div>
          </div>

          <div class="pn-subcard">
            <h3><code>crates/pastanet-algos</code> Formally Audited Grid &amp; Private <code>PyTin</code> Port Pipeline</h3>
            <p class="pn-donate-note">7 verified modules ported to clean Rust + TypeScript (true Suurballe residual paths, recursive vEB layout, Order-0 rANS, and secret-seeded Keyed FastCDC); private <code>Pastarafian/PyTin</code> repos ingest via AST -&gt; Lean 4 oracle -&gt; <code>#forbid(unsafe_code)</code> Rust/TS.</p>
            <label class="pn-field-label" for="pn-algo-search">Filter Verified Algorithms (Name, Crate, or Role)</label>
            <input id="pn-algo-search" class="pn-input" type="text" maxlength="80" placeholder="Search e.g. Shamir, Reed-Solomon, Suurballe, rANS, FastCDC...">
            <div class="pn-table-wrap">
              <table class="pn-table">
                <caption>Verified Algorithms Ported to Rust (crates/pastanet-algos) and TypeScript</caption>
                <thead>
                  <tr>
                    <th scope="col">Algorithm</th>
                    <th scope="col">Rust Function</th>
                    <th scope="col">Complexity</th>
                    <th scope="col">Formal Contract</th>
                    <th scope="col">PastaNet Role</th>
                  </tr>
                </thead>
                <tbody id="pn-algo-tbody"></tbody>
              </table>
            </div>
          </div>
        </section>

        <!-- Surface 03: 4 Starter Templates, 127.0.0.1 Presenter Console & Dual-Forge Lab -->
        <section id="pn-panel-console" data-surface-panel="console" class="pn-panel-card pn-hidden" aria-label="Website Templates, Presenter Console and Dual-Forge Lab">
          <div class="pn-panel-head">
            <div>
              <h2>Website Templates, <code>127.0.0.1:4190</code> Presenter Console &amp; Dual-Forge Lab</h2>
              <p>4 container templates (Static Showcase, PastaChat + AI Chat, PastaDB, Universal Sidecar), local Presenter Console, &amp; airgap mesh tests.</p>
            </div>
            <span class="pn-pill pn-pill-emerald">ZERO PEER IPS EXPOSED</span>
          </div>

          <div class="pn-grid-2">
            <div class="pn-subcard">
              <h3>4 Turnkey Website &amp; Container Templates</h3>
              <div class="pn-toggle-row" role="group" aria-label="Website Templates">
                <button type="button" class="pn-btn pn-btn-compact pn-template-btn" data-tpl="staticshowcase" aria-pressed="true">Static &amp; Docs</button>
                <button type="button" class="pn-btn pn-btn-compact pn-template-btn" data-tpl="pastachat" aria-pressed="false">PastaChat + AI Chat</button>
                <button type="button" class="pn-btn pn-btn-compact pn-template-btn" data-tpl="pastadb" aria-pressed="false">PastaDB (rusqlite/Loro)</button>
                <button type="button" class="pn-btn pn-btn-compact pn-template-btn" data-tpl="sidecar" aria-pressed="false">Universal Sidecar</button>
              </div>
              <code id="pn-template-out" class="pn-mono-val"></code>
            </div>

            <div class="pn-subcard">
              <h3>Dual-Origin Forge &amp; Airgapped Mesh Lab</h3>
              <button id="pn-testnet-run-btn" type="button" class="pn-btn pn-btn-primary pn-btn-compact">Run Simulated Airgap Mesh Lab &amp; 6-Stage Audit</button>
              <pre id="pn-testnet-out" class="pn-code-pre"></pre>
            </div>
          </div>

          <div class="pn-subcard">
            <h3>Local Container Presenter Web Console (<code>127.0.0.1:4190</code>)</h3>
            <div class="pn-console-grid">
              <article class="pn-invite-card">
                <h3>1. Shareable Invite Message</h3>
                <code id="pn-copy-msg" class="pn-mono-val">You are invited to a PastaNet showcase: https://pastarafian.org/pastanet/#7f9a4c12e08b31d6.9b4e2f7c10a8d5e3 (Code: P7Q9X2)</code>
                <button type="button" class="pn-btn pn-btn-compact" data-copy-target="pn-copy-msg" data-copy-label="invite message">Copy Invite Message</button>
              </article>
              <article class="pn-invite-card">
                <h3>2. Linux Container Upstream Engine</h3>
                <code id="pn-copy-upstream" class="pn-mono-val">pastanet-httpd (Axum 127.0.0.1:8081) // PASTANET_UPSTREAM=static-showcase:80</code>
                <button type="button" class="pn-btn pn-btn-compact" data-copy-target="pn-copy-upstream" data-copy-label="upstream config">Copy Upstream Spec</button>
              </article>
            </div>
            <div class="pn-toggle-row">
              <button id="pn-toggle-server" type="button" class="pn-btn pn-btn-compact">Server: pastanet-httpd (Rust Axum)</button>
              <button id="pn-toggle-collab" type="button" class="pn-btn pn-btn-compact" aria-pressed="false">--collab: OFF (Clean Freehost)</button>
              <button id="pn-toggle-obfuscate" type="button" class="pn-btn pn-btn-compact" aria-pressed="false">--obfuscate: OFF (Readable Assets)</button>
              <button id="pn-toggle-discoverable" type="button" class="pn-btn pn-btn-compact" aria-pressed="false">--discoverable: OFF (Disallow: / Default)</button>
              <button id="pn-toggle-tombstone" type="button" class="pn-btn pn-btn-compact" aria-pressed="false">TTE Expiry: 24h Live</button>
            </div>
            <code id="pn-console-cmd" class="pn-mono-val">docker run --rm -p 127.0.0.1:4190:4190 -v ./site:/srv/www:ro pastarafian/pastanet</code>
            <div id="pn-console-status" class="pn-live-region" aria-live="polite"></div>
          </div>
        </section>
      </main>

      <footer class="pn-site-footer" aria-label="Legal and Privacy Policy">
        <div class="pn-footer-bar">
          <span><strong>PastaNet</strong> (<code>Apache-2.0</code>) // Zero-Telemetry P2P Suite 0x01 Transport</span>
          <div class="pn-footer-links">
            <a class="pn-btn pn-btn-compact" href="#pn-privacy-policy">Privacy Policy</a>
            <a class="pn-btn pn-btn-compact" href="#pn-panel-vault">Terms &amp; Zero-Custody Notice</a>
          </div>
        </div>
        <details id="pn-privacy-policy" class="pn-privacy-details">
          <summary>Privacy Policy &amp; Zero-Telemetry Data Notice (GDPR / UK GDPR / CCPA)</summary>
          <p><strong>Zero Personal Data Collection:</strong> PastaNet sets zero tracking cookies, loads zero third-party analytics or font beacons, and logs zero client IP addresses or room URL fragments (<code>#&lt;hash&gt;</code> stays strictly inside browser memory).</p>
          <ul>
            <li><strong>Zero-Knowledge Ciphertext Only:</strong> Blind relays process only client-encrypted <code>Suite 0x01 (X25519 + ML-KEM-768 / XChaCha20-Poly1305)</code> frames without decryption keys.</li>
            <li><strong>Passive Support on pastarafian.org Only:</strong> <code>PastaNet</code> contains zero cryptocurrency, wallet, or billing modules; optional passive community support QR codes live strictly on <code>pastarafian.org/pastanet/</code>.</li>
          </ul>
        </details>
      </footer>
    </div>
  </div>

  <!-- Ctrl+K Command Palette Modal -->
  <div id="pn-cmd-backdrop" class="pn-cmd-backdrop pn-hidden" role="dialog" aria-modal="true" aria-labelledby="pn-cmd-title">
    <div class="pn-cmd-dialog">
      <div class="pn-panel-head">
        <h2 id="pn-cmd-title">PastaNet Command Palette</h2>
        <button id="pn-cmd-close" type="button" class="pn-btn pn-btn-compact">Close (Esc)</button>
      </div>
      <label class="pn-field-label" for="pn-cmd-search">Jump to Any of 3 Lean Core Workbench Surfaces</label>
      <input id="pn-cmd-search" class="pn-input" type="text" maxlength="80" placeholder="Filter (pake, ratchet, vanity, pasta, ui, algos, chat, db, console)...">
      <button type="button" class="pn-btn pn-cmd-item" data-cmd-surface="vault" data-cmd-search="login auth pake ipfs sdp ratchet vanity .pasta"><span>01 // 6-Char PAKE, ~30s Ratchet &amp; .pasta Vanity URIs</span><span>Jump</span></button>
      <button type="button" class="pn-btn pn-cmd-item" data-cmd-surface="pastaui" data-cmd-search="pasta-ui pasta-gui rust typescript algos pytin fano ddos rans suurballe"><span>02 // pasta-ui Dual, DDoS Shield &amp; Algos</span><span>Jump</span></button>
      <button type="button" class="pn-btn pn-cmd-item" data-cmd-surface="console" data-cmd-search="templates static pastachat ai chat pastadb sidecar forgejo console 404"><span>03 // Website Templates &amp; 127.0.0.1 Presenter Console</span><span>Jump</span></button>
    </div>
  </div>

  <!-- Fixed Bottom-Right Maintainer Signature & Expandable Donation Card Trigger -->
  <aside class="pn-footer-badge" aria-label="Maintainer Attribution and Donations">
    <span>Made with</span>
    <svg class="pn-heart-svg" viewBox="0 0 24 24" role="img" aria-labelledby="pn-heart-title pn-heart-desc" xmlns="http://www.w3.org/2000/svg">
      <title id="pn-heart-title">Heart</title>
      <desc id="pn-heart-desc">Solid coral heart emblem for Made with love by Pastarafian.</desc>
      <path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z" fill="rgb(255, 150, 168)"/>
    </svg>
    <span>by Pastarafian</span>
    <button id="pn-donate-btn" type="button" class="pn-donate-trigger" aria-expanded="false" aria-controls="pn-donate-card">Donate</button>
  </aside>

  <!-- Expandable Bottom-Right Passive Voluntary Donation SVG QR Card -->
  <section id="pn-donate-card" class="pn-donate-card pn-hidden" role="dialog" aria-modal="false" aria-labelledby="pn-donate-heading">
    <div class="pn-donate-head">
      <div>
        <h2 id="pn-donate-heading">Support Free PastaNet Hosting</h2>
        <span id="pn-donate-placeholder-badge" class="pn-pill ${firstMethod.isPlaceholder ? 'pn-pill-amber' : 'pn-pill-emerald'}">${firstMethod.isPlaceholder ? 'STAGE 1 PLACEHOLDER' : 'VERIFIED DIRECT'}</span>
      </div>
      <button id="pn-donate-close" type="button" class="pn-btn pn-btn-compact" aria-label="Close donation card">Close</button>
    </div>

    <p class="pn-donate-note">PastaNet is a free, open-source peer-to-peer showcase service. Voluntary donations help keep static bootstrap portals online for developers. QR codes are rendered 100% offline in your browser.</p>

    <div id="pn-currency-tabs" class="pn-currency-tabs" role="tablist" aria-label="Donation Currency Switcher">
      ${currencyTabs}
    </div>

    <div class="pn-qr-frame">
      <strong id="pn-donate-method-title">${escHtml(firstMethod.ticker)} -- ${escHtml(firstMethod.name)}</strong>
      <div id="pn-qr-mount">${initialQrSvg}</div>
      <code id="pn-donate-addr" class="pn-mono-val">${escHtml(firstMethod.address)}</code>
      <div class="pn-form-actions">
        <button id="pn-copy-donate" type="button" class="pn-btn pn-btn-primary pn-btn-compact">${firstMethod.actionType === 'link' ? 'Copy Link' : 'Copy Address'}</button>
        <a id="pn-donate-open-link" class="pn-btn pn-btn-compact pn-hidden" href="https://github.com/sponsors/Pastarafian" target="_blank" rel="noopener noreferrer">Open Sponsor Page</a>
      </div>
      <p id="pn-donate-note" class="pn-donate-note">${escHtml(firstMethod.note)}</p>
      <div id="pn-donate-status" class="pn-live-region" aria-live="polite"></div>
    </div>
  </section>

  <script>
${bundledJs}
  </script>
</body>
</html>
`;
}

function main() {
  assertBuildSelfTest();
  fs.mkdirSync(DIST_HERO, { recursive: true });

  fs.writeFileSync(path.join(DIST_HERO, 'robots.txt'), 'User-agent: *\nDisallow: /\n', 'utf8');
  fs.writeFileSync(
    path.join(DIST_HERO, 'favicon.svg'),
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" role="img" aria-labelledby="pn-fav-t pn-fav-d"><title id="pn-fav-t">PastaNet Icon</title><desc id="pn-fav-d">Hexagonal mesh icon for PastaNet.</desc><rect x="1" y="1" width="30" height="30" rx="7" fill="rgb(12, 19, 33)" stroke="rgb(122, 226, 255)" stroke-width="2"/><path d="M10 11L16 7L22 11V19L16 25L10 19Z" fill="none" stroke="rgb(112, 243, 167)" stroke-width="2"/><circle cx="16" cy="15" r="3" fill="rgb(122, 226, 255)"/></svg>\n',
    'utf8'
  );
  fs.copyFileSync(path.join(SRC_PORTAL, 'hero_styles.css'), path.join(DIST_HERO, 'hero.css'));

  const firstMethod = PASTANET_DONATION_METHODS[0];
  const initialQrSvg = renderQrSvg(firstMethod.qrPayload, {
    label: `${firstMethod.ticker} Donation QR Code`,
    idPrefix: `pn-qr-${firstMethod.id}`
  });
  const htmlOut = buildHeroHtml(initialQrSvg);
  fs.writeFileSync(path.join(DIST_HERO, 'hero.html'), htmlOut, 'utf8');

  process.stdout.write(`BUILT_STAGE_1_HERO=${path.join(DIST_HERO, 'hero.html')} (${Buffer.byteLength(htmlOut, 'utf8')} bytes)\n`);
}

main();
