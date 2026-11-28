import type { MetadataRoute } from 'next';

export default function manifest(): MetadataRoute.Manifest {
  return {
    id: '/',
    name: 'ytm-rs Music',
    short_name: 'ytm-rs',
    description:
      'Lightweight YouTube Music client for Android and desktop with synced karaoke lyrics, 30 themes, 10-band equalizer, multi-account support, and Listen Together jams.',
    start_url: '/',
    scope: '/',
    display: 'standalone',
    orientation: 'portrait-primary',
    background_color: '#0c0a0e',
    theme_color: '#0c0a0e',
    categories: ['music', 'entertainment'],
    icons: [
      {
        src: '/pwa-192x192.png',
        sizes: '192x192',
        type: 'image/png',
        purpose: 'any',
      },
      {
        src: '/pwa-512x512.png',
        sizes: '512x512',
        type: 'image/png',
        purpose: 'any',
      },
      {
        src: '/pwa-maskable-512x512.png',
        sizes: '512x512',
        type: 'image/png',
        purpose: 'maskable',
      },
    ],
  };
}
