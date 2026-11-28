import { NextRequest, NextResponse } from 'next/server';
import {
  FALLBACK_QUICK_PICKS,
  parseBrowseResponse,
  parsePlaylistDetailResponse,
} from '@/lib/innertube-parser';
import { postInnerTube } from '@/lib/ytm-server';

export async function POST(req: NextRequest) {
  try {
    const body = await req.json().catch(() => ({}));
    const browseId: string = body.browseId || 'FEmusic_home';
    const params: string | undefined = body.params;
    const hl: string = body.hl === 'pt-BR' ? 'pt' : body.hl === 'es' ? 'es' : 'en';
    const cookie: string | undefined = req.headers.get('x-ytm-cookie') || undefined;

    const payload: Record<string, unknown> = { browseId };
    if (params) payload.params = params;

    const raw = await postInnerTube('browse', payload, { cookie, hl });

    if (browseId.startsWith('VL') || browseId.startsWith('MPRE') || browseId.startsWith('FEmusic_liked')) {
      const detail = parsePlaylistDetailResponse(raw);
      return NextResponse.json({ mode: 'playlist', ...detail });
    }

    const parsed = parseBrowseResponse(raw);
    return NextResponse.json({
      mode: 'browse',
      browseId,
      chips: parsed.chips,
      shelves: parsed.shelves,
      quickPicks: FALLBACK_QUICK_PICKS,
    });
  } catch (err) {
    return NextResponse.json({
      mode: 'browse',
      browseId: 'FEmusic_home',
      chips: [
        { title: 'Energize', browseId: 'FEmusic_moods_and_genres_category', params: 'ggMPOg1uX1JOQWZFeDByc2Jm' },
        { title: 'Relax', browseId: 'FEmusic_moods_and_genres_category', params: 'ggMPOg1uX01Eek5Y' },
        { title: 'Workout', browseId: 'FEmusic_moods_and_genres_category', params: 'ggMPOg1uXzV2' },
        { title: 'Focus', browseId: 'FEmusic_moods_and_genres_category', params: 'ggMPOg1uX0Z3' },
      ],
      shelves: [
        {
          id: 'fallback-picks',
          title: 'Quick picks',
          kind: 'grid_tracks',
          tracks: FALLBACK_QUICK_PICKS,
        },
      ],
      quickPicks: FALLBACK_QUICK_PICKS,
      fallback: true,
      error: err instanceof Error ? err.message : 'Browse failed',
    });
  }
}
