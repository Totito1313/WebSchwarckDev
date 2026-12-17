// Esta app web ya no se usa: el trabajo pasó a Schwarck Desktop y a la app
// Schwarck · Mi proyecto. Este service worker sustituye al de antes para que
// los teléfonos y ordenadores que la tenían instalada dejen de abrir la copia
// guardada: borra su caché, se da de baja y recarga las pestañas abiertas.
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (event) => {
  event.waitUntil((async () => {
    for (const key of await caches.keys()) await caches.delete(key);
    await self.registration.unregister();
    for (const client of await self.clients.matchAll({ type: 'window' })) client.navigate(client.url).catch(() => {});
  })());
});
