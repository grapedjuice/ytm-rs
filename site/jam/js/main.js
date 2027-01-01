// The invite page: opens the jam in Aeri, or joins it right here.

import { setIcon, drawIcons } from './icons.js?v=__V__';
import { lookUp, videoId } from './links.js?v=__V__';
import { Player } from './player.js?v=__V__';
import { normalizeCode } from './protocol.js?v=__V__';
import { Relay, relayAddress } from './relay.js?v=__V__';
import { Session } from './session.js?v=__V__';
import { songLabel, View } from './view.js?v=__V__';

const NAME_KEY = 'aeri-jam-name';
const TOAST_MS = 3200;
const $ = (id) => document.getElementById(id);

const CLOSED = {
  not_found: 'No jam with that code. It may have ended: ask for a new link.',
  full: 'This jam is full. Try again when someone leaves.',
  ended: 'The host ended the jam.',
  lost: 'Lost the connection to the jam. Check your internet and join again.',
  youtube: "YouTube's player didn't load. Check your connection or content blocker, then try again.",
};

const TOASTS = {
  joined: () => 'Joined the jam',
  'became-host': () => "You're the host now",
  denied: () => 'Only the host can do that',
  'adding-off': () => 'The host turned off adding songs',
  'slow-down': () => 'Slow down a little',
  added: () => 'Added to the jam',
  next: () => 'Playing next in the jam',
  cap: ({ count }) => `You have ${count} ${count === 1 ? 'song' : 'songs'} waiting. Add another once one plays.`,
  'guest-added': ({ name, title }) => `${name} added “${title}”`,
  copied: () => 'Link copied',
  'copy-failed': () => "Couldn't copy the link. Copy it from the address bar.",
};

// Storage can be off (private windows, blocked cookies): the name just isn't remembered.
const saved = {
  get: () => { try { return localStorage.getItem(NAME_KEY) ?? ''; } catch { return ''; } },
  set: (name) => { try { localStorage.setItem(NAME_KEY, name); } catch { /* not remembered */ } },
};

let toastTimer;
function toast(key, details = {}) {
  const box = $('toast');
  box.textContent = TOASTS[key](details);
  box.classList.add('is-shown');
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => box.classList.remove('is-shown'), TOAST_MS);
}

function show(screen) {
  for (const id of ['invite', 'bad', 'room']) $(id).hidden = id !== screen;
  document.body.classList.toggle('in-room', screen === 'room');
}

/** The screen stays on while the jam plays: a phone that locks stops the video. */
class Awake {
  #lock = null;
  #busy = false;

  async keep(on) {
    if (this.#busy || on === !!this.#lock || document.hidden || !navigator.wakeLock) return;
    this.#busy = true;
    try {
      if (on) {
        this.#lock = await navigator.wakeLock.request('screen');
        this.#lock.addEventListener('release', () => { this.#lock = null; });
      } else {
        await this.#lock.release();
      }
    } catch {
      // Refused (low battery): the screen sleeps as usual.
    }
    this.#busy = false;
  }
}

function problem(code) {
  $('problem').textContent = CLOSED[code] ?? "Couldn't join the jam. Try again in a moment.";
  $('problem').hidden = false;
}

async function join(code) {
  const name = $('name').value.trim();
  saved.set(name);
  $('problem').hidden = true;
  $('listen').disabled = true;
  $('listen-label').textContent = 'Joining…';

  const awake = new Awake();
  const mount = document.createElement('div');
  $('video').replaceChildren(mount);
  let session;
  let view;
  let player;
  const left = (why) => {
    session?.leave();
    player?.destroy();
    awake.keep(false);
    $('video').replaceChildren();
    $('listen').disabled = false;
    $('listen-label').textContent = 'Listen here';
    show('invite');
    document.title = `Join jam ${code} · Aeri`;
    if (why) problem(why);
  };

  // The player has to be on the page and seen before YouTube sets it up.
  show('room');
  $('status').textContent = 'Connecting…';
  try {
    player = await Player.create(mount, (event, detail) => session?.playerEvent(event, detail));
  } catch {
    return left('youtube');
  }

  const relay = new Relay({
    server: relayAddress(location),
    code,
    name,
    on: (m) => (m.t === 'closed' ? left(m.code) : session.receive(m)),
  });
  session = new Session({
    relay,
    player,
    toast,
    changed: () => {
      view?.draw();
      awake.keep(['following', 'syncing', 'hosting'].includes(session.status));
    },
  });
  view = new View(session);
  controls(session, player, () => left());
  relay.connect();
}

/** The room's buttons. `onclick` and the like, so joining again replaces them. */
function controls(session, player, leave) {
  $('toggle').onclick = () => session.control({ k: 'toggle' });
  $('skip').onclick = () => session.control({ k: 'skip' });
  $('prev').onclick = () => session.control({ k: 'prev' });
  $('rejoin').onclick = () => session.rejoin();
  $('leave').onclick = leave;
  const allow = () => session.allow($('allow-control').checked, $('allow-add').checked);
  $('allow-add').onchange = allow;
  $('allow-control').onchange = allow;

  const volume = $('volume');
  const sound = () => {
    player.volume = Number(volume.value);
    volume.style.setProperty('--at', `${volume.value}%`);
  };
  let muted = false;
  const mute = (on) => {
    muted = on;
    player.muted = on;
    setIcon($('mute').firstElementChild, on ? 'volume-x' : 'volume-2');
    $('mute').setAttribute('aria-label', on ? 'Unmute' : 'Mute');
  };
  $('mute').onclick = () => mute(!muted);
  volume.oninput = () => {
    sound();
    if (muted) mute(false);
  };
  sound();
  mute(false);
  addSongs(session);
}

/** The field for links: a pasted one shows its song, to add or put next. */
function addSongs(session) {
  const field = $('add-link');
  const found = $('found');
  const hint = $('add-hint');
  let asking;
  let track = null;

  const say = (message, bad = false) => {
    hint.textContent = message;
    hint.classList.toggle('is-bad', bad);
    field.setAttribute('aria-invalid', String(bad));
  };
  const clear = () => {
    asking?.abort();
    track = null;
    found.hidden = true;
    say('');
  };
  const look = async () => {
    clear();
    const link = field.value.trim();
    if (!link) return;
    const id = videoId(link);
    if (!id) return say("That isn't a link to a song on YouTube or YouTube Music.", true);
    const mine = (asking = new AbortController());
    say('Looking it up…');
    try {
      const song = await lookUp(id, mine.signal);
      if (mine.signal.aborted) return;
      track = song;
      $('found-song').replaceChildren(...songLabel(song));
      found.hidden = false;
      say('');
    } catch {
      if (!mine.signal.aborted) say("Couldn't find that song. It may be private or removed.", true);
    }
  };
  const add = (next) => {
    if (!track || !session.add(track, next)) return;
    field.value = '';
    clear();
    field.focus();
  };

  field.value = '';
  clear();
  field.oninput = look;
  $('add').onsubmit = (e) => {
    e.preventDefault();
    add(false);
  };
  $('found-next').onclick = () => add(true);
}

/** The lists and the lyrics share one panel, as they do in the app. */
function tabs() {
  const all = [...document.querySelectorAll('[role="tab"]')];
  const pick = (tab) => {
    for (const t of all) {
      const on = t === tab;
      t.setAttribute('aria-selected', String(on));
      t.tabIndex = on ? 0 : -1;
      $(t.getAttribute('aria-controls')).hidden = !on;
    }
  };
  all.forEach((tab, i) => {
    tab.addEventListener('click', () => pick(tab));
    tab.addEventListener('keydown', (e) => {
      if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
      const to = all[(i + (e.key === 'ArrowRight' ? 1 : -1) + all.length) % all.length];
      pick(to);
      to.focus();
    });
  });
}

async function share(code) {
  const url = `https://aerimusic.app/jam/?c=${code}`;
  if (navigator.share && matchMedia('(pointer: coarse)').matches) {
    // Closing the share sheet rejects too: nothing to say then.
    return navigator.share({ title: 'Join the jam on Aeri', url }).catch(() => {});
  }
  try {
    await navigator.clipboard.writeText(url);
    toast('copied');
  } catch {
    toast('copy-failed');
  }
}

function start() {
  drawIcons(document);
  const code = normalizeCode(new URLSearchParams(location.search).get('c'));
  if (!code) return show('bad');

  document.title = `Join jam ${code} · Aeri`;
  $('code').setAttribute('aria-label', `Room code ${[...code].join(' ')}`);
  $('code').replaceChildren(...[...code].map((c) => Object.assign(document.createElement('li'), { textContent: c })));
  $('room-code').textContent = code;
  $('name').value = saved.get();
  $('share').onclick = () => share(code);
  $('join').onsubmit = (e) => {
    e.preventDefault();
    join(code);
  };
  tabs();
  show('invite');

  const app = `ytm-rs://jam/${code}`;
  $('open').href = app;
  const mobile = /Android|iPhone|iPad/i.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
  // Aeri is a desktop app: on a phone or tablet, this page is the way in.
  document.body.classList.toggle('is-mobile', mobile);
  // Elsewhere an unknown scheme only shows an error.
  if (/Windows/i.test(navigator.userAgent)) location.href = app;
}

start();
