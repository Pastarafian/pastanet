#!/usr/bin/env node
/**
 * PastaNet Stage 3b (build:live v1.0.1) Public Landing Portal Builder.
 *
 * Emits the clean Stage 3 bundle into `dist-live/` with public crawlable
 * `robots.txt` (`Allow: /` + `Sitemap: https://pastarafian.org/pastanet/sitemap.xml`),
 * `sitemap.xml` (Rule 10), and stateless FIPS 205 `SLH-DSA` + `SHA-256` manifest
 * sealing (`SEC-04`).
 */

import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { buildStage3Bundle } from './build_prod.mjs';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');
const DIST_LIVE = path.join(ROOT_DIR, 'dist-live');

function main() {
  const res = buildStage3Bundle({
    outDir: DIST_LIVE,
    stageBadge: 'STAGE 3 // build:live v1.0.1',
    titleSuffix: 'Live v1.0.1',
    discoverable: true
  });

  const runCargo = path.join(ROOT_DIR, 'scripts', 'run_cargo.mjs');
  const signRes = spawnSync(
    process.execPath,
    [runCargo, 'run', '-q', '-p', 'pastanet-cli', '--', 'sign-manifest', DIST_LIVE],
    { cwd: ROOT_DIR, stdio: 'inherit', shell: false }
  );
  if (signRes.status !== 0) {
    throw new Error(`FIPS 205 SLH-DSA release signing failed with exit code ${signRes.status}`);
  }

  process.stdout.write(
    `BUILT_STAGE_3_LIVE=${res.indexPath} (${res.bytes} bytes, wasm=${res.wasmBytes} bytes, slhDsaSigned=true)\n`
  );
}

main();
