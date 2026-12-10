// Service worker : l'application s'ouvre et le contenu se consulte sans réseau.
// Stratégie « réseau d'abord » : une correction du contenu arrive dès qu'on est
// en ligne ; la copie locale ne sert qu'en cas de coupure. L'API n'est jamais mise en cache.
const CACHE = 'grammaire-v1';
const BASE = ['/', '/index.html', '/style.css', '/commun.js', '/eleve.js', '/manifest.webmanifest', '/icone.svg', '/contenu/catalogue.json'];

self.addEventListener('install', (e) => {
  e.waitUntil(caches.open(CACHE).then((c) => c.addAll(BASE)).then(() => self.skipWaiting()));
});
self.addEventListener('activate', (e) => {
  e.waitUntil(caches.keys().then((cles) => Promise.all(cles.filter((k) => k !== CACHE).map((k) => caches.delete(k)))).then(() => self.clients.claim()));
});
self.addEventListener('fetch', (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== 'GET' || url.origin !== location.origin || url.pathname.startsWith('/api/') || url.pathname.startsWith('/prof')) return;
  e.respondWith(
    fetch(e.request)
      .then((r) => {
        if (r.ok) {
          const copie = r.clone();
          caches.open(CACHE).then((c) => c.put(e.request, copie));
        }
        return r;
      })
      .catch(() => caches.match(e.request).then((r) => r || caches.match('/index.html'))),
  );
});
