import { NextRequest, NextResponse } from 'next/server';

export async function POST(req: NextRequest) {
  try {
    const body = await req.json().catch(() => ({}));
    const service: string = body.service || '';
    const title: string = body.title || '';
    const artist: string = body.artist || '';
    const album: string = body.album || '';
    const token: string = body.token || '';
    const mode: 'playing_now' | 'single' = body.mode === 'single' ? 'single' : 'playing_now';

    if (service === 'listenbrainz' && token && title && artist) {
      const payload = {
        listen_type: mode,
        payload: [
          {
            ...(mode === 'single' ? { listened_at: Math.floor(Date.now() / 1000) } : {}),
            track_metadata: {
              artist_name: artist,
              track_name: title,
              ...(album ? { release_name: album } : {}),
            },
          },
        ],
      };

      const lbRes = await fetch('https://api.listenbrainz.org/1/submit-listens', {
        method: 'POST',
        headers: {
          Authorization: `Token ${token}`,
          'Content-Type': 'application/json',
        },
        body: JSON.stringify(payload),
        signal: AbortSignal.timeout(5000),
      });

      if (!lbRes.ok) {
        return NextResponse.json({ ok: false, status: lbRes.status }, { status: 400 });
      }
      return NextResponse.json({ ok: true, service: 'listenbrainz' });
    }

    return NextResponse.json({ ok: true, queued: true });
  } catch {
    return NextResponse.json({ ok: false }, { status: 500 });
  }
}
