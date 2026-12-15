import test from 'node:test';
import assert from 'node:assert/strict';
import { parseRoomFragment, parseVanityPastaUri, resolvePortalMirror, encodeManualSdpToken } from './index.mjs';

test('Room fragment extraction, vanity .pasta parser & mirror URL resolution', () => {
  const parsed = parseRoomFragment('#7f9a4c12e08b31d6.9b4e2f7c10a8d5e3');
  assert.deepEqual(parsed, { meshId: '7f9a4c12e08b31d6', roomKeyHex: '9b4e2f7c10a8d5e3' });
  assert.deepEqual(parseVanityPastaUri('https://docs.9b4e2f7c10a8.pasta/'), {
    label: 'docs',
    fingerprint12: '9b4e2f7c10a8',
    vanityUri: 'docs.9b4e2f7c10a8.pasta'
  });
  assert.equal(parseVanityPastaUri('unverified.pasta'), null);
  assert.ok(resolvePortalMirror('ipfs', 'a.b').startsWith('ipfs://bafybei'));
  assert.equal(encodeManualSdpToken('mesh1'), 'v=pn1;suite=0x01;mesh=mesh1;relays=0');
});
