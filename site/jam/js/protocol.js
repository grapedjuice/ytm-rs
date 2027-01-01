// What goes over the relay's socket (protocol v1, see server/README.md), checked before
// anything uses it: everyone in a room can send anything.

export const CODE = /^[ABCDEFGHJKMNPQRSTUVWXYZ23456789]{6}$/;
const VIDEO_ID = /^[\w-]{11}$/;
const IMAGE_HOST = /(^|\.)(ytimg\.com|googleusercontent\.com|ggpht\.com)$/;
const DEFAULT_CAP = 5;

/** A room code as typed (case, spaces, dashes, `JM` in front), or null. */
export function normalizeCode(raw) {
  const c = String(raw ?? '').replace(/[\s-]/g, '').toUpperCase();
  const key = c.length === 8 && c.startsWith('JM') ? c.slice(2) : c;
  return CODE.test(key) ? key : null;
}

export const isVideoId = (id) => typeof id === 'string' && VIDEO_ID.test(id);

function isYouTubeImage(url) {
  try {
    const u = new URL(url);
    return u.protocol === 'https:' && !u.port && !u.username && IMAGE_HOST.test(u.hostname);
  } catch {
    return false;
  }
}

const text = (v) => (typeof v === 'string' ? v : '');
const number = (v, fallback = 0) => (Number.isFinite(v) ? v : fallback);

/** A song from the room with only safe pictures left, or null when it isn't a YouTube video. */
export function cleanTrack(t) {
  if (!t || !isVideoId(t.id)) return null;
  // Everything else is kept: when this page becomes the host, it sends the song on.
  return {
    ...t,
    title: text(t.title),
    artists: (Array.isArray(t.artists) ? t.artists : []).filter((a) => a && typeof a.name === 'string'),
    duration: Number.isFinite(t.duration) ? Math.min(Math.max(0, Math.trunc(t.duration)), 86_400) : null,
    thumbs: (Array.isArray(t.thumbs) ? t.thumbs : []).filter((th) => th && isYouTubeImage(th.url)),
  };
}

/** The host's state, or null when a song in it is bad: its index would no longer fit. */
export function cleanState(s) {
  if (!s || !Array.isArray(s.queue) || (s.vid && !isVideoId(s.vid))) return null;
  const queue = s.queue.map(cleanTrack);
  if (queue.includes(null)) return null;
  const aligned = Array.isArray(s.entries) && s.entries.length === queue.length;
  const entries = queue.map((t, i) => {
    if (aligned) return s.entries[i] ?? null;
    // Older hosts name one person per song instead of per row.
    const owner = s.owner?.[t.id];
    const by = s.by?.[t.id];
    return owner || by ? { id: `${t.id}-${i}`, owner: text(owner), by: by ?? null } : null;
  });
  return {
    queue,
    entries,
    index: Math.min(Math.max(0, Math.trunc(number(s.index))), Math.max(0, queue.length - 1)),
    vid: text(s.vid),
    pos: Math.max(0, number(s.pos)),
    playing: s.playing === true,
    play_now: s.play_now === true,
    // Missing: the cap from before hosts could pick one. Null: no limit.
    guest_waiting: s.guest_waiting === undefined ? DEFAULT_CAP : s.guest_waiting,
  };
}

/** The host's `room` at `pos` ms, as it's sent. */
export function wireState(room, pos) {
  const { queue, entries, index, playing, play_now, guest_waiting } = room;
  // Per song rather than per row, for clients from before `entries`.
  const by = {};
  const owner = {};
  queue.forEach((t, i) => {
    if (entries[i]?.by) by[t.id] = entries[i].by;
    if (entries[i]?.owner) owner[t.id] = entries[i].owner;
  });
  return { queue, entries, by, owner, index, vid: queue[index]?.id ?? '', pos: Math.round(pos), playing, play_now, guest_waiting };
}

export const artistLine = (t) => t.artists.map((a) => a.name).join(', ');
