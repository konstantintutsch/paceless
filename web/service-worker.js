// Keeps the files of the app so the installed app also opens offline. The data lives in IndexedDB
// anyway. Every request goes to the network first, so a new version shows as soon as it is
// online, and the cache answers only without a connection.
const CACHE = "paceless";

self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

self.addEventListener("fetch", (event) => {
  const url = new URL(event.request.url);
  // The sync server is on another origin and needs the network anyway
  if (event.request.method !== "GET" || url.origin !== self.location.origin) {
    return;
  }

  event.respondWith(
    (async () => {
      const cache = await caches.open(CACHE);
      try {
        const response = await fetch(event.request);
        if (response.ok) {
          // Trunk names the other files after their hash, so a fresh page drops those of older
          // versions, and the page fetches the current ones again, mostly from the browser's cache
          if (event.request.mode === "navigate") {
            for (const request of await cache.keys()) {
              await cache.delete(request);
            }
          }
          await cache.put(event.request, response.clone());
        }
        return response;
      } catch (error) {
        const cached = await cache.match(event.request, { ignoreSearch: true });
        if (cached) {
          return cached;
        }
        throw error;
      }
    })(),
  );
});
