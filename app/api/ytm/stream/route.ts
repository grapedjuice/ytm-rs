import { NextRequest, NextResponse } from 'next/server';
import { buildSapisidAuthHeader, YTM_ORIGIN } from '@/lib/ytm-server';

export async function POST(req: NextRequest) {
  try {
    const body = await req.json().catch(() => ({}));
    const videoId: string = body.videoId || '';
    const quality: string = body.quality || 'opus256';
    const cookie: string | undefined = req.headers.get('x-ytm-cookie') || undefined;

    if (!videoId || videoId.startsWith('local:')) {
      return NextResponse.json({ mode: 'local' });
    }

    // Try visionOS / ANDROID_VR InnerTube player (or WEB_REMIX when signed in with cookie)
    const headers: Record<string, string> = {
      'Content-Type': 'application/json',
      'User-Agent':
        'Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15',
    };
    if (cookie) {
      headers['Cookie'] = cookie;
      const auth = buildSapisidAuthHeader(cookie, YTM_ORIGIN);
      if (auth) {
        headers['Authorization'] = auth;
        headers['X-Origin'] = YTM_ORIGIN;
      }
    }

    const playerPayload = cookie
      ? {
          context: {
            client: {
              clientName: 'WEB_REMIX',
              clientVersion: '1.20241120.01.00',
              hl: 'en',
              gl: 'US',
            },
          },
          videoId,
          contentCheckOk: true,
          racyCheckOk: true,
        }
      : {
          context: {
            client: {
              clientName: 'VISIONOS',
              clientVersion: '0.1',
              osName: 'visionOS',
              osVersion: '2.0',
              hl: 'en',
              gl: 'US',
            },
          },
          videoId,
          contentCheckOk: true,
          racyCheckOk: true,
        };

    const url = cookie
      ? `${YTM_ORIGIN}/youtubei/v1/player?prettyPrint=false`
      : 'https://youtubei.googleapis.com/youtubei/v1/player?prettyPrint=false';

    const res = await fetch(url, {
      method: 'POST',
      headers,
      body: JSON.stringify(playerPayload),
      signal: AbortSignal.timeout(6000),
    });

    if (res.ok) {
      const data = await res.json();
      const formats: Array<{
        itag?: number;
        url?: string;
        mimeType?: string;
        loudnessDb?: number;
        approxDurationMs?: string;
      }> = data?.streamingData?.adaptiveFormats || [];

      const preferredItags = quality === 'aac' ? [140, 139, 251] : [251, 140, 139];
      for (const itag of preferredItags) {
        const match = formats.find((f) => f.itag === itag && f.url);
        if (match?.url) {
          return NextResponse.json({
            mode: 'direct',
            proxyUrl: `/api/ytm/audio-proxy?url=${encodeURIComponent(match.url)}`,
            mimeType: match.mimeType || 'audio/mp4',
            loudnessDb: match.loudnessDb ?? null,
            durationMs: parseInt(match.approxDurationMs || '0', 10) || 0,
          });
        }
      }
    }

    return NextResponse.json({ mode: 'iframe', videoId });
  } catch {
    return NextResponse.json({ mode: 'iframe' });
  }
}
