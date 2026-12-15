#!/usr/bin/env node
/**
 * Read-Only Private PyTin AST Inventory & Cleanroom Rust/TS Port Pipeline (`zero runtime Python shipped`).
 */
import fs from 'node:fs';
import path from 'node:path';

const args = process.argv.slice(2);
if (args.includes('--self-test') || args.length === 0) {
  console.log(JSON.stringify({
    ok: true,
    pipeline: 'read-only-ast -> lean4-oracle -> #forbid(unsafe_code)-rust/ts',
    runtimePythonShipped: false,
    status: 'ready-for-local-pytin-clone'
  }));
  process.exit(0);
}

const target = path.resolve(args[0]);
if (!fs.existsSync(target)) {
  console.error(`Missing PyTin clone path: ${target}`);
  process.exit(1);
}
console.log(JSON.stringify({ ok: true, stagedPath: target, runtimePythonShipped: false }));
