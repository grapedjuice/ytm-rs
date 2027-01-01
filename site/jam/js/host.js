// Hosting. Nobody starts a jam here, but when the host leaves, the relay hands the room to
// whoever joined first, and that can be this page: the music has to go on.

import { wireState } from './protocol.js?v=__V__';

/** The position is sent again this often while playing, so guests can correct theirs. */
const TICK_EVERY = 15_000;
/** Further than this from where it should be, the position was moved. */
const JUMPED = 1500;
/** Previous starts the song over from here on, and goes back a song before. */
const RESTART_AFTER = 3000;

/** How many songs in `entries` after `index` `member` added. */
export const waiting = (entries, index, member) => entries.slice(index + 1).filter((e) => e?.owner === member).length;

/** Whether `member` has as many songs waiting as the host lets each guest have. */
export const atCap = (room, member) => Number.isFinite(room.guest_waiting) && waiting(room.entries, room.index, member) >= room.guest_waiting;

/**
 * Puts a song people asked for in the queue: right after the current one (`next`), or after
 * the others they added, ahead of the playlist's. Returns where it went.
 */
export function insert(room, track, entry, next) {
  let at = Math.min(room.index + 1, room.queue.length);
  while (!next && room.entries[at]) at++;
  room.queue.splice(at, 0, track);
  room.entries.splice(at, 0, entry);
  return at;
}

export class Host {
  #room;
  #player;
  #relay;
  #now;
  #sent = null;
  #starting = false;

  /** `room` is the state shared with the page, changed in place. */
  constructor({ room, player, relay, now = () => performance.now() }) {
    this.#room = room;
    this.#player = player;
    this.#relay = relay;
    this.#now = now;
  }

  /** Takes over from where the last host was. */
  takeOver(tick, pos) {
    const room = this.#room;
    room.playing = tick?.playing ?? false;
    const i = room.queue.findIndex((t) => t.id === tick?.vid);
    if (room.queue[room.index]?.id !== tick?.vid && i >= 0) room.index = i;
    // Behind a tap (blocked sound, a pause only here), the room waits rather than run on silent.
    if (room.playing && this.#player.state !== 'playing' && this.#player.state !== 'buffering') room.playing = false;
    this.#sendState(pos);
  }

  playerState(state) {
    const room = this.#room;
    if (state === 'ended') return this.skip();
    if (state === 'playing') {
      const was = room.playing;
      room.playing = true;
      if (!was) this.#sendState();
      else if (this.#starting) this.#sendTick();
      this.#starting = false;
    } else if (state === 'paused' && room.playing && !this.#ending()) {
      room.playing = false;
      this.#sendState();
    }
  }

  /** A guest's request, or one of ours (`from` is our own ID). */
  request({ from, name, cmd }, you) {
    const room = this.#room;
    switch (cmd?.k) {
      case 'add':
      case 'next': {
        const now = cmd.k === 'next' && cmd.now === true && room.play_now;
        if (from !== you && (!room.queueOpen || (!now && atCap(room, from)))) return;
        const idle = !room.queue.length || this.#player.state === 'ended';
        const at = insert(room, cmd.track, { id: crypto.randomUUID(), owner: from, by: name }, cmd.k === 'next');
        if (now || idle) this.#play(at);
        else this.#sendState();
        return;
      }
      case 'toggle':
        return this.toggle();
      case 'skip':
        return this.skip();
      case 'prev':
        return this.previous();
      case 'seek':
        if (Number.isFinite(cmd.pos)) this.seek(Math.max(0, cmd.pos));
        return;
      case 'jump':
        if (room.queue[cmd.index]) this.#play(cmd.index);
    }
  }

  toggle() {
    const room = this.#room;
    if (!room.queue.length) return;
    if (this.#player.state === 'ended') return this.#play(room.index);
    room.playing = !room.playing;
    if (room.playing) this.#player.play();
    else this.#player.pause();
    this.#sendState();
  }

  skip() {
    const room = this.#room;
    if (room.index + 1 < room.queue.length) return this.#play(room.index + 1);
    if (!room.playing) return;
    // The end of the queue: the next song someone adds starts right away.
    room.playing = false;
    this.#player.pause();
    this.#sendState();
  }

  previous() {
    const room = this.#room;
    if (!room.queue.length) return;
    if (this.#player.position > RESTART_AFTER || room.index === 0) return this.seek(0);
    this.#play(room.index - 1);
  }

  seek(pos) {
    if (this.#player.live) return;
    this.#player.seek(pos);
    this.#sendTick(pos);
  }

  /** What guests may do. */
  allow(control, queueOpen) {
    this.#relay.send({ t: 'control', on: control, queue: queueOpen });
  }

  /** Called a few times a second. */
  step() {
    const player = this.#player;
    if (!this.#sent || player.state !== 'playing' || player.live) return;
    const since = this.#now() - this.#sent.at;
    const expected = this.#sent.pos + (this.#sent.playing ? since : 0);
    if (since >= TICK_EVERY || (since > JUMPED && Math.abs(player.position - expected) > JUMPED)) this.#sendTick();
  }

  #play(index) {
    const room = this.#room;
    room.index = index;
    room.playing = true;
    this.#starting = true;
    this.#player.load(room.queue[index].id, 0);
    this.#sendState(0);
  }

  #sendState(pos = this.#player.position) {
    this.#sent = { pos, playing: this.#room.playing, at: this.#now() };
    this.#relay.send({ t: 'state', ...wireState(this.#room, pos) });
  }

  #sendTick(pos = this.#player.position) {
    const { queue, index, playing } = this.#room;
    if (!queue[index]) return;
    this.#sent = { pos, playing, at: this.#now() };
    this.#relay.send({ t: 'tick', vid: queue[index].id, pos: Math.round(pos), playing });
  }

  #ending() {
    const { duration, position } = this.#player;
    return duration > 0 && duration - position < JUMPED;
  }
}
