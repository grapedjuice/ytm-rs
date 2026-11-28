import type { Metadata, Viewport } from 'next';
import { Plus_Jakarta_Sans, DM_Sans, JetBrains_Mono } from 'next/font/google';
import './globals.css';

const jakarta = Plus_Jakarta_Sans({
  subsets: ['latin'],
  weight: ['500', '600', '700'],
  variable: '--font-jakarta',
  display: 'swap',
});

const dmSans = DM_Sans({
  subsets: ['latin'],
  weight: ['400', '500', '600', '700'],
  variable: '--font-dm-sans',
  display: 'swap',
});

const jetbrainsMono = JetBrains_Mono({
  subsets: ['latin'],
  weight: ['400', '500'],
  variable: '--font-jetbrains',
  display: 'swap',
});

export const viewport: Viewport = {
  themeColor: '#0c0a0e',
  width: 'device-width',
  initialScale: 1,
  maximumScale: 5,
  viewportFit: 'cover',
};

export const metadata: Metadata = {
  title: 'ytm-rs Music',
  description:
    'Lightweight YouTube Music client for Android and desktop with synced karaoke lyrics, 30 themes, 10-band equalizer, multi-account support, and Listen Together jams.',
  openGraph: {
    title: 'ytm-rs Music',
    description:
      'Lightweight YouTube Music client for Android and desktop with synced karaoke lyrics, 30 themes, 10-band equalizer, multi-account support, and Listen Together jams.',
    type: 'website',
  },
  twitter: {
    card: 'summary_large_image',
    title: 'ytm-rs Music',
    description:
      'Lightweight YouTube Music client for Android and desktop with synced karaoke lyrics, 30 themes, 10-band equalizer, and Listen Together jams.',
  },
  appleWebApp: {
    capable: true,
    statusBarStyle: 'black-translucent',
    title: 'ytm-rs',
  },
  icons: {
    icon: '/icon.svg',
    apple: '/apple-touch-icon.png',
  },
};

export default function RootLayout({ children }: { children: React.ReactNode }) {
  return (
    <html
      lang="en"
      className={`dark ${jakarta.variable} ${dmSans.variable} ${jetbrainsMono.variable}`}
      suppressHydrationWarning
    >
      <body className="antialiased selection:bg-[var(--ytm-accent)] selection:text-white" suppressHydrationWarning>
        {children}
      </body>
    </html>
  );
}
