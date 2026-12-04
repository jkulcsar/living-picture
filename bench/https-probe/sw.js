// The smallest service worker: registering it is the test (it needs a secure context).
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', e => e.waitUntil(self.clients.claim()));
