import { NextRequest, NextResponse } from 'next/server';
import { FALLBACK_QUICK_PICKS, parseSearchResponse } from '@/lib/innertube-parser';
import { postInnerTube } from '@/lib/ytm-server';
import type { SearchFilter } from '@/lib/types';

// InnerTube WEB_REMIX search params for category tabs
const SEARCH_FILTER_PARAMS: Record<SearchFilter, string | undefined> = {
  all: undefined,
  songs: 'EgWKAQIIAWoKEAMQBBAJEAoQBQ%3D%3D',
  albums: 'EgWKAQIYAWoKEAMQBBAJEAoQBQ%3D%3D',
  artists: 'EgWKAQIgAWoKEAMQBBAJEAoQBQ%3D%3D',
  playlists: 'EgeKAQQoAEABagoQAxAEEAkQChAF',
};

export async function POST(req: NextRequest) {
  try {
    const body = await req.json().catch(() => ({}));
    const query: string = (body.query || '').trim();
    const filter: SearchFilter = body.filter || 'all';
    const hl: string = body.hl === 'pt-BR' ? 'pt' : body.hl === 'es' ? 'es' : 'en';
    const cookie: string | undefined = req.headers.get('x-ytm-cookie') || undefined;

    if (!query) {
      return NextResponse.json({ topResult: null, tracks: [], cards: [] });
    }

    const payload: Record<string, unknown> = { query };
    const filterParam = SEARCH_FILTER_PARAMS[filter];
    if (filterParam) {
      payload.params = decodeURIComponent(filterParam);
    }

    const raw = await postInnerTube('search', payload, { cookie, hl });
    const parsed = parseSearchResponse(raw);
    return NextResponse.json(parsed);
  } catch (err) {
    const body = await req.clone().json().catch(() => ({}));
    const q = String(body?.query || '').toLowerCase();
    const matched = FALLBACK_QUICK_PICKS.filter(
      (t) => t.title.toLowerCase().includes(q) || t.artist.toLowerCase().includes(q)
    );
    return NextResponse.json({
      topResult: matched[0] || FALLBACK_QUICK_PICKS[0],
      tracks: matched.length > 0 ? matched : FALLBACK_QUICK_PICKS,
      cards: [],
      fallback: true,
      error: err instanceof Error ? err.message : 'Search failed',
    });
  }
}
