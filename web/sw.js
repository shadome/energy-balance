// Energy Balance service worker: keeps the app on the phone so it opens offline.
// Calls to the Google Sheet and to Open Food Facts are never cached.
const CACHE = 'energy-balance-__VERSION__';
const ASSETS = __ASSETS__;
// The Ciqual food table: its own cache, named after its content, kept across app updates while it is unchanged.
const DATA_CACHE = 'energy-balance-data-__DATA_VERSION__';
const DATA = __DATA__;

async function cacheData() {
  const c = await caches.open(DATA_CACHE);
  for (const d of DATA) if (!(await c.match(d))) await c.add(new Request(d, { cache: 'reload' }));
}

self.addEventListener('install', (e) => {
  e.waitUntil(Promise.all([
    caches.open(CACHE).then((c) => c.addAll(ASSETS.map((a) => new Request(a, { cache: 'reload' })))),
    cacheData(),
  ]).then(() => self.skipWaiting()));
});

self.addEventListener('activate', (e) => {
  e.waitUntil(caches.keys()
    .then((keys) => Promise.all(keys.filter((k) => k.startsWith('energy-balance-') && k !== CACHE && k !== DATA_CACHE).map((k) => caches.delete(k))))
    .then(() => self.clients.claim()));
});

// Same version of every file, from the cache; the network only for what is not cached.
self.addEventListener('fetch', (e) => {
  const req = e.request;
  if (req.method !== 'GET' || new URL(req.url).origin !== self.location.origin) return;
  e.respondWith(caches.open(CACHE).then(async (cache) => {
    const hit = await cache.match(req, { ignoreSearch: true }) || await (await caches.open(DATA_CACHE)).match(req, { ignoreSearch: true });
    if (hit) return hit;
    try {
      return await fetch(req);
    } catch (err) {
      if (req.mode === 'navigate') return cache.match('./index.html');
      throw err;
    }
  }));
});
