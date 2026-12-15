#!/usr/bin/env node
/**
 * Stage 2 Local Airgapped Testnet Runner (pure P2P mesh lab + 8-ASN Sybil/MeshQuorum/Ratchet/Backup gates; zero cryptocurrency daemons).
 */
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');

const composePath = path.join(ROOT_DIR, 'docker', 'compose.airgap-testnet.yml');
const composeTxt = fs.readFileSync(composePath, 'utf8');
if (!composeTxt.includes('internal: true')) {
  console.error('Airgap testnet compose must declare internal: true network');
  process.exit(1);
}

const runCargo = path.join(ROOT_DIR, 'scripts', 'run_cargo.mjs');
const res = spawnSync(process.execPath, [runCargo, 'run', '-q', '-p', 'pastanet-cli', '--', '--testnet-sim'], {
  cwd: ROOT_DIR,
  stdio: 'inherit',
  shell: false
});
process.exit(res.status ?? 1);
