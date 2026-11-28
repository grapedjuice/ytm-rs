import crypto from 'node:crypto';

export const YTM_ORIGIN = 'https://music.youtube.com';

const WEB_REMIX_VERSION = '1.20241120.01.00';

export function buildYtmContext(hl = 'en', gl = 'US') {
  return {
    client: {
      clientName: 'WEB_REMIX',
      clientVersion: WEB_REMIX_VERSION,
      hl,
      gl,
    },
  };
}

/**
 * Extracts SAPISID / __Secure-3PAPISID from a raw Cookie header string
 * and computes YouTube Music's SAPISIDHASH Authorization header
 * (matching grapedjuice/ytm-rs src/webmusic.rs).
 */
export function buildSapisidAuthHeader(cookieHeader: string, origin = YTM_ORIGIN): string | null {
  if (!cookieHeader) return null;
  const parts = cookieHeader.split(';').map((p) => p.trim());
  let sapisid = '';
  for (const part of parts) {
    const eq = part.indexOf('=');
    if (eq === -1) continue;
    const name = part.slice(0, eq).trim();
    const val = part.slice(eq + 1).trim();
    if (name === 'SAPISID' || name === '__Secure-3PAPISID' || name === '__Secure-1PAPISID') {
      if (!sapisid) sapisid = val;
    }
  }
  if (!sapisid) return null;

  const ts = Math.floor(Date.now() / 1000);
  const hash = crypto.createHash('sha1').update(`${ts} ${sapisid} ${origin}`).digest('hex');
  return `SAPISIDHASH ${ts}_${hash}`;
}

export async function postInnerTube(
  endpoint: string,
  payload: Record<string, unknown>,
  options?: { cookie?: string; hl?: string; gl?: string }
) {
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    'User-Agent':
      'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36',
    Origin: YTM_ORIGIN,
    Referer: `${YTM_ORIGIN}/`,
    'X-YouTube-Client-Name': '67',
    'X-YouTube-Client-Version': WEB_REMIX_VERSION,
  };

  if (options?.cookie) {
    headers['Cookie'] = options.cookie;
    const auth = buildSapisidAuthHeader(options.cookie, YTM_ORIGIN);
    if (auth) {
      headers['Authorization'] = auth;
      headers['X-Origin'] = YTM_ORIGIN;
    }
  }

  const body = {
    context: buildYtmContext(options?.hl || 'en', options?.gl || 'US'),
    ...payload,
  };

  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), 9000);
  try {
    const res = await fetch(`${YTM_ORIGIN}/youtubei/v1/${endpoint}?prettyPrint=false`, {
      method: 'POST',
      headers,
      body: JSON.stringify(body),
      signal: controller.signal,
      cache: 'no-store',
    });
    if (!res.ok) {
      throw new Error(`InnerTube ${endpoint} returned ${res.status}`);
    }
    return await res.json();
  } finally {
    clearTimeout(timer);
  }
}
