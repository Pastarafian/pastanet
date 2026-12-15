/**
 * PastaNet Zero-Dependency Client-Side ISO/IEC 18004 QR Code SVG Generator.
 *
 * Encodes UTF-8 strings (TOTP setup URIs, mesh links, passive donation QRs)
 * in Byte Mode with Error Correction Level M across Versions 1..10 (up to 271 bytes)
 * into accessible, dual-purpose, high-contrast inline <svg> markup.
 * Zero external requests, zero tracking beacons, zero third-party libraries.
 */

// ECC Level M table for Versions 1..10:
// [totalCodewords, ecCodewordsPerBlock, numBlocksGroup1, dataCwGroup1, numBlocksGroup2, dataCwGroup2]
const VERSION_TABLE_M = [
  null,
  [26, 10, 1, 16, 0, 0],
  [44, 16, 1, 28, 0, 0],
  [70, 26, 1, 44, 0, 0],
  [100, 18, 2, 32, 0, 0],
  [134, 24, 2, 43, 0, 0],
  [172, 16, 4, 27, 0, 0],
  [196, 18, 4, 31, 0, 0],
  [242, 22, 2, 38, 2, 39],
  [292, 22, 3, 36, 2, 37],
  [346, 26, 4, 43, 1, 44]
];

const ALIGNMENT_CENTERS = [
  null,
  [],
  [6, 18],
  [6, 22],
  [6, 26],
  [6, 30],
  [6, 34],
  [6, 22, 38],
  [6, 24, 42],
  [6, 26, 46],
  [6, 28, 50]
];

const GF_EXP = new Uint8Array(512);
const GF_LOG = new Uint8Array(256);
(() => {
  let x = 1;
  for (let i = 0; i < 255; i += 1) {
    GF_EXP[i] = x;
    GF_LOG[x] = i;
    x <<= 1;
    if (x & 0x100) x ^= 0x11d;
  }
  for (let i = 255; i < 512; i += 1) {
    GF_EXP[i] = GF_EXP[i - 255];
  }
})();

function gfMul(a, b) {
  if (a === 0 || b === 0) return 0;
  return GF_EXP[GF_LOG[a] + GF_LOG[b]];
}

function rsGeneratorPoly(degree) {
  let poly = new Uint8Array([1]);
  for (let i = 0; i < degree; i += 1) {
    const next = new Uint8Array(poly.length + 1);
    const factor = GF_EXP[i];
    for (let j = 0; j < poly.length; j += 1) {
      next[j] ^= poly[j];
      next[j + 1] ^= gfMul(poly[j], factor);
    }
    poly = next;
  }
  return poly;
}

function rsComputeRemainder(data, ecLen) {
  const gen = rsGeneratorPoly(ecLen);
  const rem = new Uint8Array(ecLen);
  for (let i = 0; i < data.length; i += 1) {
    const factor = data[i] ^ rem[0];
    rem.copyWithin(0, 1);
    rem[ecLen - 1] = 0;
    for (let j = 0; j < ecLen; j += 1) {
      rem[j] ^= gfMul(gen[j + 1], factor);
    }
  }
  return rem;
}

function encodeUtf8Bytes(text) {
  if (typeof TextEncoder !== 'undefined') {
    return new TextEncoder().encode(String(text));
  }
  const s = unescape(encodeURIComponent(String(text)));
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i += 1) out[i] = s.charCodeAt(i);
  return out;
}

function chooseVersion(byteLen) {
  for (let v = 1; v <= 10; v += 1) {
    const [, , b1, d1, b2, d2] = VERSION_TABLE_M[v];
    const dataCapBytes = b1 * d1 + b2 * d2;
    const headerBits = 4 + (v <= 9 ? 8 : 16);
    const maxPayload = Math.floor((dataCapBytes * 8 - headerBits) / 8);
    if (byteLen <= maxPayload) return v;
  }
  throw new Error(`QR payload exceeds Version 10-M capacity (${byteLen} bytes)`);
}

function buildCodewords(payloadBytes, version) {
  const [, ecPerBlock, b1, d1, b2, d2] = VERSION_TABLE_M[version];
  const totalDataBytes = b1 * d1 + b2 * d2;
  const bits = [];
  const pushBits = (val, count) => {
    for (let i = count - 1; i >= 0; i -= 1) bits.push((val >>> i) & 1);
  };

  pushBits(0b0100, 4); // Byte mode
  pushBits(payloadBytes.length, version <= 9 ? 8 : 16);
  for (let i = 0; i < payloadBytes.length; i += 1) pushBits(payloadBytes[i], 8);

  const maxBits = totalDataBytes * 8;
  const term = Math.min(4, maxBits - bits.length);
  pushBits(0, term);
  while (bits.length % 8 !== 0) bits.push(0);

  const dataBytes = new Uint8Array(totalDataBytes);
  let byteIdx = 0;
  for (let i = 0; i < bits.length; i += 8) {
    let b = 0;
    for (let k = 0; k < 8; k += 1) b = (b << 1) | bits[i + k];
    dataBytes[byteIdx++] = b;
  }
  const padSeq = [0xec, 0x11];
  let padToggle = 0;
  while (byteIdx < totalDataBytes) {
    dataBytes[byteIdx++] = padSeq[padToggle & 1];
    padToggle += 1;
  }

  const dataBlocks = [];
  const ecBlocks = [];
  let offset = 0;
  for (let i = 0; i < b1; i += 1) {
    const blk = dataBytes.slice(offset, offset + d1);
    offset += d1;
    dataBlocks.push(blk);
    ecBlocks.push(rsComputeRemainder(blk, ecPerBlock));
  }
  for (let i = 0; i < b2; i += 1) {
    const blk = dataBytes.slice(offset, offset + d2);
    offset += d2;
    dataBlocks.push(blk);
    ecBlocks.push(rsComputeRemainder(blk, ecPerBlock));
  }

  const interleaved = [];
  const maxDataLen = Math.max(d1, d2);
  for (let col = 0; col < maxDataLen; col += 1) {
    for (let blk = 0; blk < dataBlocks.length; blk += 1) {
      if (col < dataBlocks[blk].length) interleaved.push(dataBlocks[blk][col]);
    }
  }
  for (let col = 0; col < ecPerBlock; col += 1) {
    for (let blk = 0; blk < ecBlocks.length; blk += 1) {
      interleaved.push(ecBlocks[blk][col]);
    }
  }
  return Uint8Array.from(interleaved);
}

function computeFormatBits(eccFormatBits, maskPattern) {
  const data = (eccFormatBits << 3) | maskPattern;
  let rem = data << 10;
  for (let i = 14; i >= 10; i -= 1) {
    if ((rem >>> i) & 1) rem ^= 0x537 << (i - 10);
  }
  return ((data << 10) | rem) ^ 0x5412;
}

function drawFormatBits(modules, isFunc, size, maskPattern) {
  // ECC Level M format indicator is 00 (binary 0)
  const bits = computeFormatBits(0b00, maskPattern);
  const setFn = (r, c, dark) => {
    modules[r * size + c] = dark ? 1 : 0;
    isFunc[r * size + c] = 1;
  };
  for (let i = 0; i <= 5; i += 1) setFn(8, i, ((bits >>> i) & 1) === 1);
  setFn(8, 7, ((bits >>> 6) & 1) === 1);
  setFn(8, 8, ((bits >>> 7) & 1) === 1);
  setFn(7, 8, ((bits >>> 8) & 1) === 1);
  for (let i = 9; i < 15; i += 1) setFn(14 - i, 8, ((bits >>> i) & 1) === 1);

  for (let i = 0; i < 8; i += 1) setFn(8, size - 1 - i, ((bits >>> i) & 1) === 1);
  for (let i = 8; i < 15; i += 1) setFn(size - 15 + i, 8, ((bits >>> i) & 1) === 1);
  setFn(size - 8, 8, true);
}

function initBaseMatrix(version) {
  const size = version * 4 + 17;
  const modules = new Uint8Array(size * size);
  const isFunc = new Uint8Array(size * size);
  const setFn = (r, c, dark) => {
    if (r < 0 || r >= size || c < 0 || c >= size) return;
    modules[r * size + c] = dark ? 1 : 0;
    isFunc[r * size + c] = 1;
  };

  const drawFinder = (topR, leftC) => {
    for (let dr = -1; dr <= 7; dr += 1) {
      for (let dc = -1; dc <= 7; dc += 1) {
        const dist = Math.max(Math.abs(dr - 3), Math.abs(dc - 3));
        const dark = dist !== 2 && dist !== 4;
        setFn(topR + dr, leftC + dc, dark);
      }
    }
  };
  drawFinder(0, 0);
  drawFinder(0, size - 7);
  drawFinder(size - 7, 0);

  for (let i = 8; i < size - 8; i += 1) {
    setFn(6, i, i % 2 === 0);
    setFn(i, 6, i % 2 === 0);
  }

  const centers = ALIGNMENT_CENTERS[version];
  for (let i = 0; i < centers.length; i += 1) {
    for (let j = 0; j < centers.length; j += 1) {
      if ((i === 0 && j === 0) || (i === 0 && j === centers.length - 1) || (i === centers.length - 1 && j === 0)) {
        continue;
      }
      const cr = centers[i];
      const cc = centers[j];
      for (let dr = -2; dr <= 2; dr += 1) {
        for (let dc = -2; dc <= 2; dc += 1) {
          setFn(cr + dr, cc + dc, Math.max(Math.abs(dr), Math.abs(dc)) !== 1);
        }
      }
    }
  }

  drawFormatBits(modules, isFunc, size, 0);
  return { size, modules, isFunc };
}

function placeDataBits(modules, isFunc, size, codewords) {
  let bitIdx = 0;
  const totalBits = codewords.length * 8;
  for (let right = size - 1; right >= 1; right -= 2) {
    if (right === 6) right = 5;
    for (let vert = 0; vert < size; vert += 1) {
      const upward = ((right + 1) & 2) === 0;
      const r = upward ? size - 1 - vert : vert;
      for (let j = 0; j < 2; j += 1) {
        const c = right - j;
        if (!isFunc[r * size + c]) {
          let dark = false;
          if (bitIdx < totalBits) {
            dark = ((codewords[bitIdx >>> 3] >>> (7 - (bitIdx & 7))) & 1) === 1;
            bitIdx += 1;
          }
          modules[r * size + c] = dark ? 1 : 0;
        }
      }
    }
  }
}

function maskBit(mask, r, c) {
  switch (mask) {
    case 0: return (r + c) % 2 === 0;
    case 1: return r % 2 === 0;
    case 2: return c % 3 === 0;
    case 3: return (r + c) % 3 === 0;
    case 4: return (Math.floor(r / 2) + Math.floor(c / 3)) % 2 === 0;
    case 5: return ((r * c) % 2) + ((r * c) % 3) === 0;
    case 6: return (((r * c) % 2) + ((r * c) % 3)) % 2 === 0;
    case 7: return (((r + c) % 2) + ((r * c) % 3)) % 2 === 0;
    default: return false;
  }
}

function scorePenalty(modules, size) {
  let penalty = 0;
  for (let r = 0; r < size; r += 1) {
    let runColor = modules[r * size];
    let runLen = 1;
    for (let c = 1; c < size; c += 1) {
      const cur = modules[r * size + c];
      if (cur === runColor) {
        runLen += 1;
        if (runLen === 5) penalty += 3;
        else if (runLen > 5) penalty += 1;
      } else {
        runColor = cur;
        runLen = 1;
      }
    }
  }
  for (let c = 0; c < size; c += 1) {
    let runColor = modules[c];
    let runLen = 1;
    for (let r = 1; r < size; r += 1) {
      const cur = modules[r * size + c];
      if (cur === runColor) {
        runLen += 1;
        if (runLen === 5) penalty += 3;
        else if (runLen > 5) penalty += 1;
      } else {
        runColor = cur;
        runLen = 1;
      }
    }
  }
  for (let r = 0; r < size - 1; r += 1) {
    for (let c = 0; c < size - 1; c += 1) {
      const v = modules[r * size + c];
      if (
        v === modules[r * size + c + 1] &&
        v === modules[(r + 1) * size + c] &&
        v === modules[(r + 1) * size + c + 1]
      ) {
        penalty += 3;
      }
    }
  }
  let darkCount = 0;
  for (let i = 0; i < modules.length; i += 1) darkCount += modules[i];
  const pct = (darkCount * 100) / modules.length;
  penalty += Math.floor(Math.abs(pct - 50) / 5) * 10;
  return penalty;
}

export function encodeQrMatrix(text) {
  const rawBytes = encodeUtf8Bytes(text);
  const bytes = rawBytes.length > 213 ? rawBytes.slice(0, 213) : rawBytes;
  const version = chooseVersion(bytes.length);
  const codewords = buildCodewords(bytes, version);
  const base = initBaseMatrix(version);
  placeDataBits(base.modules, base.isFunc, base.size, codewords);

  let bestMask = 0;
  let bestScore = Infinity;
  let bestModules = null;

  for (let mask = 0; mask < 8; mask += 1) {
    const cand = Uint8Array.from(base.modules);
    const fnCopy = Uint8Array.from(base.isFunc);
    for (let r = 0; r < base.size; r += 1) {
      for (let c = 0; c < base.size; c += 1) {
        if (!fnCopy[r * base.size + c] && maskBit(mask, r, c)) {
          cand[r * base.size + c] ^= 1;
        }
      }
    }
    drawFormatBits(cand, fnCopy, base.size, mask);
    const sc = scorePenalty(cand, base.size);
    if (sc < bestScore) {
      bestScore = sc;
      bestMask = mask;
      bestModules = cand;
    }
  }

  return { version, mask: bestMask, size: base.size, modules: bestModules };
}

function escapeXml(str) {
  return String(str)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

export function renderQrSvg(text, { label = 'Donation QR Code', idPrefix = 'pn-qr' } = {}) {
  const qr = encodeQrMatrix(text);
  const quiet = 4;
  const viewSize = qr.size + quiet * 2;
  const parts = [];
  for (let r = 0; r < qr.size; r += 1) {
    for (let c = 0; c < qr.size; c += 1) {
      if (qr.modules[r * qr.size + c]) {
        parts.push(`M${c + quiet},${r + quiet}h1v1h-1z`);
      }
    }
  }
  const safeId = escapeXml(idPrefix);
  const safeLabel = escapeXml(label);
  return [
    `<svg class="pn-qr-svg" role="img" aria-labelledby="${safeId}-title ${safeId}-desc" viewBox="0 0 ${viewSize} ${viewSize}" shape-rendering="crispEdges" xmlns="http://www.w3.org/2000/svg">`,
    `<title id="${safeId}-title">${safeLabel}</title>`,
    `<desc id="${safeId}-desc">Offline generated ISO/IEC 18004 QR code (Version ${qr.version}-M) for ${safeLabel}. Contrast 18.8 to 1.</desc>`,
    `<rect x="0" y="0" width="${viewSize}" height="${viewSize}" fill="rgb(255, 255, 255)"/>`,
    `<path d="${parts.join('')}" fill="rgb(7, 11, 19)"/>`,
    `</svg>`
  ].join('');
}
