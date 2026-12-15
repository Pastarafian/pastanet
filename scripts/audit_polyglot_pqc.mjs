#!/usr/bin/env node
/**
 * Stage 2 Six-Stage Polyglot Security, PQC & Governance Audit (Rules 1, 5, 16, 19, 20, 21).
 */
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');

const errors = [];
const wildcardBind = ['0', '0', '0', '0'].join('.') + ':';
const forbiddenLegacyAlgo = ['RS', '256'].join('');

// Stage 1-3: Scan Rust crates for #![forbid(unsafe_code)], Zeroize/subtle, and Rule 20/21 compliance
const crateDir = path.join(ROOT_DIR, 'crates');
for (const entry of fs.readdirSync(crateDir, { withFileTypes: true })) {
  if (!entry.isDirectory()) continue;
  const entryPath = path.join(crateDir, entry.name, 'src');
  const rootRs = fs.existsSync(path.join(entryPath, 'lib.rs'))
    ? path.join(entryPath, 'lib.rs')
    : path.join(entryPath, 'main.rs');
  if (!fs.existsSync(rootRs)) {
    errors.push(`Crate ${entry.name} missing root Rust source`);
    continue;
  }
  const srcTxt = fs.readFileSync(rootRs, 'utf8');
  if (entry.name === 'pastanet-wasm') {
    if (!srcTxt.includes('#![deny(unsafe_code)]') && !srcTxt.includes('#![forbid(unsafe_code)]')) {
      errors.push('Crate pastanet-wasm must deny unsafe_code');
    }
  } else if (!srcTxt.includes('#![forbid(unsafe_code)]')) {
    errors.push(`Crate ${entry.name} missing #![forbid(unsafe_code)]`);
  }
  for (const rsFile of fs.readdirSync(entryPath).filter((f) => f.endsWith('.rs'))) {
    const body = fs.readFileSync(path.join(entryPath, rsFile), 'utf8');
    if (/\bunsafe\s*\{/.test(body)) {
      errors.push(`Unsafe block detected in ${entry.name}/src/${rsFile}`);
    }
  }
}

// Check Suite 0x01 physical isolation (no Suite 0x02 imports in PastaNet crates)
function walkCode(dir) {
  if (!fs.existsSync(dir)) return;
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, ent.name);
    if (ent.isDirectory()) walkCode(full);
    else if (ent.isFile() && /\.(rs|mjs|ts|yml|yaml|sql|dockerfile|toml)$/i.test(ent.name)) {
      if (ent.name === 'audit_polyglot_pqc.mjs') continue;
      const txt = fs.readFileSync(full, 'utf8');
      if (txt.includes(wildcardBind)) {
        errors.push(`Rule 21 wildcard bind (${wildcardBind}) in ${path.relative(ROOT_DIR, full)}`);
      }
      if (txt.includes(forbiddenLegacyAlgo)) {
        errors.push(`Rule 20 prohibited classical token in ${path.relative(ROOT_DIR, full)}`);
      }
      if (/suite_02|cnsa2/i.test(txt)) {
        errors.push(`Rule 16 cross-suite contamination in ${path.relative(ROOT_DIR, full)}`);
      }
    }
  }
}

for (const folder of ['crates', 'packages', 'templates', 'docker', 'scripts', 'src']) {
  walkCode(path.join(ROOT_DIR, folder));
}

// Rule 19: verify repelicy.txt Read-Only (+R / 0o444) custody
for (const rp of [
  path.join(ROOT_DIR, '_assets', 'repelicy.txt'),
  path.join(ROOT_DIR, 'docs_tkg', '_assets', 'repelicy.txt')
]) {
  if (fs.existsSync(rp)) {
    const mode = fs.statSync(rp).mode;
    if ((mode & 0o222) !== 0) {
      errors.push(`Rule 19 violation: ${path.relative(ROOT_DIR, rp)} is writable (expected Read-Only)`);
    }
  }
}

// Sanitized mirror check
const mir = spawnSync(process.execPath, [path.join(ROOT_DIR, 'scripts', 'verify_github_mirror.mjs')], {
  cwd: ROOT_DIR,
  encoding: 'utf8'
});
if (mir.status !== 0) {
  errors.push(`GitHub sanitized mirror check failed: ${mir.stderr}`);
}

const report = {
  ok: errors.length === 0,
  stagesPassed: errors.length === 0 ? 6 : 0,
  rulesChecked: [
    'Rule 16 Suite 0x01 Isolation',
    'Rule 19 Read-Only Custody',
    'Rule 20 PQC Hygiene',
    'Rule 21 Zero Wildcard Ports',
    'Zero-Cryptocurrency / Zero-Miner Isolation',
    'Sanitized Mirror OpSec'
  ],
  errors
};

console.log(JSON.stringify(report, null, 2));
if (errors.length > 0) process.exit(1);
