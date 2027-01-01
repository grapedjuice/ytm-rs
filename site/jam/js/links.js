// Songs from links people paste. The embed has no search, and YouTube's needs a key.

import { isVideoId } from './protocol.js?v=__V__';

const HOSTS = new Set(['youtube.com', 'www.youtube.com', 'm.youtube.com', 'music.youtube.com']);

/** The video in a YouTube or YouTube Music link, or null. */
export function videoId(raw) {
  const input = String(raw ?? '').trim();
  let url;
  try {
    url = new URL(/^https?:\/\//i.test(input) ? input : `https://${input}`);
  } catch {
    return null;
  }
  let id = null;
  if (url.hostname === 'youtu.be') id = url.pathname.split('/')[1];
  else if (HOSTS.has(url.hostname)) {
    const [, kind, rest] = url.pathname.split('/');
    id = kind === 'watch' ? url.searchParams.get('v') : ['shorts', 'live', 'embed'].includes(kind) ? rest : null;
  }
  return isVideoId(id) ? id : null;
}

/** Title and channel of a video, as a song the room can take. Throws when there's none. */
export async function lookUp(id, signal) {
  const url = `https://www.youtube.com/oembed?${new URLSearchParams({ format: 'json', url: `https://www.youtube.com/watch?v=${id}` })}`;
  const res = await fetch(url, { signal });
  if (!res.ok) throw new Error(`oembed ${res.status}`);
  const { title, author_name: author } = await res.json();
  return {
    id,
    title: String(title ?? ''),
    // A song's own channel is "Artist - Topic".
    artists: author ? [{ name: String(author).replace(/ - Topic$/, ''), id: null }] : [],
    album: null,
    duration: null,
    thumbs: [{ url: `https://i.ytimg.com/vi/${id}/hqdefault.jpg`, width: 480, height: 360 }],
    track_nr: null,
    plays: null,
  };
}
