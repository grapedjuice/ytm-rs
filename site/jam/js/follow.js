// A guest's playback: keeps the player on the host's song, at the host's moment.

/** Further than this from the host, a guest jumps to where the host is (as in the app). */
const MAX_DRIFT = 350;
/** Time for a seek to land before its result is judged. */
const SETTLE_MS = 1500;
/** Seeks that didn't get there (an ad, a slow connection) wait longer each time, up to this. */
const MAX_WAIT_MS = 20_000;
/** Readings that have to agree before a seek: one late reading isn't drift. */
const READINGS = 4;
/** A pause this close to the end is the song ending. */
const ENDING_MS = 1500;
/** How long a song may sit unstarted before it's taken for blocked autoplay. */
const BLOCKED_MS = 5000;
/** How long a song may load before we say it's stuck. */
const STUCK_MS = 12_000;

const median = (list) => [...list].sort((a, b) => a - b)[list.length >> 1];

/** Where the host is: `pos` ms at our time `at`, moving while `playing`. */
export const positionAt = (tick, now) => tick.pos + (tick.playing ? now - tick.at : 0);

export class Follower {
  /** `following`, `syncing`, `paused` (the room), `away` (only here), `blocked`, `stuck`, `failed` or `idle`. */
  status = 'idle';
  #player;
  #now;
  #tick = null;
  #away = false;
  #blocked = false;
  /** Since when the song has been loading without playing, and whether YouTube has begun to. */
  #waiting = null;
  #loading = false;
  #failed = false;
  #asked = -Infinity;
  #stopped = -Infinity;
  #drifts = [];
  #nextSeek = 0;
  #misses = 0;
  /** How long a song or a seek takes to get going here, so it's aimed that far ahead. */
  #lead = 400;
  #aimed = false;

  constructor(player, now = () => performance.now()) {
    this.#player = player;
    this.#now = now;
  }

  get tick() {
    return this.#tick;
  }

  /** The host's latest song and position; null when nothing's on. */
  follow(tick) {
    const moved = tick && this.#tick && tick.vid === this.#tick.vid
      && Math.abs(positionAt(tick, this.#now()) - positionAt(this.#tick, this.#now())) > MAX_DRIFT;
    if (tick?.vid !== this.#tick?.vid) this.#failed = false;
    this.#tick = tick;
    // The host went elsewhere in the song: no reason to wait out earlier tries.
    if (moved) this.#retry();
    this.step();
  }

  /** What the player reported. */
  playerState(state) {
    const wanted = this.#tick?.playing && !this.#away;
    if (state === 'buffering') this.#loading = true;
    if (state === 'playing') {
      this.#waiting = null;
      this.#blocked = false;
      if (this.#away) this.rejoin();
      else if (this.#tick && !this.#tick.playing) this.#pause();
    } else if (state === 'paused' && wanted && !this.#ending() && !this.#busy()) {
      // Paused here (a click on the video, a media key, the phone locking), not by the room.
      this.#away = true;
    }
    this.step();
  }

  blocked() {
    this.#blocked = true;
    this.step();
  }

  failed() {
    this.#failed = true;
    this.step();
  }

  /** Back to where the host is, from a tap: browsers only allow sound after one. */
  rejoin() {
    this.#away = false;
    this.#blocked = false;
    this.#retry();
    if (this.status === 'stuck') {
      this.#load();
    } else if (this.#tick?.playing && this.#player.vid === this.#tick.vid) {
      this.#seek();
      this.#player.play();
      this.#asked = this.#now();
    }
    this.step();
  }

  /** Called a few times a second, and after anything changed. */
  step() {
    this.status = this.#step();
    return this.status;
  }

  #step() {
    const tick = this.#tick;
    const player = this.#player;
    const now = this.#now();
    if (!tick?.vid) {
      if (player.vid) player.stop();
      return 'idle';
    }
    if (player.vid !== tick.vid) {
      this.#retry();
      if (tick.playing && !this.#away) {
        this.#load();
      } else {
        player.cue(tick.vid, positionAt(tick, now));
      }
    }
    if (this.#failed) return 'failed';
    if (this.#away) return tick.playing ? 'away' : 'paused';
    if (!tick.playing) {
      if (player.state === 'playing' || player.state === 'buffering') this.#pause();
      return 'paused';
    }
    if (this.#blocked) return 'blocked';
    if (player.state === 'paused' || player.state === 'cued') {
      if (now - this.#asked > SETTLE_MS) {
        // The room plays again: from where it is now.
        this.#seek();
        player.play();
        this.#asked = now;
      }
      return 'syncing';
    }
    if (player.state === 'unstarted' || player.state === 'buffering') {
      this.#waiting ??= now;
      if (now - this.#waiting > STUCK_MS) return 'stuck';
    }
    if (player.state === 'unstarted') {
      // Blocked autoplay never gets to loading; a slow or refused song goes back and forth.
      if (this.#loading || now - this.#asked < BLOCKED_MS) return 'syncing';
      this.#blocked = true;
      return 'blocked';
    }
    if (player.state === 'ended') return 'following';
    if (player.state !== 'playing') {
      // Loading: what was read before it says nothing about where the song goes on.
      this.#drifts = [];
      return 'syncing';
    }
    return this.#line(now);
  }

  /** Lines a playing song up with the host. */
  #line(now) {
    const player = this.#player;
    if (player.live) return 'following';
    this.#drifts.push(player.position - positionAt(this.#tick, now));
    if (this.#drifts.length > READINGS) this.#drifts.shift();
    if (this.#drifts.length < READINGS) return this.#misses ? 'syncing' : 'following';
    if (now < this.#nextSeek) return this.#misses ? 'syncing' : 'following';

    const drift = median(this.#drifts);
    if (this.#aimed) {
      // Landed off by this much: aim better next time. An ad is nowhere near, and teaches nothing.
      if (Math.abs(drift) < 3000) this.#lead = Math.min(Math.max(0, this.#lead - drift * 0.7), 4000);
      this.#aimed = false;
    }
    if (Math.abs(drift) <= MAX_DRIFT) {
      this.#misses = 0;
      return 'following';
    }
    // Past our song's end, the host is about to move on.
    const target = positionAt(this.#tick, now);
    if (player.duration && target + this.#lead >= player.duration) return 'following';
    this.#misses++;
    this.#seek();
    return 'syncing';
  }

  #load() {
    const now = this.#now();
    this.#player.load(this.#tick.vid, positionAt(this.#tick, now) + this.#lead);
    this.#asked = now;
    this.#waiting = null;
    this.#loading = false;
    this.#aim(now);
  }

  #seek() {
    const now = this.#now();
    this.#player.seek(positionAt(this.#tick, now) + this.#lead);
    this.#aim(now);
  }

  #pause() {
    this.#stopped = this.#now();
    this.#player.pause();
  }

  #aim(now) {
    this.#aimed = true;
    this.#drifts = [];
    this.#nextSeek = now + Math.min(SETTLE_MS * 2 ** Math.max(0, this.#misses - 1), MAX_WAIT_MS);
  }

  #retry() {
    this.#misses = 0;
    this.#nextSeek = 0;
    this.#drifts = [];
  }

  /** Just asked to load, play or pause: YouTube reports a pause of its own in between. */
  #busy() {
    return this.#now() - Math.max(this.#asked, this.#stopped) < SETTLE_MS;
  }

  #ending() {
    const { duration, position } = this.#player;
    return duration > 0 && duration - position < ENDING_MS;
  }
}
