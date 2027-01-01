// The connection to the relay: joining, staying connected, and the server's clock.

const SERVER = 'wss://jam.aerimusic.app';
const KEEPALIVE_MS = 25_000;
const SILENT_MS = 60_000;
const CLOCK_PINGS = 5;
const MAX_RETRIES = 6;
const STEADY_MS = 120_000;

/** Errors the room goes on after; any other one means we weren't let in. */
const KEEPS_OPEN = new Set(['denied', 'rate']);

/** The relay's address. Only a page served locally may name another one (`?relay=`). */
export function relayAddress(location) {
  const local = ['localhost', '127.0.0.1'].includes(location.hostname);
  return (local && new URLSearchParams(location.search).get('relay')) || SERVER;
}

/** Server clock minus ours: the quickest round trip is the closest to the truth. */
export class Clock {
  offset = 0;
  #best = Infinity;

  /** A first guess, until the pings answer. */
  guess(serverNow, now = Date.now()) {
    this.offset = serverNow - now;
    this.#best = Infinity;
  }

  pong(sent, server, now = Date.now()) {
    const trip = now - sent;
    if (trip < 0 || trip >= this.#best) return;
    this.#best = trip;
    this.offset = server - (sent + trip / 2);
  }

  /** How long ago (ms) the server stamped something `ts`. */
  age(ts, now = Date.now()) {
    return Math.min(Math.max(0, now + this.offset - ts), 60_000);
  }
}

/**
 * Joins room `code` and calls `on(message)` for each message, with `t` as the relay names
 * it, and these of its own: `reconnecting`, `notice` (a request turned down) and `closed`
 * (gone for good; `code` says why).
 */
export class Relay {
  clock = new Clock();
  #ws = null;
  #timers = [];
  #retries = 0;
  #done = false;

  constructor({ server, code, name, on }) {
    Object.assign(this, { server, code, name, on });
  }

  connect() {
    const url = `${this.server}/jam/${this.code}?${new URLSearchParams({ create: '0', name: this.name, v: '1' })}`;
    const ws = new WebSocket(url);
    const opened = Date.now();
    let heard = opened;
    this.#ws = ws;

    ws.onopen = () => {
      heard = Date.now();
      this.#timers.push(setInterval(() => {
        if (Date.now() - heard > SILENT_MS) return this.#dropped(ws, opened);
        ws.send('ping');
      }, KEEPALIVE_MS));
    };
    ws.onmessage = ({ data }) => {
      heard = Date.now();
      if (data === 'pong') return;
      let m;
      try {
        m = JSON.parse(data);
      } catch {
        return;
      }
      if (m && this.#ws === ws) this.#message(m);
    };
    ws.onclose = () => this.#dropped(ws, opened);
  }

  send(message) {
    if (this.#ws?.readyState === WebSocket.OPEN) this.#ws.send(JSON.stringify(message));
  }

  request(cmd) {
    this.send({ t: 'req', cmd });
  }

  leave() {
    this.send({ t: 'bye' });
    this.#finish();
  }

  #message(m) {
    switch (m.t) {
      case 'welcome':
        this.clock.guess(m.now);
        this.#syncClock();
        break;
      case 'pong':
        this.clock.pong(m.c, m.s);
        return;
      case 'error':
        if (KEEPS_OPEN.has(m.code)) return this.on({ t: 'notice', code: m.code });
        this.#finish();
        return this.on({ t: 'closed', code: m.code });
      case 'ended':
        this.#finish();
        return this.on({ t: 'closed', code: 'ended' });
    }
    this.on(m);
  }

  #syncClock() {
    for (let i = 0; i < CLOCK_PINGS; i++) {
      this.#timers.push(setTimeout(() => this.send({ t: 'ping', c: Date.now() }), i * 200));
    }
  }

  #dropped(ws, opened) {
    if (this.#done || this.#ws !== ws) return;
    this.#clear();
    // Drops spread over a long jam shouldn't add up to giving up.
    if (Date.now() - opened > STEADY_MS) this.#retries = 0;
    if (++this.#retries > MAX_RETRIES) {
      this.#finish();
      return this.on({ t: 'closed', code: 'lost' });
    }
    this.on({ t: 'reconnecting' });
    this.#timers.push(setTimeout(() => this.connect(), 2000 * this.#retries));
  }

  #clear() {
    this.#timers.forEach(clearTimeout);
    this.#timers = [];
    const ws = this.#ws;
    this.#ws = null;
    ws?.close();
  }

  #finish() {
    this.#done = true;
    this.#clear();
  }
}
