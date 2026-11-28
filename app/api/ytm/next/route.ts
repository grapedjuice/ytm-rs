import { NextRequest, NextResponse } from 'next/server';
import { FALLBACK_QUICK_PICKS, parseNextQueueResponse } from '@/lib/innertube-parser';
import { postInnerTube } from '@/lib/ytm-server';

export async function POST(req: NextRequest) {
  try {
    const body = await req.json().catch(() => ({}));
    const videoId: string | undefined = body.videoId;
    const playlistId: string | undefined = body.playlistId;
    const hl: string = body.hl === 'pt-BR' ? 'pt' : body.hl === 'es' ? 'es' : 'en';
    const cookie: string | undefined = req.headers.get('x-ytm-cookie') || undefined;

    if (!videoId && !playlistId) {
      return NextResponse.json({ tracks: [] });
    }

    const payload: Record<string, unknown> = {
      isAudioOnly: true,
      enablePersistentPlaylistPanel: true,
    };
    if (videoId) payload.videoId = videoId;
    if (playlistId) payload.playlistId = playlistId;
    if (videoId && !playlistId) payload.playlistId = `RDAMVM${videoId}`;

    const raw = await postInnerTube('next', payload, { cookie, hl });
    const tracks = parseNextQueueResponse(raw);
    return NextResponse.json({ tracks: tracks.length > 0 ? tracks : FALLBACK_QUICK_PICKS.slice(0, 6) });
  } catch {
    return NextResponse.json({ tracks: FALLBACK_QUICK_PICKS.slice(0, 6), fallback: true });
  }
}
