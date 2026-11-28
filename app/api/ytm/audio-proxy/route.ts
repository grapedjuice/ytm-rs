import { NextRequest, NextResponse } from 'next/server';

export async function GET(req: NextRequest) {
  const rawUrl = req.nextUrl.searchParams.get('url');
  if (!rawUrl) {
    return NextResponse.json({ error: 'Missing url' }, { status: 400 });
  }

  let parsed: URL;
  try {
    parsed = new URL(rawUrl);
  } catch {
    return NextResponse.json({ error: 'Invalid url' }, { status: 400 });
  }

  // Allow only googlevideo.com media CDNs to prevent SSRF
  if (!parsed.hostname.endsWith('.googlevideo.com') && parsed.hostname !== 'googlevideo.com') {
    return NextResponse.json({ error: 'Host not permitted' }, { status: 403 });
  }

  const range = req.headers.get('range');
  const upstreamHeaders: Record<string, string> = {
    'User-Agent': 'Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15',
  };
  if (range) upstreamHeaders['Range'] = range;

  try {
    const upstream = await fetch(parsed.toString(), {
      headers: upstreamHeaders,
      signal: AbortSignal.timeout(15000),
    });

    const outHeaders = new Headers();
    const ct = upstream.headers.get('content-type');
    const cl = upstream.headers.get('content-length');
    const cr = upstream.headers.get('content-range');
    if (ct) outHeaders.set('Content-Type', ct);
    if (cl) outHeaders.set('Content-Length', cl);
    if (cr) outHeaders.set('Content-Range', cr);
    outHeaders.set('Accept-Ranges', 'bytes');
    outHeaders.set('Access-Control-Allow-Origin', '*');

    return new NextResponse(upstream.body, {
      status: upstream.status,
      headers: outHeaders,
    });
  } catch {
    return NextResponse.json({ error: 'Stream fetch failed' }, { status: 502 });
  }
}
