/* Keeps the sanctuary working without internet. Pages, scripts and styles come from the network first (so an update is
   never half old, half new) and from the last good copy when there is none; fonts and pictures come from the copy. */
const C = 'zenko-1';
const CORE = ['./', 'css/zenko.css', 'js/core.js', 'js/audio.js', 'js/world.js', 'js/halls.js', 'js/sync.js', 'js/relay.js', 'js/phone.js', 'js/app.js', 'favicon.svg', 'manifest.webmanifest', 'icons/icon-192.png',
  'fonts/zenko-display.woff2', 'fonts/zenko-display-italic.woff2', 'fonts/zenko-display-text.woff2', 'fonts/zenko-sans-300.woff2', 'fonts/zenko-sans-400.woff2', 'fonts/zenko-sans-500.woff2', 'fonts/zenko-kanji.woff2'];
addEventListener('install', (e) => e.waitUntil(caches.open(C).then((c) => c.addAll(CORE)).then(() => skipWaiting())));
addEventListener('activate', (e) => e.waitUntil(caches.keys().then((k) => Promise.all(k.filter((x) => x !== C).map((x) => caches.delete(x)))).then(() => clients.claim())));
addEventListener('fetch', (e) => {
  const u = new URL(e.request.url);
  if (e.request.method !== 'GET' || u.origin !== location.origin || /\/(app|audio)\//.test(u.pathname)) return;
  const put = (r) => { if (r.ok && r.status === 200) { const k = r.clone(); caches.open(C).then((c) => c.put(e.request, k)); } return r; };
  const kept = () => caches.match(e.request, { ignoreSearch: true }).then((r) => r || (e.request.mode === 'navigate' ? caches.match('./') : undefined));
  if (/\/(fonts|img|icons)\//.test(u.pathname)) { e.respondWith(kept().then((r) => r || fetch(e.request).then(put))); return; }
  e.respondWith((async () => {
    const net = fetch(e.request).then(put); net.catch(() => {});
    const slow = new Promise((r) => setTimeout(r, 4000)).then(kept);
    try { return (await Promise.race([net, slow])) || (await net); } catch (x) { return (await kept()) || Response.error(); }
  })());
});
addEventListener('notificationclick', (e) => { e.notification.close(); e.waitUntil(clients.matchAll({ type: 'window' }).then((l) => (l[0] ? l[0].focus() : clients.openWindow('./#/sanctuary')))); });
