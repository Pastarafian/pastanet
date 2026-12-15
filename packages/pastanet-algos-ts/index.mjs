import crypto from 'node:crypto';

export function gfAdd(a, b) {
  return (a ^ b) & 0xff;
}

export function gfMul(a, b) {
  let x = a & 0xff;
  let y = b & 0xff;
  let p = 0;
  for (let i = 0; i < 8; i += 1) {
    const mask = -(y & 1) & 0xff;
    p ^= x & mask;
    const hi = -((x >> 7) & 1) & 0xff;
    x = ((x << 1) ^ (0x1b & hi)) & 0xff;
    y >>= 1;
  }
  return p & 0xff;
}

export function gfInv(a) {
  let res = 1;
  let base = a & 0xff;
  let exp = 254;
  for (let i = 0; i < 8; i += 1) {
    if ((exp & 1) !== 0) res = gfMul(res, base);
    base = gfMul(base, base);
    exp >>= 1;
  }
  return a === 0 ? 0 : res;
}

export function shamirSplit(secret, k, n, entropy) {
  if (k < 2 || k > n) throw new Error(`Invalid threshold (${k}, ${n})`);
  const coeffCount = k - 1;
  if (entropy.length < secret.length * coeffCount) {
    throw new Error('Insufficient entropy for Shamir split');
  }
  const shares = Array.from({ length: n }, (_, idx) => ({
    x: idx + 1,
    data: new Uint8Array(secret.length)
  }));
  for (let i = 0; i < secret.length; i += 1) {
    const poly = [secret[i]];
    const start = i * coeffCount;
    for (let j = 0; j < coeffCount; j += 1) poly.push(entropy[start + j]);
    for (const s of shares) {
      let acc = 0;
      for (let p = poly.length - 1; p >= 0; p -= 1) {
        acc = gfAdd(gfMul(acc, s.x), poly[p]);
      }
      s.data[i] = acc;
    }
  }
  return shares;
}

export function shamirReconstruct(shares) {
  if (shares.length < 2) throw new Error('At least 2 shares required');
  const len = shares[0].data.length;
  const out = new Uint8Array(len);
  for (let i = 0; i < shares.length; i += 1) {
    let li = 1;
    for (let j = 0; j < shares.length; j += 1) {
      if (i === j) continue;
      li = gfMul(li, gfMul(shares[j].x, gfInv(gfAdd(shares[i].x, shares[j].x))));
    }
    for (let b = 0; b < len; b += 1) {
      out[b] = gfAdd(out[b], gfMul(shares[i].data[b], li));
    }
  }
  return out;
}

export function buildShardParity(shards) {
  if (!shards.length) throw new Error('Empty shards');
  const len = shards[0].length;
  const parity = new Uint8Array(len);
  for (let idx = 0; idx < shards.length; idx += 1) {
    const w = (idx + 1) & 0xff;
    for (let i = 0; i < len; i += 1) {
      parity[i] = gfAdd(parity[i], gfMul(shards[idx][i], w));
    }
  }
  return parity;
}

export function repairMissingShard(shards, parity, missingIdx) {
  const acc = new Uint8Array(parity);
  for (let idx = 0; idx < shards.length; idx += 1) {
    if (idx === missingIdx) continue;
    const s = shards[idx];
    if (!s) throw new Error('Multiple missing shards');
    const w = (idx + 1) & 0xff;
    for (let i = 0; i < acc.length; i += 1) {
      acc[i] = gfAdd(acc[i], gfMul(s[i], w));
    }
  }
  const invW = gfInv((missingIdx + 1) & 0xff);
  for (let i = 0; i < acc.length; i += 1) acc[i] = gfMul(acc[i], invW);
  return acc;
}

export function fanoBurstiness(counts) {
  if (!counts.length) return 1.0;
  const mean = counts.reduce((a, b) => a + b, 0) / counts.length;
  if (mean <= 1e-12) return 0.0;
  const variance = counts.reduce((a, c) => a + (c - mean) ** 2, 0) / counts.length;
  return variance / mean;
}

export function recommendPowBits(counts) {
  const f = fanoBurstiness(counts);
  if (f <= 1.5) return 8;
  if (f <= 4.0) return 12;
  if (f <= 12.0) return 16;
  return 20;
}

const RANS_BYTE_L = 1 << 16;
const PROB_BITS = 12;
const PROB_SCALE = 1 << PROB_BITS; // 4096
const MAX_DECODED_BYTES = 16 * 1024 * 1024;

function buildNormalizedFreqs(input) {
  const raw = new Uint32Array(256);
  for (let i = 0; i < input.length; i += 1) raw[input[i]] += 1;
  const total = input.length;
  const freq = new Uint16Array(256);
  let sum = 0;
  let maxSym = 0;
  let maxCount = 0;

  for (let s = 0; s < 256; s += 1) {
    const cnt = raw[s];
    if (cnt === 0) continue;
    if (cnt > maxCount) {
      maxCount = cnt;
      maxSym = s;
    }
    const scaled = Math.max(1, Math.floor((cnt * PROB_SCALE) / total));
    freq[s] = scaled;
    sum += scaled;
  }

  if (sum < PROB_SCALE) {
    freq[maxSym] += PROB_SCALE - sum;
  } else if (sum > PROB_SCALE) {
    let excess = sum - PROB_SCALE;
    for (let s = 0; s < 256 && excess > 0; s += 1) {
      if (s !== maxSym && freq[s] > 1) {
        const drop = Math.min(freq[s] - 1, excess);
        freq[s] -= drop;
        excess -= drop;
      }
    }
    freq[maxSym] -= excess;
  }
  return freq;
}

export function ransCompress(input) {
  if (!input.length) return new Uint8Array(4);
  const freq = buildNormalizedFreqs(input);
  const cum = new Uint32Array(256);
  let running = 0;
  for (let s = 0; s < 256; s += 1) {
    cum[s] = running;
    running += freq[s];
  }

  const renorm = [];
  let state = RANS_BYTE_L;
  for (let i = input.length - 1; i >= 0; i -= 1) {
    const b = input[i];
    const f = freq[b];
    const c = cum[b];
    const maxState = ((RANS_BYTE_L >>> PROB_BITS) << 8) * f;
    while (state >= maxState) {
      renorm.push(state & 0xff);
      state >>>= 8;
    }
    state = (Math.floor(state / f) << PROB_BITS) + (state % f) + c;
  }

  const active = [];
  for (let s = 0; s < 256; s += 1) {
    if (freq[s] > 0) active.push([s, freq[s]]);
  }

  const out = new Uint8Array(10 + active.length * 3 + renorm.length);
  const dv = new DataView(out.buffer);
  dv.setUint32(0, input.length, true);
  dv.setUint16(4, active.length, true);
  let p = 6;
  for (const [s, f] of active) {
    out[p++] = s;
    dv.setUint16(p, f, true);
    p += 2;
  }
  dv.setUint32(p, state >>> 0, true);
  p += 4;
  for (let i = renorm.length - 1; i >= 0; i -= 1) {
    out[p++] = renorm[i];
  }
  return out;
}

export function ransDecompress(encoded) {
  if (encoded.length < 4) throw new Error('Truncated frame header');
  const dv = new DataView(encoded.buffer, encoded.byteOffset, encoded.byteLength);
  const expected = dv.getUint32(0, true);
  if (expected === 0) {
    if (encoded.length === 4) return new Uint8Array(0);
    throw new Error('Unexpected trailing bytes on zero-length frame');
  }
  if (expected > MAX_DECODED_BYTES) throw new Error('Frame length exceeds safe ceiling');
  if (encoded.length < 10) throw new Error('Truncated rANS header');

  const numSyms = dv.getUint16(4, true);
  const tableEnd = 6 + numSyms * 3;
  if (numSyms === 0 || numSyms > 256 || encoded.length < tableEnd + 4) {
    throw new Error('Invalid rANS frequency table');
  }

  const freq = new Uint16Array(256);
  let sumF = 0;
  for (let i = 0; i < numSyms; i += 1) {
    const base = 6 + i * 3;
    const sym = encoded[base];
    const f = dv.getUint16(base + 1, true);
    if (f === 0 || freq[sym] !== 0) throw new Error('Invalid or duplicate symbol frequency');
    freq[sym] = f;
    sumF += f;
  }
  if (sumF !== PROB_SCALE) throw new Error('rANS probability sum != 4096');

  const cumToSym = new Uint8Array(PROB_SCALE);
  const cum = new Uint32Array(256);
  let running = 0;
  for (let s = 0; s < 256; s += 1) {
    const f = freq[s];
    if (f > 0) {
      cum[s] = running;
      cumToSym.fill(s, running, running + f);
      running += f;
    }
  }

  let state = dv.getUint32(tableEnd, true);
  let cursor = tableEnd + 4;
  const mask = PROB_SCALE - 1;
  const out = new Uint8Array(expected);

  for (let i = 0; i < expected; i += 1) {
    const slot = state & mask;
    const sym = cumToSym[slot];
    const f = freq[sym];
    const c = cum[sym];
    out[i] = sym;
    state = f * (state >>> PROB_BITS) + (slot - c);
    while (state < RANS_BYTE_L) {
      if (cursor >= encoded.length) {
        if (i + 1 === expected) break;
        throw new Error('Unexpected EOF inside rANS bitstream');
      }
      state = ((state << 8) | encoded[cursor++]) >>> 0;
    }
  }

  if (state !== RANS_BYTE_L || cursor !== encoded.length) {
    throw new Error('Decoded rANS stream integrity check failed');
  }
  return out;
}

function cmpUtf8(a, b) {
  return Buffer.compare(Buffer.from(String(a), 'utf8'), Buffer.from(String(b), 'utf8'));
}

export function vebBuild(entries) {
  const sorted = [...entries].sort((a, b) => cmpUtf8(a[0], b[0]));
  const deduped = [];
  for (const [k, v] of sorted) {
    if (deduped.length && deduped[deduped.length - 1][0] === k) {
      deduped[deduped.length - 1][1] = v;
    } else {
      deduped.push([k, v]);
    }
  }
  const nodes = [];
  if (!deduped.length) return nodes;

  function emitTop(slice, depthLeft, bottomSlots) {
    if (!slice.length || depthLeft === 0) return null;
    const mid = slice.length >> 1;
    const myIdx = nodes.length;
    nodes.push({ key: slice[mid][0], val: slice[mid][1], left: null, right: null });
    if (depthLeft === 1) {
      if (mid > 0) bottomSlots.push([slice.slice(0, mid), myIdx, 'left']);
      if (mid + 1 < slice.length) bottomSlots.push([slice.slice(mid + 1), myIdx, 'right']);
    } else {
      nodes[myIdx].left = emitTop(slice.slice(0, mid), depthLeft - 1, bottomSlots);
      nodes[myIdx].right = emitTop(slice.slice(mid + 1), depthLeft - 1, bottomSlots);
    }
    return myIdx;
  }

  function buildSlice(slice, maxH) {
    if (!slice.length) return null;
    if (slice.length === 1 || maxH <= 1) {
      const mid = slice.length >> 1;
      const myIdx = nodes.length;
      nodes.push({ key: slice[mid][0], val: slice[mid][1], left: null, right: null });
      nodes[myIdx].left = buildSlice(slice.slice(0, mid), 1);
      nodes[myIdx].right = buildSlice(slice.slice(mid + 1), 1);
      return myIdx;
    }
    const bottomH = maxH >> 1;
    const topH = maxH - bottomH;
    const bottomSlots = [];
    const rootIdx = emitTop(slice, topH, bottomSlots);
    for (const [subSlice, parentIdx, side] of bottomSlots) {
      nodes[parentIdx][side] = buildSlice(subSlice, bottomH);
    }
    return rootIdx;
  }

  const height = Math.floor(Math.log2(deduped.length)) + 1;
  buildSlice(deduped, height);
  return nodes;
}

export function vebSearch(nodes, key) {
  let cur = nodes.length ? 0 : null;
  while (cur !== null) {
    const node = nodes[cur];
    const cmp = cmpUtf8(key, node.key);
    if (cmp === 0) return node.val;
    cur = cmp < 0 ? node.left : node.right;
  }
  return null;
}

export async function keyedFastCdc(data, swarmKey, minSize = 128, avgSize = 256, maxSize = 1024) {
  if (!data.length) return [];
  const minSz = Math.max(64, minSize);
  const avgSz = Math.max(minSz, avgSize);
  const maxSz = Math.max(avgSz, maxSize);
  const maskBits = Math.max(6, Math.min(20, Math.round(Math.log2(avgSz))));
  const mask = ((1 << maskBits) - 1) >>> 0;
  const seedTag = crypto.createHmac('sha384', swarmKey).update('pastanet-fastcdc-gear-seed-v1').digest();
  const gearSeed = seedTag.readUInt32LE(0);

  const chunks = [];
  let start = 0;
  while (start < data.length) {
    const limit = Math.min(data.length - start, maxSz);
    let end = start + limit;
    if (limit > minSz) {
      let h = gearSeed;
      for (let pos = start + minSz; pos < start + limit; pos += 1) {
        h = (Math.imul(h, 0x9e3779b1) + data[pos]) >>> 0;
        if ((h & mask) === 0) {
          end = pos + 1;
          break;
        }
      }
    }
    const slice = data.subarray(start, end);
    const lenBuf = Buffer.alloc(8);
    lenBuf.writeBigUInt64LE(BigInt(slice.length));
    const mac = crypto.createHmac('sha384', swarmKey).update(lenBuf).update(slice).digest();
    chunks.push({ offset: start, len: slice.length, keyedIdHex: mac.subarray(0, 32).toString('hex') });
    start = end;
  }
  return chunks;
}
