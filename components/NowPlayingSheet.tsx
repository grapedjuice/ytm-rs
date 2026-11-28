'use client';

import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  ArrowDown,
  ArrowUp,
  ChevronDown,
  Clock,
  Heart,
  ListMusic,
  MicVocal,
  Minus,
  Palette,
  Pause,
  Play,
  Plus,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  SlidersHorizontal,
  Sparkles,
  Trash2,
  Video,
  Music,
} from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { findActiveLyricIndex, formatTimeSec } from '@/lib/lyrics-parser';
import { useApp } from '@/lib/store';
import { getAllThemes } from '@/lib/themes';
import type { LyricsResult } from '@/lib/types';
import { Artwork } from './Artwork';
import { KawarpBackground } from './KawarpBackground';

export function NowPlayingSheet() {
  const {
    nowPlayingOpen,
    setNowPlayingOpen,
    currentTrack,
    queue,
    isPlaying,
    positionSec,
    durationSec,
    shuffle,
    smartShuffle,
    repeat,
    videoMode,
    setVideoMode,
    abLoop,
    setAbLoopPoint,
    sleepTimerRemainingMin,
    setSleepTimer,
    togglePlay,
    nextTrack,
    prevTrack,
    seekTo,
    toggleShuffle,
    toggleSmartShuffle,
    cycleRepeat,
    isLiked,
    toggleLike,
    reorderQueue,
    removeFromQueue,
    playTrack,
    setEqOpen,
    library,
    setTrackLyricOffset,
    settings,
    updateSettings,
    ensureYouTubeIframe,
    getSpectrumBytes,
    tokens,
    t,
  } = useApp();

  const [rightTab, setRightTab] = useState<'lyrics' | 'queue'>('lyrics');
  const [mobileView, setMobileView] = useState<'player' | 'lyrics' | 'queue'>('player');
  const [lyrics, setLyrics] = useState<LyricsResult>({ provider: 'none', syncKind: 'none', lines: [] });
  const [loadingLyrics, setLoadingLyrics] = useState(false);
  const [themeDrawerOpen, setThemeDrawerOpen] = useState(false);
  const [toolsOpen, setToolsOpen] = useState(false);
  const [spectrumBars, setSpectrumBars] = useState<number[]>(Array(24).fill(18));

  const lyricContainerRef = useRef<HTMLDivElement>(null);
  const activeLineRef = useRef<HTMLButtonElement>(null);
  const allThemes = useMemo(() => getAllThemes(), []);

  // Ensure YouTube IFrame is mounted inside our dedicated container once
  useEffect(() => {
    ensureYouTubeIframe('ytm-iframe-host');
  }, [ensureYouTubeIframe, nowPlayingOpen]);

  // Fetch synced lyrics whenever track changes
  const trackId = currentTrack?.id;
  const trackTitle = currentTrack?.title;
  const trackArtist = currentTrack?.artist;
  const trackDuration = currentTrack?.durationSec;

  useEffect(() => {
    if (!trackId || !trackTitle) return;
    let active = true;
    const loadLyrics = async () => {
      setLoadingLyrics(true);
      try {
        const qs = new URLSearchParams({
          videoId: trackId,
          title: trackTitle,
          artist: trackArtist || '',
          duration: String(trackDuration || 0),
        });
        const res = await fetch(`/api/ytm/lyrics?${qs.toString()}`);
        const data = (await res.json()) as LyricsResult;
        if (active) setLyrics(data);
      } catch {
        if (active) setLyrics({ provider: 'none', syncKind: 'none', lines: [] });
      } finally {
        if (active) setLoadingLyrics(false);
      }
    };
    void loadLyrics();
    return () => {
      active = false;
    };
  }, [trackId, trackTitle, trackArtist, trackDuration]);

  const offsetMs = currentTrack ? library.lyricOffsetsMs[currentTrack.id] || 0 : 0;
  const activeLyricIdx = useMemo(
    () => findActiveLyricIndex(lyrics.lines, positionSec * 1000, offsetMs),
    [lyrics.lines, positionSec, offsetMs]
  );

  useEffect(() => {
    if (activeLineRef.current) {
      activeLineRef.current.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }
  }, [activeLyricIdx]);

  // Spectrum visualizer animation when Now Playing is open
  useEffect(() => {
    if (!nowPlayingOpen || !isPlaying) return;
    const bytes = new Uint8Array(32);
    const id = setInterval(() => {
      if (getSpectrumBytes(bytes)) {
        const next = Array.from({ length: 24 }, (_, i) => Math.max(12, Math.round((bytes[i] / 255) * 100)));
        setSpectrumBars(next);
      } else {
        const tNow = Date.now() / 180;
        const next = Array.from({ length: 24 }, (_, i) =>
          Math.round(22 + Math.abs(Math.sin(tNow + i * 0.45)) * 68)
        );
        setSpectrumBars(next);
      }
    }, 110);
    return () => clearInterval(id);
  }, [nowPlayingOpen, isPlaying, getSpectrumBytes]);

  const liked = currentTrack ? isLiked(currentTrack.id) : false;

  return (
    <>
      {/* Hidden/repositioned YouTube IFrame container so playback continues seamlessly even when sheet closes */}
      <div
        className={
          nowPlayingOpen && videoMode
            ? 'fixed left-1/2 top-24 -translate-x-1/2 lg:left-12 lg:translate-x-0 lg:top-24 z-[55] w-[min(86vw,380px)] lg:w-[420px] aspect-video rounded-xl overflow-hidden shadow-2xl border border-white/10'
            : 'fixed -left-[9999px] -top-[9999px] w-64 h-36 opacity-0 pointer-events-none'
        }
      >
        <div id="ytm-iframe-host" className="w-full h-full" />
      </div>

      <AnimatePresence>
        {nowPlayingOpen && currentTrack && (
          <motion.div
            initial={{ opacity: 0, y: 24 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: 24 }}
            transition={{ duration: 0.2 }}
            role="dialog"
            aria-modal="true"
            aria-label="Now playing"
            className="fixed inset-0 z-50 flex flex-col overflow-hidden"
            style={{ color: tokens.text }}
          >
            <KawarpBackground fullScreen />

            {/* Top bar */}
            <header className="relative z-10 flex items-center justify-between px-4 sm:px-8 pt-4 pb-2 pt-safe">
              <button
                type="button"
                onClick={() => setNowPlayingOpen(false)}
                aria-label="Close Now Playing"
                className="min-h-[44px] min-w-[44px] flex items-center justify-center rounded-full hover:bg-white/10 transition"
              >
                <ChevronDown className="h-6 w-6" />
              </button>

              {/* Mobile view switcher (Cover / Lyrics / Queue) */}
              <div
                className="flex lg:hidden items-center gap-1 rounded-full border p-1"
                style={{ borderColor: tokens.border, backgroundColor: 'rgba(0,0,0,0.25)' }}
              >
                {(['player', 'lyrics', 'queue'] as const).map((tab) => (
                  <button
                    key={tab}
                    type="button"
                    onClick={() => setMobileView(tab)}
                    className="rounded-full px-3 py-1.5 text-xs font-medium capitalize transition"
                    style={
                      mobileView === tab
                        ? { backgroundColor: tokens.text, color: tokens.isLight ? '#ffffff' : '#0c0a0e' }
                        : { color: tokens.textDim }
                    }
                  >
                    {tab === 'player' ? 'Player' : tab === 'lyrics' ? t.lyrics : t.upNext}
                  </button>
                ))}
              </div>

              <div className="flex items-center gap-1.5">
                {/* Song / Video toggle (exact ytm-rs feature!) */}
                {!currentTrack.isLocal && (
                  <div
                    className="hidden sm:flex items-center rounded-full border p-0.5"
                    style={{ borderColor: tokens.border, backgroundColor: 'rgba(0,0,0,0.25)' }}
                  >
                    <button
                      type="button"
                      onClick={() => setVideoMode(false)}
                      className="flex items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-medium transition"
                      style={!videoMode ? { backgroundColor: tokens.text, color: tokens.isLight ? '#fff' : '#000' } : undefined}
                    >
                      <Music className="h-3.5 w-3.5" />
                      <span>{t.songMode}</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => setVideoMode(true)}
                      className="flex items-center gap-1.5 rounded-full px-3 py-1.5 text-xs font-medium transition"
                      style={videoMode ? { backgroundColor: tokens.text, color: tokens.isLight ? '#fff' : '#000' } : undefined}
                    >
                      <Video className="h-3.5 w-3.5" />
                      <span>{t.videoMode}</span>
                    </button>
                  </div>
                )}

                <button
                  type="button"
                  onClick={() => setToolsOpen((o) => !o)}
                  aria-label="Playback tools (A-B repeat, sleep timer, speed)"
                  className="min-h-[44px] min-w-[44px] flex items-center justify-center rounded-full hover:bg-white/10"
                >
                  <Clock className="h-5 w-5" />
                </button>

                <button
                  type="button"
                  onClick={() => setEqOpen(true)}
                  aria-label={t.equalizer}
                  className="min-h-[44px] min-w-[44px] flex items-center justify-center rounded-full hover:bg-white/10"
                >
                  <SlidersHorizontal className="h-5 w-5" />
                </button>

                <button
                  type="button"
                  onClick={() => setThemeDrawerOpen((o) => !o)}
                  aria-label="Switch theme"
                  className="min-h-[44px] min-w-[44px] flex items-center justify-center rounded-full hover:bg-white/10"
                >
                  <Palette className="h-5 w-5" />
                </button>
              </div>
            </header>

            {/* Playback Tools Popover (A-B Repeat, Sleep Timer, Speed) */}
            {toolsOpen && (
              <div
                className="relative z-30 mx-auto w-[min(92vw,460px)] rounded-2xl border p-4 shadow-2xl space-y-3"
                style={{ backgroundColor: tokens.menu, borderColor: tokens.border }}
              >
                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold">A-B Repeat Loop</span>
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() => setAbLoopPoint('a')}
                      className="rounded border px-2.5 py-1 text-xs"
                      style={{ borderColor: tokens.border }}
                    >
                      Set A {abLoop.a !== null ? `(${formatTimeSec(abLoop.a)})` : ''}
                    </button>
                    <button
                      type="button"
                      onClick={() => setAbLoopPoint('b')}
                      className="rounded border px-2.5 py-1 text-xs"
                      style={{ borderColor: tokens.border }}
                    >
                      Set B {abLoop.b !== null ? `(${formatTimeSec(abLoop.b)})` : ''}
                    </button>
                    <button
                      type="button"
                      onClick={() => setAbLoopPoint('clear')}
                      className="rounded border px-2.5 py-1 text-xs"
                      style={{ borderColor: tokens.border }}
                    >
                      Clear
                    </button>
                  </div>
                </div>

                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold">
                    Sleep timer {sleepTimerRemainingMin ? `(${sleepTimerRemainingMin}m left)` : ''}
                  </span>
                  <div className="flex items-center gap-1.5">
                    {[15, 30, 60].map((m) => (
                      <button
                        key={m}
                        type="button"
                        onClick={() => setSleepTimer(m)}
                        className="rounded border px-2.5 py-1 text-xs"
                        style={{ borderColor: tokens.border }}
                      >
                        {m}m
                      </button>
                    ))}
                    {sleepTimerRemainingMin !== null && (
                      <button
                        type="button"
                        onClick={() => setSleepTimer(null)}
                        className="rounded border px-2.5 py-1 text-xs text-red-400"
                        style={{ borderColor: tokens.border }}
                      >
                        Off
                      </button>
                    )}
                  </div>
                </div>

                <div className="flex items-center justify-between">
                  <span className="text-xs font-semibold">Speed ({settings.playbackSpeed}x)</span>
                  <div className="flex items-center gap-1.5">
                    {[0.75, 1, 1.25, 1.5].map((spd) => (
                      <button
                        key={spd}
                        type="button"
                        onClick={() => updateSettings({ playbackSpeed: spd })}
                        className="rounded border px-2 py-1 text-xs font-mono"
                        style={{
                          borderColor: tokens.border,
                          backgroundColor: settings.playbackSpeed === spd ? tokens.accent : 'transparent',
                          color: settings.playbackSpeed === spd ? tokens.onAccent : tokens.text,
                        }}
                      >
                        {spd}x
                      </button>
                    ))}
                  </div>
                </div>
              </div>
            )}

            {/* Quick 30-Theme Switcher Strip */}
            {themeDrawerOpen && (
              <div
                className="relative z-30 mx-4 sm:mx-8 mt-2 rounded-2xl border p-3 shadow-2xl"
                style={{ backgroundColor: tokens.menu, borderColor: tokens.border }}
              >
                <div className="flex items-center justify-between mb-2 px-1">
                  <span className="text-xs font-semibold">Quick Theme Switcher (30 ytm-rs themes)</span>
                  <button
                    type="button"
                    onClick={() => setThemeDrawerOpen(false)}
                    className="text-xs underline"
                  >
                    Close
                  </button>
                </div>
                <div className="flex gap-2 overflow-x-auto pb-1">
                  {allThemes.map((th) => {
                    const active = settings.themeId === th.id;
                    return (
                      <button
                        key={th.id}
                        type="button"
                        onClick={() => updateSettings({ themeId: th.id })}
                        className="shrink-0 rounded-lg border px-3 py-1.5 text-xs font-medium whitespace-nowrap transition"
                        style={{
                          borderColor: active ? tokens.accent : tokens.border,
                          backgroundColor: active ? tokens.accent : 'rgba(255,255,255,0.05)',
                          color: active ? tokens.onAccent : tokens.text,
                        }}
                      >
                        {th.name}
                      </button>
                    );
                  })}
                </div>
              </div>
            )}

            {/* Main Split Body */}
            <div className="relative z-10 flex-1 min-h-0 grid grid-cols-1 lg:grid-cols-12 gap-6 px-5 sm:px-10 lg:px-14 py-4 overflow-hidden">
              {/* Left Column: Art / Video + Track Info + Controls */}
              <div
                className={`lg:col-span-5 flex flex-col justify-center items-center lg:items-start gap-5 ${
                  mobileView !== 'player' ? 'hidden lg:flex' : 'flex'
                }`}
              >
                {videoMode ? (
                  <div className="w-full max-w-[420px] aspect-video" />
                ) : (
                  <Artwork
                    src={currentTrack.thumbnail}
                    alt={currentTrack.title}
                    className="w-[min(72vw,340px)] lg:w-[min(36vw,390px)] aspect-square shadow-2xl"
                    radiusPx={tokens.coverRadius}
                    spin={tokens.isSpinningVinyl}
                    isPlaying={isPlaying}
                  />
                )}

                <div
                  className={`w-full max-w-[400px] flex items-center justify-between gap-3 ${
                    tokens.npTitleAlign === 'center' ? 'text-center' : 'text-left'
                  }`}
                >
                  <div className="min-w-0 flex-1">
                    <h2
                      className="truncate text-xl sm:text-2xl font-bold tracking-tight"
                      style={{ fontFamily: 'var(--ytm-font-display)' }}
                    >
                      {currentTrack.title}
                    </h2>
                    <p className="truncate text-sm mt-0.5" style={{ color: tokens.textDim }}>
                      {currentTrack.artist}
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => toggleLike(currentTrack)}
                    aria-label={liked ? `Unlike ${currentTrack.title}` : `Like ${currentTrack.title}`}
                    className="min-h-[44px] min-w-[44px] flex items-center justify-center rounded-full hover:bg-white/10 shrink-0"
                  >
                    <Heart
                      className="h-5 w-5"
                      style={{
                        color: liked ? tokens.accent : tokens.textDim,
                        fill: liked ? tokens.accent : 'none',
                      }}
                    />
                  </button>
                </div>

                {/* Progress Seekbar */}
                <div className="w-full max-w-[400px] space-y-1.5">
                  <input
                    type="range"
                    min={0}
                    max={Math.max(1, durationSec)}
                    value={Math.min(positionSec, durationSec || 1)}
                    onChange={(e) => seekTo(Number(e.target.value))}
                    aria-label="Track seekbar"
                    className="w-full h-1.5 cursor-pointer accent-[var(--ytm-accent)]"
                  />
                  <div
                    className="flex justify-between text-xs font-mono tabular-nums"
                    style={{ color: tokens.textDim }}
                  >
                    <span>{formatTimeSec(positionSec)}</span>
                    <span>{formatTimeSec(durationSec)}</span>
                  </div>
                </div>

                {/* Transport controls */}
                <div className="w-full max-w-[400px] flex items-center justify-between">
                  <button
                    type="button"
                    onClick={toggleShuffle}
                    aria-label="Shuffle"
                    className="min-h-[44px] min-w-[44px] flex items-center justify-center rounded-full hover:bg-white/10"
                    style={{ color: shuffle ? tokens.accent : tokens.textDim }}
                  >
                    <Shuffle className="h-5 w-5" />
                  </button>

                  <button
                    type="button"
                    onClick={prevTrack}
                    aria-label="Previous"
                    className="min-h-[48px] min-w-[48px] flex items-center justify-center rounded-full hover:bg-white/10"
                  >
                    <SkipBack className="h-6 w-6 fill-current" />
                  </button>

                  <button
                    type="button"
                    onClick={togglePlay}
                    aria-label={isPlaying ? 'Pause' : 'Play'}
                    className="h-16 w-16 flex items-center justify-center rounded-full shadow-xl transition hover:scale-105"
                    style={{
                      backgroundColor: tokens.isLight ? '#141218' : '#ffffff',
                      color: tokens.isLight ? '#ffffff' : '#0c0a0e',
                    }}
                  >
                    {isPlaying ? (
                      <Pause className="h-7 w-7 fill-current" />
                    ) : (
                      <Play className="h-7 w-7 fill-current ml-0.5" />
                    )}
                  </button>

                  <button
                    type="button"
                    onClick={nextTrack}
                    aria-label="Next"
                    className="min-h-[48px] min-w-[48px] flex items-center justify-center rounded-full hover:bg-white/10"
                  >
                    <SkipForward className="h-6 w-6 fill-current" />
                  </button>

                  <button
                    type="button"
                    onClick={cycleRepeat}
                    aria-label={`Repeat ${repeat}`}
                    className="min-h-[44px] min-w-[44px] flex items-center justify-center rounded-full hover:bg-white/10"
                    style={{ color: repeat !== 'off' ? tokens.accent : tokens.textDim }}
                  >
                    {repeat === 'one' ? <Repeat1 className="h-5 w-5" /> : <Repeat className="h-5 w-5" />}
                  </button>
                </div>
              </div>

              {/* Right Column: Karaoke Lyrics & Queue */}
              <div
                className={`lg:col-span-7 flex flex-col min-h-0 ${
                  mobileView === 'player' ? 'hidden lg:flex' : 'flex'
                }`}
              >
                {/* Desktop Lyrics / Up Next toggle bar */}
                <div className="hidden lg:flex items-center justify-between gap-4 pb-3">
                  <div className="flex items-center gap-2">
                    <button
                      type="button"
                      onClick={() => setRightTab('lyrics')}
                      className="flex items-center gap-2 rounded-lg px-3.5 py-1.5 text-xs font-semibold transition"
                      style={
                        rightTab === 'lyrics'
                          ? { backgroundColor: tokens.text, color: tokens.isLight ? '#fff' : '#000' }
                          : { color: tokens.textDim }
                      }
                    >
                      <MicVocal className="h-3.5 w-3.5" />
                      <span>{t.lyrics}</span>
                    </button>
                    <button
                      type="button"
                      onClick={() => setRightTab('queue')}
                      className="flex items-center gap-2 rounded-lg px-3.5 py-1.5 text-xs font-semibold transition"
                      style={
                        rightTab === 'queue'
                          ? { backgroundColor: tokens.text, color: tokens.isLight ? '#fff' : '#000' }
                          : { color: tokens.textDim }
                      }
                    >
                      <ListMusic className="h-3.5 w-3.5" />
                      <span>{t.upNext} ({queue.length})</span>
                    </button>
                  </div>

                  {/* Lyric timing offset stepper */}
                  {rightTab === 'lyrics' && lyrics.lines.length > 0 && (
                    <div className="flex items-center gap-1.5 text-xs" style={{ color: tokens.textDim }}>
                      <span>Sync:</span>
                      <button
                        type="button"
                        onClick={() => setTrackLyricOffset(currentTrack.id, offsetMs - 500)}
                        aria-label="Delay lyrics 500ms"
                        className="rounded border p-1 hover:bg-white/10"
                        style={{ borderColor: tokens.border }}
                      >
                        <Minus className="h-3 w-3" />
                      </button>
                      <span className="font-mono tabular-nums w-14 text-center">
                        {offsetMs >= 0 ? `+${(offsetMs / 1000).toFixed(1)}s` : `${(offsetMs / 1000).toFixed(1)}s`}
                      </span>
                      <button
                        type="button"
                        onClick={() => setTrackLyricOffset(currentTrack.id, offsetMs + 500)}
                        aria-label="Advance lyrics 500ms"
                        className="rounded border p-1 hover:bg-white/10"
                        style={{ borderColor: tokens.border }}
                      >
                        <Plus className="h-3 w-3" />
                      </button>
                      <span className="ml-2 text-[11px] opacity-70 uppercase">{lyrics.provider}</span>
                    </div>
                  )}
                </div>

                {/* Lyrics panel */}
                {(mobileView === 'lyrics' || (mobileView === 'player' && rightTab === 'lyrics')) && (
                  <div
                    ref={lyricContainerRef}
                    className="flex-1 overflow-y-auto pr-2 py-8 space-y-5 no-scrollbar"
                  >
                    {loadingLyrics ? (
                      <div className="space-y-4 animate-pulse pt-10">
                        {Array.from({ length: 7 }).map((_, i) => (
                          <div key={i} className="h-7 w-2/3 rounded bg-white/10" />
                        ))}
                      </div>
                    ) : lyrics.lines.length === 0 ? (
                      <div className="pt-16 text-center lg:text-left">
                        <p className="text-base font-medium" style={{ color: tokens.textDim }}>
                          {t.noLyrics}
                        </p>
                      </div>
                    ) : (
                      lyrics.lines.map((line, idx) => {
                        const isActive = idx === activeLyricIdx;
                        const isPast = idx < activeLyricIdx;
                        const posMs = positionSec * 1000 + offsetMs;

                        return (
                          <button
                            key={`${line.startMs}-${idx}`}
                            ref={isActive ? activeLineRef : undefined}
                            type="button"
                            onClick={() => seekTo(line.startMs / 1000)}
                            className={`block w-full text-left transition-all duration-200 ${
                              isActive
                                ? 'text-2xl sm:text-3xl font-bold opacity-100 scale-[1.01] origin-left'
                                : isPast
                                  ? 'text-xl sm:text-2xl font-semibold opacity-35 hover:opacity-70'
                                  : 'text-xl sm:text-2xl font-semibold opacity-45 hover:opacity-80'
                            }`}
                          >
                            {line.words && isActive ? (
                              <span className="inline-flex flex-wrap gap-x-1.5">
                                {line.words.map((w, wIdx) => {
                                  const wordLit = posMs >= w.startMs;
                                  return (
                                    <span
                                      key={wIdx}
                                      style={{
                                        color: wordLit ? '#ffffff' : 'rgba(255,255,255,0.42)',
                                        transition: 'color 120ms ease',
                                      }}
                                    >
                                      {w.text}
                                    </span>
                                  );
                                })}
                              </span>
                            ) : (
                              <span>{line.text}</span>
                            )}
                          </button>
                        );
                      })
                    )}
                  </div>
                )}

                {/* Queue panel */}
                {(mobileView === 'queue' || (mobileView === 'player' && rightTab === 'queue')) && (
                  <div className="flex-1 overflow-y-auto pr-1 space-y-2">
                    <div className="flex items-center justify-between pb-2">
                      <span className="text-xs font-semibold" style={{ color: tokens.textDim }}>
                        Playing from queue
                      </span>
                      <button
                        type="button"
                        onClick={toggleSmartShuffle}
                        className="flex items-center gap-1.5 rounded-full border px-3 py-1.5 text-xs font-medium transition"
                        style={{
                          borderColor: smartShuffle ? tokens.accent : tokens.border,
                          color: smartShuffle ? tokens.accent : tokens.text,
                        }}
                      >
                        <Sparkles className="h-3.5 w-3.5" />
                        <span>Smart shuffle</span>
                      </button>
                    </div>

                    {queue.map((qTrack, idx) => {
                      const isCur = qTrack.id === currentTrack.id;
                      return (
                        <div
                          key={`${qTrack.id}-${idx}`}
                          className="flex items-center gap-3 rounded-xl px-2.5 py-2 hover:bg-white/10"
                          style={isCur ? { backgroundColor: 'rgba(255,255,255,0.1)' } : undefined}
                        >
                          <button
                            type="button"
                            onClick={() => playTrack(qTrack)}
                            className="flex items-center gap-3 min-w-0 flex-1 text-left"
                          >
                            <Artwork src={qTrack.thumbnail} alt={qTrack.title} className="h-10 w-10 shrink-0" radiusPx={6} />
                            <div className="min-w-0 flex-1">
                              <div
                                className="truncate text-sm font-medium"
                                style={{ color: isCur ? tokens.accent : tokens.text }}
                              >
                                {qTrack.title}
                              </div>
                              <div className="truncate text-xs" style={{ color: tokens.textDim }}>
                                {qTrack.artist}
                              </div>
                            </div>
                          </button>

                          <button
                            type="button"
                            disabled={idx === 0}
                            onClick={() => reorderQueue(idx, idx - 1)}
                            aria-label={`Move ${qTrack.title} up in queue`}
                            className="min-h-[36px] min-w-[34px] flex items-center justify-center rounded hover:bg-white/10 disabled:opacity-25"
                          >
                            <ArrowUp className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            disabled={idx === queue.length - 1}
                            onClick={() => reorderQueue(idx, idx + 1)}
                            aria-label={`Move ${qTrack.title} down in queue`}
                            className="min-h-[36px] min-w-[34px] flex items-center justify-center rounded hover:bg-white/10 disabled:opacity-25"
                          >
                            <ArrowDown className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => removeFromQueue(idx)}
                            aria-label={`Remove ${qTrack.title} from queue`}
                            className="min-h-[36px] min-w-[34px] flex items-center justify-center rounded hover:bg-white/10 text-red-400"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        </div>
                      );
                    })}
                  </div>
                )}
              </div>
            </div>

            {/* Subtle bottom Audio Visualizer bar (exact ytm-rs Now playing visualizer!) */}
            <div
              aria-hidden="true"
              className="relative z-10 flex items-end justify-center gap-1 h-7 px-6 pb-2 opacity-40"
            >
              {spectrumBars.map((val, idx) => (
                <div
                  key={idx}
                  className="w-1.5 rounded-t-full transition-all duration-150"
                  style={{
                    height: `${isPlaying ? val : 12}%`,
                    backgroundColor: tokens.accent,
                  }}
                />
              ))}
            </div>
          </motion.div>
        )}
      </AnimatePresence>
    </>
  );
}
