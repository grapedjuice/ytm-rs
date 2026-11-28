import { NextRequest, NextResponse } from 'next/server';
import { parseSearchResponse } from '@/lib/innertube-parser';
import { postInnerTube } from '@/lib/ytm-server';
import type { Track } from '@/lib/types';

interface TransferMatch {
  sourceQuery: string;
  matched: Track | null;
  alternatives: Track[];
  confidence: 'high' | 'review' | 'none';
}

export async function POST(req: NextRequest) {
  try {
    const body = await req.json().catch(() => ({}));
    const rawInput: string = (body.input || '').trim();
    if (!rawInput) {
      return NextResponse.json({ error: 'Provide a Spotify playlist URL or track list' }, { status: 400 });
    }

    let queries: string[] = [];
    let playlistTitle = 'Imported Spotify Playlist';

    // If it's a Spotify playlist URL, fetch the public embed page metadata
    const spotifyMatch = rawInput.match(/open\.spotify\.com\/playlist\/([a-zA-Z0-9]+)/);
    if (spotifyMatch) {
      try {
        const embedUrl = `https://open.spotify.com/embed/playlist/${spotifyMatch[1]}`;
        const res = await fetch(embedUrl, {
          headers: { 'User-Agent': 'Mozilla/5.0' },
          signal: AbortSignal.timeout(6000),
        });
        if (res.ok) {
          const html = await res.text();
          const nextDataMatch = html.match(/<script id="__NEXT_DATA__"[^>]*>([\s\S]*?)<\/script>/);
          if (nextDataMatch) {
            const nextJson = JSON.parse(nextDataMatch[1]);
            const entity = nextJson?.props?.pageProps?.state?.data?.entity;
            if (entity?.name) playlistTitle = entity.name;
            const trackList = entity?.trackList || [];
            queries = trackList
              .slice(0, 25)
              .map((t: { title?: string; subtitle?: string }) =>
                [t.title, t.subtitle].filter(Boolean).join(' - ')
              )
              .filter(Boolean);
          }
        }
      } catch {
        // Fallback if Spotify blocks embed
      }
    }

    if (queries.length === 0 && !spotifyMatch) {
      queries = rawInput
        .split(/\r?\n/)
        .map((line) => line.trim())
        .filter(Boolean)
        .slice(0, 25);
    }

    if (queries.length === 0) {
      return NextResponse.json(
        {
          error:
            'Could not read tracks from that Spotify link (it may be private). Paste track lines ("Artist - Song") to match them directly.',
        },
        { status: 422 }
      );
    }

    const matches: TransferMatch[] = await Promise.all(
      queries.map(async (q) => {
        try {
          const raw = await postInnerTube('search', { query: q, params: 'EgWKAQIIAWoKEAMQBBAJEAoQBQ==' });
          const parsed = parseSearchResponse(raw);
          const candidates = parsed.tracks.slice(0, 4);
          if (candidates.length === 0) {
            return { sourceQuery: q, matched: null, alternatives: [], confidence: 'none' };
          }
          const top = candidates[0];
          const qLower = q.toLowerCase();
          const high =
            qLower.includes(top.title.toLowerCase()) ||
            top.title.toLowerCase().includes(qLower.split('-')[0].trim());
          return {
            sourceQuery: q,
            matched: top,
            alternatives: candidates.slice(1),
            confidence: high ? 'high' : 'review',
          };
        } catch {
          return { sourceQuery: q, matched: null, alternatives: [], confidence: 'none' };
        }
      })
    );

    return NextResponse.json({ playlistTitle, matches });
  } catch (err) {
    return NextResponse.json(
      { error: err instanceof Error ? err.message : 'Transfer failed' },
      { status: 500 }
    );
  }
}
