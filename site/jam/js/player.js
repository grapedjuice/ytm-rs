// YouTube's embedded player. Its position arrives in steps a quarter of a second or so
// apart, so it's carried forward from the last step: a guest lines up closer than that.

const API = 'https://www.youtube.com/iframe_api';
const STATES = { '-1': 'unstarted', 0: 'ended', 1: 'playing', 2: 'paused', 3: 'buffering', 5: 'cued' };
/** What the embed can't play wherever it's asked to: the owner's choice, gone, or broken. */
const UNPLAYABLE = new Set([2, 5, 100, 101, 150]);

let api;
function loadApi() {
  api ??= new Promise((resolve, reject) => {
    window.onYouTubeIframeAPIReady = () => resolve(window.YT);
    const script = document.createElement('script');
    script.src = API;
    script.onerror = () => {
      api = undefined;
      script.remove();
      reject(new Error('YouTube could not be reached'));
    };
    document.head.append(script);
  });
  return api;
}

/** Carries a position that only updates in steps forward to now. */
export class Playhead {
  #pos = 0;
  #at = 0;

  read(pos, moving, now) {
    if (pos !== this.#pos || !moving) {
      this.#pos = pos;
      this.#at = now;
    }
    return pos + Math.min(now - this.#at, 1000);
  }
}

export class Player {
  state = 'unstarted';
  vid = null;
  #yt;
  #playhead = new Playhead();

  /** Puts a player in `mount`. `on(event, detail)` gets `state`, `blocked` and `error`. */
  static async create(mount, on) {
    const YT = await loadApi();
    const player = new Player();
    await new Promise((resolve) => {
      player.#yt = new YT.Player(mount, {
        width: '100%',
        height: '100%',
        playerVars: { autoplay: 1, controls: 0, disablekb: 1, fs: 0, playsinline: 1, rel: 0, origin: location.origin },
        events: {
          onReady: resolve,
          onStateChange: ({ data }) => {
            player.state = STATES[data] ?? 'unstarted';
            on('state', player.state);
          },
          onAutoplayBlocked: () => on('blocked'),
          onError: ({ data }) => on('error', UNPLAYABLE.has(data) ? 'unplayable' : 'failed'),
        },
      });
    });
    return player;
  }

  /** Plays `vid` from `pos` ms. */
  load(vid, pos) {
    this.vid = vid;
    this.#yt.loadVideoById({ videoId: vid, startSeconds: pos / 1000 });
  }

  /** Shows `vid` at `pos` ms without playing it. */
  cue(vid, pos) {
    this.vid = vid;
    this.#yt.cueVideoById({ videoId: vid, startSeconds: pos / 1000 });
  }

  play() {
    this.#yt.playVideo();
  }

  pause() {
    this.#yt.pauseVideo();
  }

  stop() {
    this.vid = null;
    this.#yt.stopVideo();
  }

  seek(pos) {
    this.#yt.seekTo(pos / 1000, true);
  }

  /** In ms. */
  get position() {
    return this.#playhead.read((this.#yt.getCurrentTime?.() ?? 0) * 1000, this.state === 'playing', performance.now());
  }

  /** In ms; 0 while unknown. */
  get duration() {
    return (this.#yt.getDuration?.() ?? 0) * 1000;
  }

  /** A broadcast: its position is where you are in it, not an offset to seek to. */
  get live() {
    return this.#yt.getVideoData?.()?.isLive === true;
  }

  get muted() {
    return this.#yt.isMuted?.() ?? false;
  }

  set muted(on) {
    if (on) this.#yt.mute();
    else this.#yt.unMute();
  }

  get volume() {
    return this.#yt.getVolume?.() ?? 100;
  }

  set volume(v) {
    this.#yt.setVolume(v);
  }

  destroy() {
    this.#yt.destroy();
  }
}
