// A room, joined: what it's playing, who's in it, and what this page may do there. Holds
// no page elements; `changed()` says there's something new to draw.

import { Follower, positionAt } from './follow.js?v=__V__';
import { atCap, Host } from './host.js?v=__V__';
import { cleanState, cleanTrack, isVideoId } from './protocol.js?v=__V__';

const STEP_MS = 250;
/** How long a song that can't play stays up before a host goes on to the next. */
const SKIP_FAILED_MS = 4000;

const emptyRoom = () => ({ queue: [], entries: [], index: 0, playing: false, play_now: false, guest_waiting: 5, control: false, queueOpen: true });

export class Session {
  room = emptyRoom();
  members = [];
  you = '';
  hostId = '';
  connection = 'connecting';
  #relay;
  #player;
  #follower;
  #host = null;
  #failed = null;
  #changed;
  #toast;
  #timer;

  /** `toast(key, details)` is for things that happen; `relay` still has to connect. */
  constructor({ relay, player, changed, toast }) {
    this.#relay = relay;
    this.#player = player;
    this.#changed = changed;
    this.#toast = toast;
    this.#follower = new Follower(player);
    this.#timer = setInterval(() => this.#step(), STEP_MS);
  }

  get hosting() {
    return this.#host !== null;
  }

  get current() {
    return this.room.queue[this.room.index] ?? null;
  }

  get canControl() {
    return this.hosting || this.room.control;
  }

  get canAdd() {
    return this.hosting || this.room.queueOpen;
  }

  get hostName() {
    return this.members.find((m) => m.id === this.hostId)?.name ?? '';
  }

  /** See `Follower.status`; a host is `hosting`, or `failed`, `paused` or `idle`. */
  get status() {
    if (!this.hosting) return this.#follower.status;
    if (!this.current) return 'idle';
    if (this.#failed === this.current.id) return 'failed';
    return this.room.playing ? 'hosting' : 'paused';
  }

  /** Where the song is, in ms: the room's position, also while nothing plays here. */
  get position() {
    const tick = this.#follower.tick;
    const pos = this.hosting ? this.#player.position : tick ? positionAt(tick, performance.now()) : 0;
    return this.duration ? Math.min(pos, this.duration) : pos;
  }

  get duration() {
    const song = this.current;
    return (song && this.#player.vid === song.id && this.#player.duration) || (song?.duration ?? 0) * 1000;
  }

  get live() {
    return this.#player.live;
  }

  // ------------------------------------------------------------- the relay

  receive(m) {
    switch (m.t) {
      case 'welcome':
        this.#welcome(m);
        break;
      case 'members':
        this.#people(m);
        break;
      case 'control':
        this.room.control = m.on === true;
        this.room.queueOpen = m.queue !== false;
        break;
      case 'state':
        if (!this.hosting) this.#state(m);
        break;
      case 'tick':
        if (!this.hosting) this.#tick(m);
        break;
      case 'req':
        this.#request(m);
        break;
      case 'reconnecting':
        this.connection = 'reconnecting';
        break;
      case 'notice':
        this.#toast(m.code === 'rate' ? 'slow-down' : 'denied');
        break;
    }
    this.#changed();
  }

  #welcome(m) {
    const again = this.connection === 'reconnecting';
    this.connection = 'open';
    this.you = m.you;
    this.room.control = m.control === true;
    this.room.queueOpen = m.queue !== false;
    // Someone else may have taken over while we were gone.
    this.#host = null;
    if (m.state) this.#state(m.state);
    if (m.tick) this.#tick(m.tick);
    this.#people(m);
    if (!again && !this.hosting) this.#toast('joined');
  }

  #people({ host, members }) {
    this.members = (Array.isArray(members) ? members : []).map((m) => ({ id: String(m.id), name: String(m.name) }));
    this.hostId = host;
    if (host === this.you && !this.hosting) this.#takeOver();
  }

  #state(raw) {
    const state = cleanState(raw);
    if (!state) return;
    const { vid, pos, ...rest } = state;
    Object.assign(this.room, rest);
    if (!state.queue.length || !vid) return this.#follower.follow(null);
    this.#follower.follow({ vid, pos, playing: state.playing, at: this.#when(raw.ts) });
  }

  #tick({ vid, pos, playing, ts }) {
    if (!isVideoId(vid) || !Number.isFinite(pos)) return;
    // A tick can name a song before its state arrives: wait for the state then.
    if (this.current?.id !== vid) {
      const i = this.room.queue.findIndex((t) => t.id === vid);
      if (i < 0) return;
      this.room.index = i;
    }
    this.room.playing = playing === true;
    this.#follower.follow({ vid, pos: Math.max(0, pos), playing: playing === true, at: this.#when(ts) });
  }

  /** When, on this page's own clock, the server stamped `ts`. */
  #when(ts) {
    return performance.now() - this.#relay.clock.age(ts);
  }

  #takeOver() {
    const tick = this.#follower.tick;
    const here = tick && this.#player.vid === tick.vid && this.#player.state === 'playing';
    this.#host = new Host({ room: this.room, player: this.#player, relay: this.#relay });
    this.#host.takeOver(tick, here ? this.#player.position : tick ? positionAt(tick, performance.now()) : 0);
    this.#toast('became-host');
  }

  #request(m) {
    if (!this.hosting) return;
    const cmd = m.cmd;
    if (cmd?.k === 'add' || cmd?.k === 'next') {
      const track = cleanTrack(cmd.track);
      if (!track) return;
      cmd.track = track;
      this.#toast('guest-added', { name: m.name, title: track.title });
    }
    this.#host.request(m, this.you);
  }

  // ------------------------------------------------------------ the player

  playerEvent(event, detail) {
    if (event === 'state') {
      if (this.hosting) this.#host.playerState(detail);
      else this.#follower.playerState(detail);
    } else if (event === 'blocked' && !this.hosting) {
      this.#follower.blocked();
    } else if (event === 'error') {
      this.#songFailed();
    }
    this.#changed();
  }

  #songFailed() {
    const song = this.current?.id;
    this.#failed = song;
    this.#follower.failed();
    if (!this.hosting) return;
    setTimeout(() => {
      if (this.hosting && this.#failed === song && this.current?.id === song) this.#host.skip();
    }, SKIP_FAILED_MS);
  }

  #step() {
    if (this.hosting) this.#host.step();
    else this.#follower.step();
    this.#changed();
  }

  // --------------------------------------------------------------- buttons

  /** From a tap: back to where the room is. */
  rejoin() {
    if (this.hosting) this.#host.toggle();
    else this.#follower.rejoin();
    this.#changed();
  }

  /** `toggle`, `skip`, `prev`, `seek` or `jump`. */
  control(cmd) {
    if (!this.canControl) return this.#toast('denied');
    this.#ask(cmd);
  }

  /** Adds `track`, or puts it `next`. Whether the room takes it. */
  add(track, next) {
    if (!this.canAdd) {
      this.#toast('adding-off');
      return false;
    }
    if (!this.hosting && atCap(this.room, this.you)) {
      this.#toast('cap', { count: this.room.guest_waiting });
      return false;
    }
    this.#ask({ k: next ? 'next' : 'add', track });
    this.#toast(next ? 'next' : 'added');
    return true;
  }

  allow(control, queueOpen) {
    this.#host?.allow(control, queueOpen);
  }

  leave() {
    clearInterval(this.#timer);
    this.#relay.leave();
  }

  #ask(cmd) {
    if (this.hosting) {
      const name = this.members.find((m) => m.id === this.you)?.name ?? null;
      this.#host.request({ from: this.you, name, cmd }, this.you);
    } else {
      this.#relay.request(cmd);
    }
    this.#changed();
  }
}
