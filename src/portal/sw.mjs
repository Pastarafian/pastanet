/* PastaNet Stage 2 Service Worker (strictly /pastanet/ or ./ root scope, zero telemetry). */
const CACHE_NAME = 'pastanet-stage2-v0.1.0';
const CORE_ASSETS = ['./index.html', './pastanet.css', './pastanet_wasm.wasm', './favicon.svg'];
const VANITY_RE = /^([a-z0-9](?:[a-z0-9-]{0,30}[a-z0-9])?)\.([0-9a-f]{12})\.pasta$/;

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches.open(CACHE_NAME).then((cache) => cache.addAll(CORE_ASSETS)).catch(() => undefined)
  );
  self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((k) => k !== CACHE_NAME).map((k) => caches.delete(k)))
    )
  );
  self.clients.claim();
});

self.addEventListener('fetch', (event) => {
  const url = new URL(event.request.url);
  if (url.origin !== self.location.origin) return;

  if (url.pathname.startsWith('/.pasta/')) {
    const rawHost = url.pathname.slice('/.pasta/'.length).split('/')[0].trim().toLowerCase();
    const match = VANITY_RE.exec(rawHost);
    if (!match) {
      event.respondWith(
        new Response(JSON.stringify({ ok: false, error: 'Invalid self-certifying .pasta URI' }), {
          status: 400,
          headers: { 'content-type': 'application/json; charset=utf-8' }
        })
      );
      return;
    }
    event.respondWith(
      new Response(
        JSON.stringify({
          ok: true,
          resolvedBy: 'pastanet-sw',
          vanityUri: rawHost,
          label: match[1],
          fingerprint12: match[2]
        }),
        {
          status: 200,
          headers: {
            'content-type': 'application/json; charset=utf-8',
            'x-pasta-vanity-resolved': '1'
          }
        }
      )
    );
    return;
  }

  event.respondWith(
    caches.match(event.request).then((cached) => cached || fetch(event.request))
  );
});
