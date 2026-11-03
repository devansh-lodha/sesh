// Sesh service worker: instant repeat loads of the versioned assets, and an offline page.
// The asset version below changes with every deploy, so each deploy installs a fresh
// worker and drops the old cache.
var VERSION = "__VERSION__";
var CACHE = "sesh-" + VERSION;
var OFFLINE_URL = "/offline";
var ASSETS = [
  "/assets/app.css?v=" + VERSION,
  "/assets/app.js?v=" + VERSION,
  "/assets/icons.svg?v=" + VERSION,
  "/assets/icon.svg?v=" + VERSION
];

self.addEventListener("install", function (event) {
  event.waitUntil(
    caches.open(CACHE)
      .then(function (cache) {
        return cache.addAll([new Request(OFFLINE_URL, { cache: "reload" })].concat(ASSETS));
      })
      .then(function () { return self.skipWaiting(); })
  );
});

self.addEventListener("activate", function (event) {
  // Navigation preload starts the page request while the worker boots, so having a
  // worker never slows a page down.
  var preload = self.registration.navigationPreload
    ? self.registration.navigationPreload.enable()
    : Promise.resolve();
  var cleanup = caches.keys().then(function (keys) {
    return Promise.all(keys.filter(function (key) { return key !== CACHE; }).map(function (key) {
      return caches.delete(key);
    }));
  });
  event.waitUntil(Promise.all([preload, cleanup]).then(function () { return self.clients.claim(); }));
});

self.addEventListener("fetch", function (event) {
  var request = event.request;
  if (request.method !== "GET" && request.mode !== "navigate") return;
  var url = new URL(request.url);

  // This deploy's assets never change, so the cache answers without the network.
  if (url.origin === self.location.origin && url.pathname.indexOf("/assets/") === 0 && url.search === "?v=" + VERSION) {
    event.respondWith(
      caches.open(CACHE).then(function (cache) {
        return cache.match(request).then(function (hit) {
          return hit || fetch(request).then(function (response) {
            if (response.ok) cache.put(request, response.clone());
            return response;
          });
        });
      })
    );
    return;
  }

  // Pages always come from the network; the offline page covers a lost connection.
  if (request.mode !== "navigate") return;
  event.respondWith(
    Promise.resolve(event.preloadResponse)
      .then(function (preloaded) { return preloaded || fetch(request); })
      .catch(function () { return caches.match(OFFLINE_URL); })
  );
});
