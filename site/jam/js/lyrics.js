// A song's lyrics from LRCLIB, found as the app finds them there (src/lyrics.rs): by title
// and first artist, and only for a recording as long as this one.

const SEARCH = 'https://lrclib.net/api/search';
const TIMEOUT_MS = 10_000;
/** Names alone could be a cover's or a live version's: those are another length. */
const MAX_OFF_MS = 3000;
/** A line stays up through a pause this short; a longer one shows as a break. */
const BREAK_MS = 6000;

const VIDEO_WORDS = new Set(('official video music lyric lyrics lyrical audio visualizer visualiser hd 4k hq mv clip '
  + 'videoclip officiel full song with').split(' '));
const TRAILING = /[\s\-–|:"']+(official (music |lyric )?video|official (audio|visualizer)|(music|lyric|lyrical) video|video song|full video)$/i;
const STAMP = /\[(\d+):(\d{1,2}(?:[.:]\d{1,3})?)\]/g;
const WORD_STAMP = /<\d+:\d{1,2}(?:[.:]\d{1,3})?>/g;

const words = (s) => s.toLowerCase().split(/[^\p{L}\p{N}]+/u).filter(Boolean);
const joined = (s) => words(s).join('');

/** What to look a song up by: without what marks a video, its artist in front, or guests. */
export function lyricsNames(track) {
  let artist = track.artists[0]?.name ?? '';
  let title = track.title.split(' | ')[0]
    .replace(/\(([^)]*)\)|\[([^\]]*)\]/g, (all, a, b) => (words(a ?? b).every((w) => VIDEO_WORDS.has(w)) ? '' : all))
    .trim()
    .replace(TRAILING, '');
  const dash = title.indexOf(' - ');
  if (dash > 0) {
    const lead = title.slice(0, dash).trim();
    // A video's artist can be its channel: "RickAstleyVEVO".
    const isArtist = (name) => joined(name).replace(/(vevo|official)$/, '') === joined(lead);
    if (joined(lead) && track.artists.some((a) => isArtist(a.name))) {
      if (isArtist(artist)) artist = lead;
      title = title.slice(dash + 3).trim();
    }
  }
  title = title.replace(/\s*[([](feat|ft\.)[^)\]]*[)\]]$/i, '');
  return { title: title.replace(/\s+/g, ' '), artist };
}

/** The lines of an LRC file in order, each with its start in ms. Breaks have no text. */
export function parseLrc(lrc) {
  const lines = [];
  for (const raw of lrc.split('\n')) {
    const stamps = [...raw.matchAll(STAMP)];
    const text = raw.replace(STAMP, '').replace(WORD_STAMP, '').replace(/\s+/g, ' ').trim();
    for (const [, min, sec] of stamps) {
      lines.push({ start: Math.round((Number(min) * 60 + Number(sec.replace(':', '.'))) * 1000), text: text === '♪' ? '' : text });
    }
  }
  lines.sort((a, b) => a.start - b.start);
  if (lines[0]?.start > BREAK_MS && lines[0].text) lines.unshift({ start: 0, text: '' });
  return lines.filter((l, i) => l.text || (lines[i + 1]?.text && lines[i + 1].start - l.start >= BREAK_MS));
}

/** The best of LRCLIB's `hits` for a song `duration` ms long, or null: synced, then closest. */
export function pick(hits, duration) {
  const off = (h) => Math.abs(h.duration * 1000 - duration);
  const filled = (v) => typeof v === 'string' && v.trim() !== '';
  const fits = (Array.isArray(hits) ? hits : []).filter((h) => h && !h.instrumental && off(h) <= MAX_OFF_MS);
  const closest = (key) => fits.filter((h) => filled(h[key])).sort((a, b) => off(a) - off(b))[0]?.[key];
  const lines = parseLrc(closest('syncedLyrics') ?? '');
  if (lines.some((l) => l.text)) return { synced: true, lines };
  const plain = closest('plainLyrics');
  return plain ? { synced: false, lines: plain.trim().split('\n').map((l) => ({ start: null, text: l.trim() })) } : null;
}

/** Which line is sung at `pos` ms; -1 before the first. */
export const lineAt = (lines, pos) => lines.findLastIndex((l) => l.start <= pos);

/** Lyrics for `track`, `duration` ms long, or null when there are none. Throws when LRCLIB can't be reached. */
export async function findLyrics(track, duration) {
  const { title, artist } = lyricsNames(track);
  if (!title || !artist) return null;
  const res = await fetch(`${SEARCH}?${new URLSearchParams({ track_name: title, artist_name: artist })}`, {
    // LRCLIB asks clients to say who they are; a page can't set its User-Agent.
    headers: { 'Lrclib-Client': 'Aeri web (https://github.com/grapedjuice/aeri)' },
    signal: AbortSignal.timeout(TIMEOUT_MS),
  });
  if (!res.ok) throw new Error(`lrclib ${res.status}`);
  return pick(await res.json(), duration);
}
