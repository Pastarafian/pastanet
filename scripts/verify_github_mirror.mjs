#!/usr/bin/env node
/**
 * Sanitized GitHub Public Mirror & Zero-PII Gate (`github.com/Pastarafian/pastanet`).
 * Ensures miner loops, internal codenames, third-party vendor brandings, and host PII/paths
 * stay absent from the public repository and compiled WASM binaries.
 */
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');

const BLOCKLIST_RE = new RegExp([
  'polyalgo',
  'briskli',
  'marli',
  'nanogpt',
  'sporestack',
  'kyun\\.sh',
  'weightsapi'
].join('|'), 'i');

const CRYPTO_BLOCKLIST_RE = new RegExp([
  'pastacoin',
  'pastaminer',
  'pastawallet',
  'pastahost',
  'pastacompute',
  'pastaai',
  'pastashop',
  'pastabackup',
  'pastastream',
  'pastavault',
  'monerod',
  'p2pool',
  'randomx',
  'stratum',
  'outproof',
  'btcpay',
  'premine',
  'coinbase',
  'monero-oxide'
].join('|'), 'i');

const HOST_PATH_RE = new RegExp([
  '[A-Za-z]:\\\\\\\\Users\\\\\\\\',
  '[A-Za-z]:/Users/',
  '[A-Za-z]:\\\\\\\\pasta(?:net|coin)',
  '[A-Za-z]:/pasta(?:net|coin)',
  '\\.gemini[\\\\/]',
  'antigravity[\\\\/]'
].join('|'), 'i');

const HOST_USER = os.userInfo().username;
const HOST_HOME_VARIANTS = [os.homedir(), os.homedir().replace(/\\/g, '/')].filter(Boolean);
const CHECK_HOST_USER = HOST_USER && HOST_USER.length >= 4 && !/^(root|user|admin|runner|node|rust|build)$/i.test(HOST_USER);
const HOST_USER_RE = CHECK_HOST_USER
  ? new RegExp(`(?:[\\\\/]${HOST_USER.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?:[\\\\/]|$)|\\b${HOST_USER.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\b)`, 'i')
  : null;

const SCAN_DIRS = ['assets', 'crates', 'packages', 'templates', 'docker', 'src', 'scripts', '.github'];
const ROOT_FILES = ['Cargo.toml', 'package.json', '.gitignore', '.dockerignore', 'robots.txt', 'README.md', 'SECURITY.md', 'CONTRIBUTING.md'];
const hits = [];

function checkText(rel, txt) {
  if (rel !== '.gitignore' && rel !== '.dockerignore' && BLOCKLIST_RE.test(txt)) {
    hits.push(`${rel} (blocklist)`);
  } else if (rel !== 'src/portal/donations.config.mjs' && CRYPTO_BLOCKLIST_RE.test(txt)) {
    hits.push(`${rel} (crypto-leak)`);
  }
  if (HOST_PATH_RE.test(txt) || HOST_HOME_VARIANTS.some((h) => txt.toLowerCase().includes(h.toLowerCase()))) {
    hits.push(`${rel} (host-path-pii)`);
  }
  if (HOST_USER_RE && HOST_USER_RE.test(txt)) {
    hits.push(`${rel} (host-user-pii)`);
  }
}

function scan(dir) {
  if (!fs.existsSync(dir)) return;
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, ent.name);
    if (ent.isDirectory()) scan(full);
    else if (ent.isFile() && /\.(rs|mjs|js|ts|css|html|svg|yml|yaml|sql|json|toml|md)$/i.test(ent.name)) {
      if (ent.name === 'verify_github_mirror.mjs' || ent.name === 'audit_polyglot_pqc.mjs') continue;
      const rel = path.relative(ROOT_DIR, full).replace(/\\/g, '/');
      checkText(rel, fs.readFileSync(full, 'utf8'));
    }
  }
}

for (const d of SCAN_DIRS) scan(path.join(ROOT_DIR, d));
for (const rf of ROOT_FILES) {
  const full = path.join(ROOT_DIR, rf);
  if (fs.existsSync(full)) checkText(rf, fs.readFileSync(full, 'utf8'));
}

// Scan compiled WASM binaries for any residual host path / username panic strings
for (const distDir of ['dist-dev', 'dist-prod', 'dist-live']) {
  const wasmPath = path.join(ROOT_DIR, distDir, 'pastanet_wasm.wasm');
  if (!fs.existsSync(wasmPath)) continue;
  const buf = fs.readFileSync(wasmPath);
  const winUsersBack = ['C:', 'Users', ''].join('\\');
  const winUsersFwd = ['C:', 'Users', ''].join('/');
  const needles = [
    ...HOST_HOME_VARIANTS,
    winUsersBack,
    winUsersFwd,
    ...(CHECK_HOST_USER ? [HOST_USER] : [])
  ];
  for (const n of needles) {
    if (buf.includes(Buffer.from(n, 'utf8'))) {
      hits.push(`${distDir}/pastanet_wasm.wasm (binary-pii:${n.slice(0, 12)})`);
      break;
    }
  }
}

if (hits.length > 0) {
  console.error(JSON.stringify({ ok: false, sanitizedMirror: false, zeroCryptoGate: false, zeroPiiGate: false, hits }));
  process.exit(1);
}
console.log(JSON.stringify({ ok: true, sanitizedMirror: true, zeroCryptoGate: true, zeroPiiGate: true, checkedDirs: SCAN_DIRS }));
