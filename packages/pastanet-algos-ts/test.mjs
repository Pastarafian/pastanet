import test from 'node:test';
import assert from 'node:assert/strict';
import {
  shamirSplit,
  shamirReconstruct,
  buildShardParity,
  repairMissingShard,
  fanoBurstiness,
  recommendPowBits,
  ransCompress,
  ransDecompress,
  vebBuild,
  vebSearch,
  keyedFastCdc
} from './index.mjs';

test('Shamir 3-of-5 + Reed-Solomon parity recovery parity', () => {
  const secret = new TextEncoder().encode('suite01-magnet-cas-master-key-32');
  const entropy = new Uint8Array(secret.length * 2).fill(0xa7);
  const shares = shamirSplit(secret, 3, 5, entropy);
  const rec = shamirReconstruct([shares[0], shares[2], shares[4]]);
  assert.deepEqual(rec, secret);

  const s0 = new Uint8Array(32).fill(0x11);
  const s1 = new Uint8Array(32).fill(0x22);
  const p = buildShardParity([s0, s1]);
  assert.deepEqual(repairMissingShard([s0, null], p, 1), s1);
});

test('Fano burstiness, rANS codec, vEB search & Keyed FastCDC', async () => {
  assert.ok(fanoBurstiness([10, 11, 9, 10, 12]) < 1.5);
  assert.equal(recommendPowBits([10, 11, 9, 10]), 8);
  assert.equal(recommendPowBits([10, 11, 180, 210, 195]), 20);

  const raw = new Uint8Array(512).fill(0x41);
  raw[12] = 0x42;
  raw[250] = 0x43;
  const comp = ransCompress(raw);
  assert.ok(comp.length < raw.length);
  assert.deepEqual(ransDecompress(comp), raw);
  const bad = Uint8Array.from(comp);
  bad[7] ^= 0x05;
  assert.throws(() => ransDecompress(bad));

  const tree = vebBuild([['alpha', 1], ['beta', 2], ['gamma', 3], ['beta', 99]]);
  assert.equal(vebSearch(tree, 'beta'), 99);
  assert.equal(vebSearch(tree, 'omega'), null);

  const chunksA = await keyedFastCdc(raw, new Uint8Array(32).fill(7));
  const chunksB = await keyedFastCdc(raw, new Uint8Array(32).fill(8));
  assert.ok(chunksA.length >= 1);
  assert.equal(chunksA[0].keyedIdHex.length, 64);
  assert.notEqual(chunksA[0].keyedIdHex, chunksB[0].keyedIdHex);
});
