import { NextRequest, NextResponse } from 'next/server';
import { parseLrc } from '@/lib/lyrics-parser';
import type { LyricsResult } from '@/lib/types';

export async function GET(req: NextRequest) {
  const { searchParams } = new URL(req.url);
  const title = (searchParams.get('title') || '').trim();
  const artist = (searchParams.get('artist') || '').trim();
  const videoId = (searchParams.get('videoId') || '').trim();
  const durationSec = parseInt(searchParams.get('duration') || '0', 10) || 0;

  if (!title && !videoId) {
    return NextResponse.json<LyricsResult>({ provider: 'none', syncKind: 'none', lines: [] });
  }

  // 1. Try Better Lyrics Unison API (word-by-word karaoke)
  if (videoId) {
    try {
      const unisonUrl = new URL('https://unison.betterlyrics.org/lyrics');
      unisonUrl.searchParams.set('videoId', videoId);
      if (title) unisonUrl.searchParams.set('song', title);
      if (artist) unisonUrl.searchParams.set('artist', artist);
      const uRes = await fetch(unisonUrl.toString(), {
        headers: { 'User-Agent': 'ytm-rs/0.4.0 (https://github.com/grapedjuice/ytm-rs)' },
        signal: AbortSignal.timeout(3500),
      });
      if (uRes.ok) {
        const uData = await uRes.json();
        const rawLrc = uData?.lrc || uData?.lyrics || '';
        if (typeof rawLrc === 'string' && rawLrc.includes('[')) {
          const lines = parseLrc(rawLrc, durationSec * 1000 || 240_000);
          if (lines.length > 0) {
            const hasWords = lines.some((l) => l.words && l.words.length > 0);
            return NextResponse.json<LyricsResult>({
              provider: 'unison',
              syncKind: hasWords ? 'word' : 'line',
              lines,
              curator: uData?.curator || uData?.author,
            });
          }
        }
      }
    } catch {
      // Fall through to LRCLIB
    }
  }

  // 2. Try LRCLIB synced / plain lyrics
  try {
    const lrcUrl = new URL('https://lrclib.net/api/search');
    if (title) lrcUrl.searchParams.set('track_name', title);
    if (artist) lrcUrl.searchParams.set('artist_name', artist);

    const lRes = await fetch(lrcUrl.toString(), {
      headers: { 'User-Agent': 'ytm-rs/0.4.0 (https://github.com/grapedjuice/ytm-rs)' },
      signal: AbortSignal.timeout(4500),
    });

    if (lRes.ok) {
      const candidates = (await lRes.json()) as Array<{
        syncedLyrics?: string;
        plainLyrics?: string;
        duration?: number;
      }>;
      if (Array.isArray(candidates) && candidates.length > 0) {
        const bestSynced =
          candidates.find(
            (c) =>
              c.syncedLyrics &&
              (!durationSec || !c.duration || Math.abs(c.duration - durationSec) <= 8)
          ) || candidates.find((c) => Boolean(c.syncedLyrics));

        if (bestSynced?.syncedLyrics) {
          const lines = parseLrc(bestSynced.syncedLyrics, (bestSynced.duration || durationSec || 240) * 1000);
          if (lines.length > 0) {
            return NextResponse.json<LyricsResult>({
              provider: 'lrclib',
              syncKind: lines.some((l) => l.words && l.words.length > 0) ? 'word' : 'line',
              lines,
            });
          }
        }

        const plain = candidates.find((c) => Boolean(c.plainLyrics))?.plainLyrics;
        if (plain) {
          const rawLines = plain
            .split(/\r?\n/)
            .map((t) => t.trim())
            .filter(Boolean);
          const stepMs = Math.max(2500, Math.floor(((durationSec || 180) * 1000) / Math.max(1, rawLines.length)));
          return NextResponse.json<LyricsResult>({
            provider: 'lrclib',
            syncKind: 'plain',
            plainText: plain,
            lines: rawLines.map((text, idx) => ({
              startMs: idx * stepMs,
              endMs: (idx + 1) * stepMs,
              text,
            })),
          });
        }
      }
    }
  } catch {
    // Fall through
  }

  return NextResponse.json<LyricsResult>({ provider: 'none', syncKind: 'none', lines: [] });
}
