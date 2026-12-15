#!/usr/bin/env node
/**
 * PastaNet Stage 2 (build:dev v0.1.0) Live Rust-WASM Application Builder.
 *
 * Compiles `pastanet-wasm` to `wasm32-unknown-unknown` and emits:
 *   dist-dev/robots.txt (Disallow: / per Rule 9)
 *   dist-dev/favicon.svg
 *   dist-dev/pastanet.css
 *   dist-dev/pastanet_wasm.wasm
 *   dist-dev/sw.js
 *   dist-dev/index.html
 */

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { renderQrSvg } from '../src/portal/qr_svg.mjs';
import { PASTANET_DONATION_METHODS } from '../src/portal/donations.config.mjs';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');
const SRC_PORTAL = path.join(ROOT_DIR, 'src', 'portal');
const DIST_DEV = path.join(ROOT_DIR, 'dist-dev');
const DEFAULT_TARGET_DIR = path.join(os.tmpdir(), 'pastanet-cargo-target');

function escHtml(s) {
  return String(s ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function buildWasmBinary() {
  const runCargo = path.join(ROOT_DIR, 'scripts', 'run_cargo.mjs');
  const res = spawnSync(
    process.execPath,
    [runCargo, 'build', '-p', 'pastanet-wasm', '--target', 'wasm32-unknown-unknown', '--release'],
    { cwd: ROOT_DIR, stdio: 'inherit', shell: false }
  );
  if (res.status !== 0) {
    throw new Error(`pastanet-wasm build failed with exit code ${res.status}`);
  }
  const targetDir = process.env.PASTANET_CARGO_TARGET_DIR || DEFAULT_TARGET_DIR;
  const wasmSrc = path.join(targetDir, 'wasm32-unknown-unknown', 'release', 'pastanet_wasm.wasm');
  if (!fs.existsSync(wasmSrc)) {
    throw new Error(`Compiled WASM binary missing at ${wasmSrc}`);
  }
  return wasmSrc;
}

function inlineStage2PortalJs() {
  const qrSrc = fs.readFileSync(path.join(SRC_PORTAL, 'qr_svg.mjs'), 'utf8')
    .replace(/^export\s+(?=function\s+)/gm, '');
  const cfgSrc = fs.readFileSync(path.join(SRC_PORTAL, 'donations.config.mjs'), 'utf8')
    .replace(/^export\s+(?=const\s+)/gm, '');
  const ecoSrc = fs.readFileSync(path.join(SRC_PORTAL, 'ecosystem_data.mjs'), 'utf8')
    .replace(/^export\s+(?=const\s+)/gm, '');
  const wasmBridgeSrc = fs.readFileSync(path.join(SRC_PORTAL, 'wasm_client.mjs'), 'utf8')
    .replace(/^export\s+(?=async\s+function\s+)/gm, '');
  const appSrc = fs.readFileSync(path.join(SRC_PORTAL, 'hero_app.mjs'), 'utf8')
    .replace(/^\s*import\s+[^;]+;\s*\r?\n/gm, '')
    .replace(/^export\s+(?=function\s+)/gm, '');

  return [
    '(function () {',
    '  "use strict";',
    qrSrc,
    cfgSrc,
    ecoSrc,
    wasmBridgeSrc,
    appSrc,
    '  function bootStage2() {',
    '    mountPastaNetHero();',
    '    if ("serviceWorker" in navigator && window.location.pathname.startsWith("/pastanet/")) {',
    '      navigator.serviceWorker.register("./sw.js").catch(() => undefined);',
    '    }',
    '    initPastaWasmBridge("./pastanet_wasm.wasm").then((bridge) => {',
    '      if (!bridge) return;',
    '      window.__PASTANET_WASM__ = bridge;',
    '      const pill = document.getElementById("pn-wasm-status-pill");',
    '      if (pill) pill.setAttribute("data-wasm-ready", "true");',
    '      window.dispatchEvent(new Event("pastanet:wasm-ready"));',
    '    }).catch(() => undefined);',
    '  }',
    '  if (document.readyState === "loading") {',
    '    document.addEventListener("DOMContentLoaded", bootStage2);',
    '  } else {',
    '    bootStage2();',
    '  }',
    '})();'
  ].join('\n').replace(/<\/script>/gi, '<\\/script>');
}

function buildStage2Html() {
  const heroBuilderSrc = fs.readFileSync(path.join(ROOT_DIR, 'scripts', 'build_hero.mjs'), 'utf8');
  const distHeroHtml = path.join(ROOT_DIR, 'dist-hero', 'hero.html');
  if (!fs.existsSync(distHeroHtml) && heroBuilderSrc) {
    spawnSync(process.execPath, [path.join(ROOT_DIR, 'scripts', 'build_hero.mjs')], {
      cwd: ROOT_DIR,
      stdio: 'inherit'
    });
  }
  const baseHtml = fs.readFileSync(distHeroHtml, 'utf8');
  const jsOut = inlineStage2PortalJs();
  const stage2Banner = '<!-- PastaNet Stage 2 (build:dev v0.1.0) Verified Local Test Build -->';

  return baseHtml
    .replace(/<title>[^<]*<\/title>/, '<title>PastaNet -- Lean Core P2P Mesh, Vanity URIs &amp; Presenter Freehost (Stage 2 v0.1.0)</title>')
    .replace(/PastaNet Stage 1 3-surface/g, 'PastaNet Stage 2 3-surface')
    .replace(/\(Stage 1 v0\.0\.1\)/g, '(Stage 2 v0.1.0)')
    .replace('./hero.css', './pastanet.css')
    .replace('STAGE 1 // build:hero v0.0.1', 'STAGE 2 // build:dev v0.1.0')
    .replace(
      '<span class="pn-pill pn-pill-emerald">SUITE 0x01 HYBRID-PQC</span>',
      '<span id="pn-wasm-status-pill" class="pn-pill pn-pill-emerald">SUITE 0x01 // RUST-WASM</span>'
    )
    .replace('01..06 STAGE 1 CONSULTATION', 'STAGE 2 DEV STATUS')
    .replace('<body>', `<body>\n  ${stage2Banner}`)
    .replace(/<script>[\s\S]*<\/script>/, `<script>\n${jsOut}\n  </script>`);
}

function main() {
  fs.mkdirSync(DIST_DEV, { recursive: true });
  const wasmSrc = buildWasmBinary();
  fs.copyFileSync(wasmSrc, path.join(DIST_DEV, 'pastanet_wasm.wasm'));
  fs.writeFileSync(path.join(DIST_DEV, 'robots.txt'), 'User-agent: *\nDisallow: /\n', 'utf8');
  fs.writeFileSync(
    path.join(DIST_DEV, 'favicon.svg'),
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" role="img" aria-labelledby="pn-fav-t pn-fav-d"><title id="pn-fav-t">PastaNet Icon</title><desc id="pn-fav-d">Hexagonal mesh icon for PastaNet Stage 2.</desc><rect x="1" y="1" width="30" height="30" rx="7" fill="rgb(12, 19, 33)" stroke="rgb(122, 226, 255)" stroke-width="2"/><path d="M10 11L16 7L22 11V19L16 25L10 19Z" fill="none" stroke="rgb(112, 243, 167)" stroke-width="2"/><circle cx="16" cy="15" r="3" fill="rgb(122, 226, 255)"/></svg>\n',
    'utf8'
  );
  fs.copyFileSync(path.join(SRC_PORTAL, 'hero_styles.css'), path.join(DIST_DEV, 'pastanet.css'));
  fs.copyFileSync(path.join(SRC_PORTAL, 'sw.mjs'), path.join(DIST_DEV, 'sw.js'));

  const firstMethod = PASTANET_DONATION_METHODS[0];
  renderQrSvg(firstMethod.qrPayload, { label: `${firstMethod.ticker} QR`, idPrefix: 'pn-dev-check' });

  const htmlOut = buildStage2Html();
  fs.writeFileSync(path.join(DIST_DEV, 'index.html'), htmlOut, 'utf8');
  const wasmSize = fs.statSync(path.join(DIST_DEV, 'pastanet_wasm.wasm')).size;
  process.stdout.write(
    `BUILT_STAGE_2_DEV=${path.join(DIST_DEV, 'index.html')} (${Buffer.byteLength(htmlOut, 'utf8')} bytes, wasm=${wasmSize} bytes)\n`
  );
}

main();
