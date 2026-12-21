const CACHE = 'narrator-rust-web-shell-v200';
// Voice downloads outlive shell updates. Keep their cache separate so an
// interface fix does not require fetching a model again while offline.
const VOICES = 'narrator-rust-web-voices-v1';
const SHELL_PREFIX = 'narrator-rust-web-shell-';
const isVoice = url => url.pathname.includes('/vendor/phonon-tts/') || url.pathname.includes('/vendor/leokani/') || url.pathname.includes('/vendor/sky/') || url.pathname.includes('/vendor/paradee-8m-v1.3/');
const FILES = ['./', './index.html', './reader.js', './chapter-window.js', './search-result.js', './timeline.js', './chapter-estimate.js', './storage.js', './speech.js', './generation-speed.js', './sentence-audio-cache.js', './sentence-preloader.js', './prepared-model.js', './speech-segments.js', './sleep.js', './reader.worker.js',
  './audio-clock.js', './rate-retiming.js', './tempo.js', './format-runs.js', './chapter-gate.js', './aligned-playback.js', './word-highlight.js', './alignment-service.js', './alignment-service.worker.js', './word-aligner.js', './ctc-inference.js', './ctc-inference.worker.js', './leokani-client.js', './leokani.worker.js', './leokani-decoder.js', './leokani-timing.js', './leokani-chunks.js', './sky-client.js', './sky.worker.js', './sky-frontend.js', './sky-inference.js',
  './paradee.worker.js', './manifest.webmanifest', './pkg/reader_web.js', './pkg/reader_web_bg.wasm',
  './assets/fonts/crimson-pro-latin.woff2', './assets/fonts/crimson-pro-latin-ext.woff2', './assets/fonts/crimson-pro-vietnamese.woff2'];

self.addEventListener('install', event => {
  event.waitUntil(caches.open(CACHE).then(cache => cache.addAll(FILES)).then(() => self.skipWaiting()));
});
self.addEventListener('activate', event => {
  event.waitUntil((async () => {
    const voices = await caches.open(VOICES);
    for (const key of (await caches.keys()).reverse()) {
      if (!key.startsWith(SHELL_PREFIX) || key === CACHE) continue;
      // Older shells stored voices alongside the interface. Delete a shell
      // only after its voice entries have been copied successfully. On quota
      // failure the old cache remains available for the fetch fallback.
      try {
        const old = await caches.open(key);
        for (const request of await old.keys()) {
          const url = new URL(request.url);
          if (url.origin !== self.location.origin || !url.pathname.startsWith(new URL(self.registration.scope).pathname) || !isVoice(url)) continue;
          if (!await voices.match(request)) {
            const response = await old.match(request);
            if (!response) throw new Error('Cached voice disappeared during migration');
            await voices.put(request, response);
          }
        }
        await caches.delete(key);
      } catch { /* Keep the old cache and use it as a fallback. */ }
    }
    await self.clients.claim();
  })());
});
self.addEventListener('fetch', event => {
  if (event.request.method !== 'GET') return;
  const url = new URL(event.request.url);
  if (url.origin !== self.location.origin || !url.pathname.startsWith(new URL(self.registration.scope).pathname)) return;
  event.respondWith(caches.open(CACHE).then(async cache => {
    const cached = await cache.match(event.request);
    if (cached) return cached;
    const voice = isVoice(url);
    if (voice) {
      const voices = await caches.open(VOICES);
      const stored = await voices.match(event.request);
      if (stored) return stored;
      // A failed migration must not strand the already-downloaded model.
      for (const key of (await caches.keys()).reverse()) {
        if (!key.startsWith(SHELL_PREFIX) || key === CACHE) continue;
        const old = await caches.open(key);
        const fallback = await old.match(event.request);
        if (fallback) return fallback;
      }
    }
    const response = await fetch(event.request);
    // Optional speech assets are cached only after a reader selects a voice.
    if (response.ok && voice) {
      try { await (await caches.open(VOICES)).put(event.request, response.clone()); } catch { /* playback can continue without offline caching */ }
    }
    return response;
  }));
});
