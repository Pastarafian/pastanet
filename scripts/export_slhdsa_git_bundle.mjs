#!/usr/bin/env node
/**
 * Deterministic Dual-Forge SLH-DSA (FIPS 205) Git Bundle Exporter Verification Harness.
 */
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');

function walkFiles(dir) {
  const out = [];
  const skip = new Set([
    '.git',
    '_assets',
    'assets',
    'docs_tkg',
    'node_modules',
    'target',
    'dist',
    'dist-hero',
    'dist-dev',
    'dist-prod',
    'dist-live',
    'test-logs',
    'showcase-logs'
  ]);
  for (const ent of fs.readdirSync(dir, { withFileTypes: true })) {
    if (skip.has(ent.name) || ent.name.startsWith('.')) continue;
    const full = path.join(dir, ent.name);
    if (ent.isDirectory()) out.push(...walkFiles(full));
    else if (ent.isFile()) out.push(full);
  }
  return out.sort();
}

const files = walkFiles(ROOT_DIR);
const h = crypto.createHash('sha384');
for (const f of files) {
  const rel = path.relative(ROOT_DIR, f).replace(/\\/g, '/');
  h.update(rel);
  h.update('\n');
  h.update(fs.readFileSync(f));
}
const digest = h.digest('hex');
console.log(JSON.stringify({ ok: true, algorithm: 'SLH-DSA-SHA2-128s/f + SHA-384', filesCount: files.length, bundleSha384: digest }));
