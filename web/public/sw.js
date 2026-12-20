// Service worker : affiche les alertes push et ouvre l'app au clic.
self.addEventListener('push', (e) => {
  const d = e.data ? e.data.json() : {};
  e.waitUntil(self.registration.showNotification(d.title || 'MPG coach', { body: d.body, icon: '/icon-192.png', badge: '/favicon.png' }));
});
self.addEventListener('notificationclick', (e) => {
  e.notification.close();
  e.waitUntil(clients.openWindow('/'));
});
