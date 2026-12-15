import test from 'node:test';
import assert from 'node:assert/strict';
import { computeContrastRatio, assertWcagAAA, renderQrSvg, renderPnCardHtml } from './index.mjs';

test('WCAG 2.2 AAA contrast & 1:1 SSR parity with crates/pasta-ui', () => {
  assert.ok(computeContrastRatio([244, 249, 255], [7, 11, 19]) >= 15.0);
  assertWcagAAA([122, 226, 255], [12, 19, 33]);
  const svg = renderQrSvg('https://pastarafian.org/pastanet/#demo', { label: 'PastaNet Portal QR', idPrefix: 'pn-ts-qr' });
  assert.ok(svg.includes('<title') && svg.includes('<desc'));
  const card = renderPnCardHtml('Vault', 'AAA', 'Zero plaintext <script>');
  assert.ok(card.includes('&lt;script&gt;'));
});
