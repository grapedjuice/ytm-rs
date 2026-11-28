'use client';

import { computePreampDb, dbToLinearGain, EQ_FREQUENCIES } from './eq';
import type { EqualizerState, Track } from './types';

declare global {
  interface Window {
    YT?: {
      Player: new (
        elementId: string | HTMLElement,
        options: {
          height?: string | number;
          width?: string | number;
          videoId?: string;
          playerVars?: Record<string, string | number>;
          events?: {
            onReady?: (e: { target: YTPlayerInstance }) => void;
            onStateChange?: (e: { data: number; target: YTPlayerInstance }) => void;
            onError?: (e: { data: number }) => void;
          };
        }
      ) => YTPlayerInstance;
      PlayerState?: {
        ENDED: number;
        PLAYING: number;
        PAUSED: number;
        BUFFERING: number;
      };
    };
    onYouTubeIframeAPIReady?: () => void;
  }
}

export interface YTPlayerInstance {
  loadVideoById: (videoId: string, startSeconds?: number) => void;
  cueVideoById: (videoId: string, startSeconds?: number) => void;
  playVideo: () => void;
  pauseVideo: () => void;
  stopVideo: () => void;
  seekTo: (seconds: number, allowSeekAhead: boolean) => void;
  setVolume: (vol: number) => void;
  setPlaybackRate: (rate: number) => void;
  getCurrentTime: () => number;
  getDuration: () => number;
  getPlayerState: () => number;
  destroy: () => void;
}

/**
 * Hybrid Audio Engine:
 * - Plays local uploads, cached offline tracks, and direct InnerTube streams through an
 *   HTML5 <audio> element wired into a real 10-band Web Audio API BiquadFilter EQ + Limiter + Analyser.
 * - Falls back seamlessly to the YouTube IFrame Player API when direct stream URLs require auth
 *   or are unavailable, supporting both Song mode and Video mode in Now Playing.
 */
export class HybridAudioEngine {
  private audioEl: HTMLAudioElement | null = null;
  private audioCtx: AudioContext | null = null;
  private sourceNode: MediaElementAudioSourceNode | null = null;
  private filters: BiquadFilterNode[] = [];
  private preampNode: GainNode | null = null;
  private analyser: AnalyserNode | null = null;
  private objectUrl: string | null = null;

  private ytPlayer: YTPlayerInstance | null = null;
  private ytReady = false;
  private ytLoadingPromise: Promise<void> | null = null;
  private activeMode: 'html5' | 'iframe' = 'iframe';
  private pendingYtVideoId: string | null = null;
  private pendingAutoPlay = false;

  public onEnded?: () => void;
  public onPlayStateChange?: (playing: boolean) => void;
  public onTimeUpdate?: (currentSec: number, durationSec: number) => void;

  private pollTimer: ReturnType<typeof setInterval> | null = null;

  initHtml5() {
    if (typeof window === 'undefined' || this.audioEl) return;
    const el = document.createElement('audio');
    el.crossOrigin = 'anonymous';
    el.preload = 'auto';
    el.addEventListener('ended', () => {
      if (this.activeMode === 'html5') this.onEnded?.();
    });
    el.addEventListener('play', () => {
      if (this.activeMode === 'html5') this.onPlayStateChange?.(true);
    });
    el.addEventListener('pause', () => {
      if (this.activeMode === 'html5') this.onPlayStateChange?.(false);
    });
    el.addEventListener('timeupdate', () => {
      if (this.activeMode === 'html5') {
        this.onTimeUpdate?.(el.currentTime || 0, Number.isFinite(el.duration) ? el.duration : 0);
      }
    });
    this.audioEl = el;
  }

  private ensureWebAudioGraph() {
    if (!this.audioEl || this.audioCtx) return;
    try {
      const Ctx = window.AudioContext || (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
      if (!Ctx) return;
      const ctx = new Ctx();
      const source = ctx.createMediaElementSource(this.audioEl);
      const preamp = ctx.createGain();
      const limiter = ctx.createDynamicsCompressor();
      limiter.threshold.value = -1.5;
      limiter.knee.value = 6;
      limiter.ratio.value = 12;
      limiter.attack.value = 0.003;
      limiter.release.value = 0.12;

      const analyser = ctx.createAnalyser();
      analyser.fftSize = 64;

      const filters: BiquadFilterNode[] = EQ_FREQUENCIES.map((freq, idx) => {
        const f = ctx.createBiquadFilter();
        f.type = idx === 0 ? 'lowshelf' : idx === EQ_FREQUENCIES.length - 1 ? 'highshelf' : 'peaking';
        f.frequency.value = freq;
        f.Q.value = 1.4;
        f.gain.value = 0;
        return f;
      });

      let node: AudioNode = source;
      node.connect(preamp);
      node = preamp;
      for (const f of filters) {
        node.connect(f);
        node = f;
      }
      node.connect(limiter);
      limiter.connect(analyser);
      analyser.connect(ctx.destination);

      this.audioCtx = ctx;
      this.sourceNode = source;
      this.preampNode = preamp;
      this.filters = filters;
      this.analyser = analyser;
    } catch {
      // Web Audio setup optional
    }
  }

  ensureYouTubeIframe(containerId: string): Promise<void> {
    if (typeof window === 'undefined') return Promise.resolve();
    if (this.ytReady && this.ytPlayer) return Promise.resolve();
    if (this.ytLoadingPromise) return this.ytLoadingPromise;

    this.ytLoadingPromise = new Promise<void>((resolve) => {
      const mountPlayer = () => {
        const hostEl = document.getElementById(containerId);
        if (!hostEl || !window.YT?.Player) {
          resolve();
          return;
        }
        try {
          this.ytPlayer = new window.YT.Player(containerId, {
            width: '100%',
            height: '100%',
            playerVars: {
              autoplay: 0,
              controls: 0,
              disablekb: 1,
              fs: 0,
              modestbranding: 1,
              rel: 0,
              playsinline: 1,
              enablejsapi: 1,
            },
            events: {
              onReady: () => {
                this.ytReady = true;
                this.startTimePoll();
                if (this.pendingYtVideoId) {
                  if (this.pendingAutoPlay) {
                    this.ytPlayer?.loadVideoById(this.pendingYtVideoId, 0);
                  } else {
                    this.ytPlayer?.cueVideoById(this.pendingYtVideoId, 0);
                  }
                  this.pendingYtVideoId = null;
                }
                resolve();
              },
              onStateChange: (ev) => {
                if (this.activeMode !== 'iframe') return;
                if (ev.data === 1) this.onPlayStateChange?.(true);
                else if (ev.data === 2) this.onPlayStateChange?.(false);
                else if (ev.data === 0) this.onEnded?.();
              },
            },
          });
        } catch {
          resolve();
        }
      };

      if (window.YT?.Player) {
        mountPlayer();
        return;
      }

      const prevCb = window.onYouTubeIframeAPIReady;
      window.onYouTubeIframeAPIReady = () => {
        prevCb?.();
        mountPlayer();
      };

      if (!document.querySelector('script[src*="youtube.com/iframe_api"]')) {
        const tag = document.createElement('script');
        tag.src = 'https://www.youtube.com/iframe_api';
        tag.async = true;
        tag.onerror = () => resolve();
        document.head.appendChild(tag);
      }

      // Timeout safety so non-network tests never hang
      setTimeout(() => resolve(), 3500);
    });

    return this.ytLoadingPromise;
  }

  private startTimePoll() {
    if (this.pollTimer) clearInterval(this.pollTimer);
    this.pollTimer = setInterval(() => {
      if (this.activeMode === 'iframe' && this.ytPlayer && this.ytReady) {
        try {
          const cur = this.ytPlayer.getCurrentTime?.() || 0;
          const dur = this.ytPlayer.getDuration?.() || 0;
          this.onTimeUpdate?.(cur, dur);
        } catch {
          // ignore
        }
      }
    }, 250);
  }

  async loadTrack(options: {
    track: Track;
    blobUrl?: string;
    directUrl?: string;
    autoPlay: boolean;
    volume: number;
    playbackRate: number;
    preservePitch: boolean;
  }) {
    this.initHtml5();

    if (this.objectUrl && this.objectUrl !== options.blobUrl) {
      URL.revokeObjectURL(this.objectUrl);
      this.objectUrl = null;
    }

    const srcUrl = options.blobUrl || options.directUrl;
    if (srcUrl && this.audioEl) {
      this.activeMode = 'html5';
      try {
        this.ytPlayer?.pauseVideo();
      } catch {
        // ignore
      }
      if (options.blobUrl) this.objectUrl = options.blobUrl;
      this.ensureWebAudioGraph();
      if (this.audioCtx?.state === 'suspended') {
        await this.audioCtx.resume().catch(() => {});
      }
      this.audioEl.src = srcUrl;
      this.audioEl.volume = options.volume;
      this.audioEl.playbackRate = options.playbackRate;
      (this.audioEl as HTMLAudioElement & { preservesPitch?: boolean }).preservesPitch = options.preservePitch;
      if (options.autoPlay) {
        await this.audioEl.play().catch(() => {});
      }
      return;
    }

    // YouTube IFrame playback
    this.activeMode = 'iframe';
    this.audioEl?.pause();
    this.pendingAutoPlay = options.autoPlay;

    if (this.ytReady && this.ytPlayer) {
      try {
        this.ytPlayer.setVolume(Math.round(options.volume * 100));
        this.ytPlayer.setPlaybackRate(options.playbackRate);
        if (options.autoPlay) {
          this.ytPlayer.loadVideoById(options.track.id, 0);
        } else {
          this.ytPlayer.cueVideoById(options.track.id, 0);
        }
      } catch {
        // ignore
      }
    } else {
      this.pendingYtVideoId = options.track.id;
    }
  }

  async play() {
    if (this.activeMode === 'html5' && this.audioEl) {
      if (this.audioCtx?.state === 'suspended') {
        await this.audioCtx.resume().catch(() => {});
      }
      await this.audioEl.play().catch(() => {});
    } else if (this.ytReady && this.ytPlayer) {
      this.ytPlayer.playVideo();
    }
    this.onPlayStateChange?.(true);
  }

  pause() {
    if (this.activeMode === 'html5' && this.audioEl) {
      this.audioEl.pause();
    } else if (this.ytReady && this.ytPlayer) {
      this.ytPlayer.pauseVideo();
    }
    this.onPlayStateChange?.(false);
  }

  seekTo(seconds: number) {
    if (this.activeMode === 'html5' && this.audioEl) {
      this.audioEl.currentTime = Math.max(0, seconds);
    } else if (this.ytReady && this.ytPlayer) {
      this.ytPlayer.seekTo(Math.max(0, seconds), true);
    }
  }

  setVolume(vol: number) {
    const v = Math.max(0, Math.min(1, vol));
    if (this.audioEl) this.audioEl.volume = v;
    if (this.ytReady && this.ytPlayer) {
      try {
        this.ytPlayer.setVolume(Math.round(v * 100));
      } catch {
        // ignore
      }
    }
  }

  setPlaybackRate(rate: number, preservePitch: boolean) {
    if (this.audioEl) {
      this.audioEl.playbackRate = rate;
      (this.audioEl as HTMLAudioElement & { preservesPitch?: boolean }).preservesPitch = preservePitch;
    }
    if (this.ytReady && this.ytPlayer) {
      try {
        this.ytPlayer.setPlaybackRate(rate);
      } catch {
        // ignore
      }
    }
  }

  applyEqualizer(eq: EqualizerState) {
    if (!this.filters.length || !this.preampNode) return;
    if (!eq.enabled) {
      this.preampNode.gain.value = 1;
      for (const f of this.filters) f.gain.value = 0;
      return;
    }
    const preampDb = computePreampDb(eq.bands, eq.preventClipping);
    this.preampNode.gain.value = dbToLinearGain(preampDb);
    eq.bands.forEach((db, idx) => {
      if (this.filters[idx]) this.filters[idx].gain.value = db;
    });
  }

  getSpectrumBytes(target: Uint8Array<ArrayBuffer>): boolean {
    if (this.activeMode === 'html5' && this.analyser) {
      this.analyser.getByteFrequencyData(target);
      return true;
    }
    return false;
  }

  getMode() {
    return this.activeMode;
  }

  destroy() {
    if (this.pollTimer) clearInterval(this.pollTimer);
    if (this.objectUrl) URL.revokeObjectURL(this.objectUrl);
    try {
      this.ytPlayer?.destroy();
    } catch {
      // ignore
    }
  }
}
