export function parseRoomFragment(hashStr) {
  const raw = String(hashStr || '').replace(/^#/, '').trim();
  if (!raw || !raw.includes('.')) return null;
  const [meshId, roomKeyHex] = raw.split('.', 2);
  if (!meshId || !roomKeyHex) return null;
  return { meshId, roomKeyHex };
}

export function parseVanityPastaUri(uri) {
  const clean = String(uri || '').trim().toLowerCase().replace(/^https?:\/\//, '').split('/')[0];
  const parts = clean.split('.');
  if (parts.length !== 3 || parts[2] !== 'pasta') return null;
  if (!/^[a-z0-9](?:[a-z0-9-]{0,30}[a-z0-9])?$/.test(parts[0])) return null;
  if (!/^[0-9a-f]{12}$/.test(parts[1])) return null;
  return { label: parts[0], fingerprint12: parts[1], vanityUri: clean };
}

export function encodeManualSdpToken(meshId, suiteCode = '0x01') {
  return `v=pn1;suite=${suiteCode};mesh=${meshId};relays=0`;
}

export function resolvePortalMirror(mode, fragment) {
  const frag = String(fragment || '').replace(/^#/, '');
  if (mode === 'ipfs') {
    return `ipfs://bafybeigdyrzt5sfp7udm7hu76uh7y26nf3efuylqabf3oclgtqy55fbzdi/#${frag}`;
  }
  if (mode === 'sdp') {
    const parsed = parseRoomFragment(frag);
    return encodeManualSdpToken(parsed ? parsed.meshId : 'demo');
  }
  return `https://pastarafian.org/pastanet/#${frag}`;
}
