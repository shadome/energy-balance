// Energy Balance service worker: keeps the app on the phone so it opens offline.
// Calls to the Google Sheet and to Open Food Facts are never cached.
const CACHE = 'energy-balance-1aa4454da8';
const ASSETS = ["./","./index.html","./manifest.webmanifest","./style.css","./fonts/barlow-semi-condensed-500.woff2","./fonts/barlow-semi-condensed-600.woff2","./fonts/barlow-semi-condensed-700.woff2","./fonts/big-shoulders-display.woff2","./icons/apple-touch-icon.png","./icons/favicon-32.png","./icons/icon-192.png","./icons/icon-512.png","./icons/icon-maskable-192.png","./icons/icon-maskable-512.png","./pkg/energy_balance.js","./pkg/energy_balance_bg.wasm"];

self.addEventListener('install', (e) => {
  e.waitUntil(caches.open(CACHE)
    .then((c) => c.addAll(ASSETS.map((a) => new Request(a, { cache: 'reload' }))))
    .then(() => self.skipWaiting()));
});

self.addEventListener('activate', (e) => {
  e.waitUntil(caches.keys()
    .then((keys) => Promise.all(keys.filter((k) => k.startsWith('energy-balance-') && k !== CACHE).map((k) => caches.delete(k))))
    .then(() => self.clients.claim()));
});

// Same version of every file, from the cache; the network only for what is not cached.
self.addEventListener('fetch', (e) => {
  const req = e.request;
  if (req.method !== 'GET' || new URL(req.url).origin !== self.location.origin) return;
  e.respondWith(caches.open(CACHE).then(async (cache) => {
    const hit = await cache.match(req, { ignoreSearch: true });
    if (hit) return hit;
    try {
      return await fetch(req);
    } catch (err) {
      if (req.mode === 'navigate') return cache.match('./index.html');
      throw err;
    }
  }));
});
