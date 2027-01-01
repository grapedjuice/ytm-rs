// The Lyrics tab: the line being sung in the middle, lit. Only looks a song up once the tab
// is open, so nobody's songs go to LRCLIB unasked.

import { findLyrics, lineAt } from './lyrics.js?v=__V__';

/** Drawn a few times a second: this much ahead is on time on average. */
const AHEAD_MS = 125;
/** After scrolling by hand, the lyrics stay where they were put for this long. */
const HANDS_OFF_MS = 4000;
const NOTES = {
  loading: 'Loading lyrics…',
  none: 'No lyrics for this song',
  failed: "Couldn't reach the lyrics service.",
  idle: 'Lyrics show here once a song plays.',
};
const $ = (id) => document.getElementById(id);

export class LyricsView {
  #session;
  /** By song id: `loading`, `failed`, `none`, or the lyrics. */
  #found = new Map();
  #drawn = [];
  #rows = [];
  #at = null;
  #touched = -Infinity;
  #opened = false;

  constructor(session) {
    this.#session = session;
    const box = $('lyrics');
    const touched = () => { this.#touched = performance.now(); };
    box.onwheel = touched;
    box.ontouchmove = touched;
    box.onkeydown = touched;
    // The scrollbar: a press on the box itself rather than a line.
    box.onpointerdown = (e) => { if (e.target === box) touched(); };
    $('lyrics-retry').onclick = () => {
      this.#found.delete(session.current?.id);
      this.draw();
    };
  }

  draw() {
    if ($('panel-lyrics').hidden) {
      // Opening the tab again starts at the line being sung.
      this.#at = null;
      this.#touched = -Infinity;
      this.#opened = true;
      return;
    }
    const s = this.#session;
    const song = s.current;
    if (song && !this.#found.has(song.id)) this.#find(song);
    const found = song ? this.#found.get(song.id) ?? 'loading' : 'idle';
    const taps = s.canControl && found.synced === true;
    if (this.#drawn[0] !== found || this.#drawn[1] !== taps) {
      this.#drawn = [found, taps];
      this.#lines(found, taps);
    }
    if (found.synced) this.#follow(found.lines);
  }

  async #find(song) {
    // The room's length first: YouTube gives an ad's while one plays. A song from a link only
    // has one once it's loaded.
    const duration = song.duration * 1000 || this.#session.duration;
    if (!duration) return;
    this.#found.set(song.id, 'loading');
    const found = await findLyrics(song, duration).then((l) => l ?? 'none', () => 'failed');
    this.#found.set(song.id, found);
  }

  #lines(found, taps) {
    const note = NOTES[found];
    $('lyrics-note').textContent = note ?? "These lyrics aren't synced";
    $('lyrics-note').hidden = !note && found.synced;
    $('lyrics-retry').hidden = found !== 'failed';
    $('lyrics').hidden = !!note;
    $('lyrics').classList.toggle('is-synced', found.synced === true);
    this.#rows = (found.lines ?? []).map(({ start, text }) => {
      const row = document.createElement(taps ? 'button' : 'p');
      row.className = 'lyric';
      row.textContent = text || (found.synced ? '♪' : '\u00a0');
      if (taps) {
        row.type = 'button';
        row.onclick = () => {
          this.#touched = -Infinity;
          this.#session.control({ k: 'seek', pos: start });
        };
      }
      return row;
    });
    $('lyrics-lines').replaceChildren(...this.#rows);
    $('lyrics').scrollTop = 0;
    this.#at = null;
  }

  #follow(lines) {
    const at = lineAt(lines, this.#session.position + AHEAD_MS);
    const first = this.#at === null;
    const held = performance.now() - this.#touched < HANDS_OFF_MS;
    if (at !== this.#at) {
      this.#rows.forEach((row, i) => {
        row.classList.toggle('is-sung', i === at);
        if (i === at) row.setAttribute('aria-current', 'true');
        else row.removeAttribute('aria-current');
      });
    } else if (held || this.#touched === -Infinity) {
      return;
    }
    this.#at = at;
    if (held) return;
    this.#touched = -Infinity;
    const box = $('lyrics');
    if (this.#opened) {
      // On a phone the lyrics start below the song, partly off the screen.
      this.#opened = false;
      box.scrollIntoView({ block: 'nearest' });
    }
    const row = this.#rows[Math.max(0, at)];
    const still = first || matchMedia('(prefers-reduced-motion: reduce)').matches;
    box.scrollTo({ top: row.offsetTop - (box.clientHeight - row.offsetHeight) / 2, behavior: still ? 'instant' : 'smooth' });
  }
}
