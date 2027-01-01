// Draws a session. Names and titles come from other people: they only ever go in as text.

import { colorsOf, cover } from './art.js?v=__V__';
import { icon, setIcon } from './icons.js?v=__V__';
import { LyricsView } from './lyrics-view.js?v=__V__';
import { artistLine } from './protocol.js?v=__V__';

const $ = (id) => document.getElementById(id);

const STATUS = {
  following: (s) => (s.hostName ? `In sync with ${s.hostName}` : 'In sync'),
  syncing: () => 'Catching up…',
  paused: (s) => (s.hosting ? 'Paused for everyone' : 'The jam is paused'),
  away: () => 'Paused here. The jam plays on.',
  blocked: () => 'Your browser needs a tap before it plays sound.',
  stuck: () => "YouTube isn't loading this song. It may be your connection.",
  failed: (s) => (s.hosting ? "This song can't play here. Skipping it…" : "YouTube doesn't let this song play here. You'll be back with the next one."),
  idle: (s) => (s.hosting ? 'Nothing playing. Add a song to start.' : 'Waiting for the host to play something'),
  hosting: () => "You're the host. Everyone hears what plays here.",
};

export const time = (ms) => {
  const s = Math.max(0, Math.floor(ms / 1000));
  const [h, m] = [Math.floor(s / 3600), Math.floor(s / 60) % 60];
  return `${h ? `${h}:${String(m).padStart(2, '0')}` : m}:${String(s % 60).padStart(2, '0')}`;
};

function el(tag, className, ...children) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  node.append(...children.filter((c) => c != null));
  return node;
}

/** Only touches the page when something is different: this runs four times a second. */
function text(node, value) {
  if (node.textContent !== value) node.textContent = value;
}

function thumb(track) {
  const img = el('img', 'song__cover');
  Object.assign(img, { src: cover(track, 120), alt: '', width: 44, height: 44, loading: 'lazy', decoding: 'async' });
  return img;
}

/** A song's cover, title and artist. */
export function songLabel(track, by) {
  const title = el('span', 'song__title', track.title || 'Untitled');
  return [thumb(track), el('span', 'song__text', title, el('span', 'song__artist', [artistLine(track), by && `Added by ${by}`].filter(Boolean).join(' · ')))];
}

export class View {
  #drawn = {};
  #seeking = false;
  #session;
  #lyrics;

  constructor(session) {
    this.#session = session;
    this.#lyrics = new LyricsView(session);
    const seek = $('seek');
    seek.addEventListener('input', () => {
      this.#seeking = true;
      this.#progress();
    });
    seek.addEventListener('change', () => {
      this.#seeking = false;
      session.control({ k: 'seek', pos: Math.round(Number(seek.value)) });
    });
  }

  draw() {
    const s = this.#session;
    this.#song();
    this.#controls();
    this.#progress();
    this.#if('queue', [s.room.queue, s.room.index, s.canControl, s.room.entries.length], () => this.#queue());
    this.#if('people', [s.members, s.hostId, s.you], () => this.#people());
    this.#lyrics.draw();
  }

  /** Runs `draw` when what it depends on changed. */
  #if(name, now, draw) {
    const was = this.#drawn[name];
    if (was && now.every((v, i) => v === was[i])) return;
    this.#drawn[name] = now;
    draw();
  }

  #song() {
    const song = this.#session.current;
    this.#if('song', [song?.id, song?.title], () => {
      text($('title'), song?.title || 'Nothing playing');
      text($('artist'), song ? artistLine(song) : '');
      document.title = song ? `${song.title} · Jam ${$('room-code').textContent}` : `Jam ${$('room-code').textContent} · Aeri`;
      $('stage').classList.toggle('is-empty', !song);
      $('watch').href = song ? `https://music.youtube.com/watch?v=${song.id}` : '#';
      if (song) this.#colors(song);
    });
  }

  async #colors(song) {
    const colors = (await colorsOf(cover(song, 120))) ?? { one: '#26232b', two: '#1a181f', accent: '#f2f0f5' };
    if (this.#session.current?.id !== song.id) return;
    for (const [name, value] of Object.entries(colors)) document.documentElement.style.setProperty(`--cover-${name}`, value);
  }

  #controls() {
    const s = this.#session;
    const { status } = s;
    text($('status'), s.connection === 'reconnecting' ? 'Connection lost, reconnecting…' : STATUS[status](s));
    $('status').dataset.status = s.connection === 'open' ? status : 'syncing';
    $('rejoin').hidden = !['away', 'blocked', 'stuck'].includes(status);
    text($('rejoin-label'), { blocked: 'Start listening', stuck: 'Try again' }[status] ?? 'Catch up');
    $('watch').hidden = status !== 'failed';

    $('transport').hidden = !s.canControl;
    for (const id of ['toggle', 'prev', 'skip']) $(id).disabled = !s.current;
    setIcon($('toggle').firstElementChild, s.room.playing ? 'pause' : 'play');
    $('toggle').setAttribute('aria-label', s.room.playing ? 'Pause' : 'Play');
    $('add').hidden = !s.canAdd;
    $('add-off').hidden = s.canAdd;
    $('hosting').hidden = !s.hosting;
    $('allow-add').checked = s.room.queueOpen;
    $('allow-control').checked = s.room.control;
  }

  #progress() {
    const s = this.#session;
    const seek = $('seek');
    const { duration } = s;
    const known = duration > 0 && !s.live;
    seek.disabled = !s.canControl || !known;
    seek.max = known ? Math.round(duration) : 1;
    if (!this.#seeking) seek.value = known ? Math.round(s.position) : 0;
    const at = Number(seek.value);
    seek.style.setProperty('--at', `${known ? (at / duration) * 100 : 0}%`);
    seek.setAttribute('aria-valuetext', known ? `${time(at)} of ${time(duration)}` : 'Unknown length');
    text($('at'), s.live ? 'Live' : time(known ? at : s.position));
    text($('length'), known ? time(duration) : '');
  }

  #queue() {
    const s = this.#session;
    const { queue, entries, index } = s.room;
    const rows = queue.slice(index).map((track, n) => {
      const i = index + n;
      const by = entries[i]?.by ?? s.members.find((m) => m.id === entries[i]?.owner)?.name;
      const length = track.duration ? el('span', 'song__length', time(track.duration * 1000)) : null;
      const inside = [...songLabel(track, by), length];
      const jumps = n > 0 && s.canControl;
      const row = el(jumps ? 'button' : 'div', 'song', ...inside);
      if (jumps) {
        row.type = 'button';
        row.addEventListener('click', () => s.control({ k: 'jump', index: i }));
      }
      const li = el('li', n === 0 ? 'is-current' : '', row);
      if (n === 0) li.setAttribute('aria-current', 'true');
      return li;
    });
    $('queue').replaceChildren(...rows);
    $('queue-empty').hidden = rows.length > 1;
  }

  #people() {
    const s = this.#session;
    $('people').replaceChildren(...s.members.map((m) => {
      const hosts = m.id === s.hostId;
      const name = el('span', 'person__name', m.name, m.id === s.you ? el('span', 'person__you', ' (you)') : null);
      return el('li', hosts ? 'person is-host' : 'person', icon(hosts ? 'crown' : 'headphones'), name, hosts ? el('span', 'person__role', 'Host') : null);
    }));
    text($('people-count'), String(s.members.length));
  }
}
