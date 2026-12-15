#!/usr/bin/env node
/**
 * PastaNet Stage 3a (build:prod v1.0.0) Self-Hosted Production Builder.
 *
 * Strips the Stage 1/2 01..06 Consultation Header, compiles release Rust-WASM
 * with host path remapping, enforces zero placeholders/debug logs, and keeps
 * robots.txt disallowed by default for self-hosted Peer Containers until an
 * operator explicitly enables `--discoverable`.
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
const DEFAULT_TARGET_DIR = path.join(os.tmpdir(), 'pastanet-cargo-target');

function buildWasmBinary() {
  const runCargo = path.join(ROOT_DIR, 'scripts', 'run_cargo.mjs');
  const res = spawnSync(
    process.execPath,
    [runCargo, 'build', '-p', 'pastanet-wasm', '--target', 'wasm32-unknown-unknown', '--release'],
    { cwd: ROOT_DIR, stdio: 'inherit', shell: false }
  );
  if (res.status !== 0) {
    throw new Error(`pastanet-wasm release build failed with exit code ${res.status}`);
  }
  const targetDir = process.env.PASTANET_CARGO_TARGET_DIR || DEFAULT_TARGET_DIR;
  const wasmSrc = path.join(targetDir, 'wasm32-unknown-unknown', 'release', 'pastanet_wasm.wasm');
  if (!fs.existsSync(wasmSrc)) {
    throw new Error(`Compiled WASM binary missing at ${wasmSrc}`);
  }
  const wasmBuf = fs.readFileSync(wasmSrc);
  const hostUser = os.userInfo().username;
  const checkHostUser = hostUser && hostUser.length >= 4 && !/^(root|user|admin|runner|node|rust|build)$/i.test(hostUser);
  const winUsersBack = ['C:', 'Users', ''].join('\\');
  const winUsersFwd = ['C:', 'Users', ''].join('/');
  const piiNeedles = [
    os.homedir(),
    os.homedir().replace(/\\/g, '/'),
    winUsersBack,
    winUsersFwd,
    ...(checkHostUser ? [hostUser] : [])
  ];
  for (const needle of piiNeedles) {
    if (needle && wasmBuf.includes(Buffer.from(needle, 'utf8'))) {
      throw new Error(`Host path PII leaked into compiled WASM binary: ${needle}`);
    }
  }
  return wasmSrc;
}

function inlineStage3PortalJs() {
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
    '  function bootStage3() {',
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
    '    document.addEventListener("DOMContentLoaded", bootStage3);',
    '  } else {',
    '    bootStage3();',
    '  }',
    '})();'
  ].join('\n').replace(/<\/script>/gi, '<\\/script>');
}

function assertStage3Clean(htmlOut) {
  for (const m of PASTANET_DONATION_METHODS) {
    if (m.isPlaceholder || /PLACEHOLDER_SET_/i.test(m.address) || /PLACEHOLDER_SET_/i.test(m.qrPayload)) {
      throw new Error(`Unconfirmed donation placeholder in Stage 3 config: ${m.id}`);
    }
    renderQrSvg(m.qrPayload, { label: `${m.ticker} QR`, idPrefix: `pn-s3-check-${m.id}` });
  }
  const forbidden = [
    { re: /\bisPlaceholder\s*:\s*true\b/i, msg: 'isPlaceholder token leaked into Stage 3 bundle' },
    { re: /PLACEHOLDER_SET_/, msg: 'PLACEHOLDER_SET_ handle leaked into Stage 3 bundle' },
    { re: /\bconsole\.(log|debug)\s*\(/, msg: 'Debug console statement found in Stage 3 bundle' },
    { re: /pn-consult-wrap/, msg: 'Stage 1 consultation header not stripped from Stage 3 bundle' }
  ];
  for (const chk of forbidden) {
    if (chk.re.test(htmlOut)) {
      throw new Error(chk.msg);
    }
  }
}

export function buildStage3Bundle({
  outDir,
  stageBadge = 'STAGE 3 // build:prod v1.0.0',
  titleSuffix = 'Production v1.0.0',
  discoverable = false
}) {
  // Always rebuild Stage 1 HTML source from current templates & donation config
  const heroRun = spawnSync(process.execPath, [path.join(ROOT_DIR, 'scripts', 'build_hero.mjs')], {
    cwd: ROOT_DIR,
    stdio: 'inherit',
    shell: false
  });
  if (heroRun.status !== 0) {
    throw new Error(`Stage 1 base build failed with exit code ${heroRun.status}`);
  }

  const distHeroHtml = path.join(ROOT_DIR, 'dist-hero', 'hero.html');
  const baseHtml = fs.readFileSync(distHeroHtml, 'utf8');
  const wasmSrc = buildWasmBinary();
  const jsOut = inlineStage3PortalJs();

  fs.mkdirSync(outDir, { recursive: true });
  fs.copyFileSync(wasmSrc, path.join(outDir, 'pastanet_wasm.wasm'));
  fs.copyFileSync(path.join(SRC_PORTAL, 'hero_styles.css'), path.join(outDir, 'pastanet.css'));
  fs.copyFileSync(path.join(SRC_PORTAL, 'sw.mjs'), path.join(outDir, 'sw.js'));
  fs.writeFileSync(
    path.join(outDir, 'favicon.svg'),
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" role="img" aria-labelledby="pn-fav-t pn-fav-d"><title id="pn-fav-t">PastaNet Icon</title><desc id="pn-fav-d">Hexagonal mesh icon for PastaNet Stage 3.</desc><rect x="1" y="1" width="30" height="30" rx="7" fill="rgb(12, 19, 33)" stroke="rgb(122, 226, 255)" stroke-width="2"/><path d="M10 11L16 7L22 11V19L16 25L10 19Z" fill="none" stroke="rgb(112, 243, 167)" stroke-width="2"/><circle cx="16" cy="15" r="3" fill="rgb(122, 226, 255)"/></svg>\n',
    'utf8'
  );

  let htmlOut = baseHtml
    .replace(
      /\s*<!-- Stage 1 \(build:hero v0\.0\.1\) Mandatory 01\.\.06 Consultation Header -->\s*<section class="pn-consult-wrap"[\s\S]*?<\/section>/,
      ''
    )
    .replace(
      /<title>[^<]*<\/title>/,
      `<title>PastaNet -- Lean Core P2P Mesh, Vanity URIs &amp; Presenter Freehost (${titleSuffix})</title>`
    )
    .replace(/PastaNet Stage 1 3-surface/g, 'PastaNet 3-surface')
    .replace(/\(Stage 1 v0\.0\.1\)/g, `(${titleSuffix})`)
    .replace('./hero.css', './pastanet.css')
    .replace('STAGE 1 // build:hero v0.0.1', stageBadge)
    .replace(
      '<span class="pn-pill pn-pill-emerald">SUITE 0x01 HYBRID-PQC</span>',
      '<span id="pn-wasm-status-pill" class="pn-pill pn-pill-emerald">SUITE 0x01 // RUST-WASM</span>'
    )
    .replace(/<script>[\s\S]*<\/script>/, `<script>\n${jsOut}\n  </script>`);

  if (discoverable) {
    htmlOut = htmlOut.replace(
      '<meta name="robots" content="noindex, nofollow, noarchive, nosnippet">',
      '<meta name="robots" content="index, follow">'
    );
    fs.writeFileSync(
      path.join(outDir, 'robots.txt'),
      [
        'User-agent: *',
        'Allow: /',
        'Disallow: /api/',
        'Disallow: /.pasta/',
        'Sitemap: https://pastarafian.org/pastanet/sitemap.xml',
        ''
      ].join('\n'),
      'utf8'
    );
    const today = new Date().toISOString().slice(0, 10);
    fs.writeFileSync(
      path.join(outDir, 'sitemap.xml'),
      [
        '<?xml version="1.0" encoding="UTF-8"?>',
        '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
        '  <url>',
        '    <loc>https://pastarafian.org/pastanet/</loc>',
        `    <lastmod>${today}</lastmod>`,
        '    <changefreq>weekly</changefreq>',
        '    <priority>1.0</priority>',
        '  </url>',
        '</urlset>',
        ''
      ].join('\n'),
      'utf8'
    );
  } else {
    fs.writeFileSync(path.join(outDir, 'robots.txt'), 'User-agent: *\nDisallow: /\n', 'utf8');
  }

  assertStage3Clean(htmlOut);
  fs.writeFileSync(path.join(outDir, 'index.html'), htmlOut, 'utf8');

  return {
    indexPath: path.join(outDir, 'index.html'),
    bytes: Buffer.byteLength(htmlOut, 'utf8'),
    wasmBytes: fs.statSync(path.join(outDir, 'pastanet_wasm.wasm')).size
  };
}

const isCli = process.argv[1] && path.resolve(process.argv[1]) === path.resolve(__filename);
if (isCli) {
  const res = buildStage3Bundle({
    outDir: path.join(ROOT_DIR, 'dist-prod'),
    stageBadge: 'STAGE 3 // build:prod v1.0.0',
    titleSuffix: 'Production v1.0.0',
    discoverable: false
  });
  process.stdout.write(`BUILT_STAGE_3_PROD=${res.indexPath} (${res.bytes} bytes, wasm=${res.wasmBytes} bytes, robots=Disallow:/)\n`);
}
