#!/usr/bin/env node
/**
 * Invoke Cargo with MinGW GCC on PATH and CARGO_TARGET_DIR outside the workspace
 * so cryptographic MANIFEST.sha256 custody stays 100% clean, while remapping host
 * path prefixes so compiled binaries embed zero local usernames or drive paths.
 */
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');

const DEFAULT_TARGET_DIR = path.join(os.tmpdir(), 'pastanet-cargo-target');

function buildRemapFlags(env, targetDir) {
  const homeDir = os.homedir();
  const cargoHome = env.CARGO_HOME || path.join(homeDir, '.cargo');
  const rustupHome = env.RUSTUP_HOME || path.join(homeDir, '.rustup');
  const pairs = [
    [ROOT_DIR, '/workspace'],
    [cargoHome, '/cargo'],
    [rustupHome, '/rustup'],
    [targetDir, '/target'],
    [homeDir, '/home/builder']
  ];
  const flags = [];
  const seen = new Set();
  for (const [fromRaw, to] of pairs) {
    if (!fromRaw) continue;
    const variants = [fromRaw, fromRaw.replace(/\\/g, '/'), fromRaw.replace(/\//g, '\\')];
    for (const v of variants) {
      const rule = `--remap-path-prefix=${v}=${to}`;
      if (!seen.has(rule)) {
        seen.add(rule);
        flags.push(rule);
      }
    }
  }
  const prevEncoded = env.CARGO_ENCODED_RUSTFLAGS ? env.CARGO_ENCODED_RUSTFLAGS.split('\x1f').filter(Boolean) : [];
  return [...prevEncoded, ...flags].join('\x1f');
}

function main() {
  const args = process.argv.slice(2);
  if (args.length === 0) {
    process.stderr.write('Usage: node ./scripts/run_cargo.mjs <cargo-args...>\n');
    process.exit(2);
  }

  const targetDir = process.env.PASTANET_CARGO_TARGET_DIR || DEFAULT_TARGET_DIR;
  fs.mkdirSync(targetDir, { recursive: true });

  const env = { ...process.env };
  const mingwBin = 'C:\\msys64\\mingw64\\bin';
  if (process.platform === 'win32' && fs.existsSync(mingwBin)) {
    const currentPath = env.PATH || env.Path || '';
    env.PATH = `${mingwBin};${currentPath}`;
  }
  env.CARGO_TARGET_DIR = targetDir;
  env.CARGO_ENCODED_RUSTFLAGS = buildRemapFlags(env, targetDir);

  const res = spawnSync('cargo', args, {
    cwd: ROOT_DIR,
    env,
    stdio: 'inherit',
    shell: false
  });

  if (res.error) {
    process.stderr.write(`Failed to spawn cargo: ${res.error.message}\n`);
    process.exit(1);
  }
  process.exit(res.status ?? 1);
}

main();
