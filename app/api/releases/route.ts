import { NextResponse } from 'next/server';
import type { GitHubRelease } from '@/lib/types';

export async function GET() {
  try {
    const res = await fetch('https://api.github.com/repos/grapedjuice/ytm-rs/releases?per_page=6', {
      headers: {
        Accept: 'application/vnd.github+json',
        'User-Agent': 'ytm-rs-android-web',
      },
      next: { revalidate: 300 },
    });

    if (!res.ok) {
      throw new Error(`GitHub API ${res.status}`);
    }

    const raw = (await res.json()) as GitHubRelease[];
    const releases = raw.map((r) => ({
      tag_name: r.tag_name,
      name: r.name || r.tag_name,
      published_at: r.published_at,
      html_url: r.html_url,
      body: r.body || '',
      prerelease: r.prerelease,
      assets: (r.assets || []).slice(0, 8).map((a) => ({
        name: a.name,
        size: a.size,
        browser_download_url: a.browser_download_url,
      })),
    }));

    return NextResponse.json({ releases });
  } catch {
    return NextResponse.json({
      releases: [
        {
          tag_name: 'v0.4.0',
          name: 'ytm-rs 0.4.0',
          published_at: '2026-11-25T01:06:40Z',
          html_url: 'https://github.com/grapedjuice/ytm-rs/releases/tag/v0.4.0',
          body: '30 themes, Listen Together jams, Spotify transfer, 10-band equalizer, synced karaoke lyrics, and offline .m4a downloads.',
          prerelease: false,
          assets: [],
        },
      ],
      fallback: true,
    });
  }
}
