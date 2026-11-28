'use client';

import React from 'react';
import {
  ChevronUp,
  Heart,
  Maximize2,
  Minimize2,
  Pause,
  Play,
  Repeat,
  Repeat1,
  Shuffle,
  SkipBack,
  SkipForward,
  SlidersHorizontal,
  Volume2,
  VolumeX,
} from 'lucide-react';
import { formatTimeSec } from '@/lib/lyrics-parser';
import { useApp } from '@/lib/store';
import { Artwork } from './Artwork';

export function PlayerBar() {
  const {
    currentTrack,
    isPlaying,
    positionSec,
    durationSec,
    volume,
    shuffle,
    repeat,
    togglePlay,
    nextTrack,
    prevTrack,
    seekTo,
    setVolume,
    toggleShuffle,
    cycleRepeat,
    isLiked,
    toggleLike,
    setNowPlayingOpen,
    setEqOpen,
    settings,
    updateSettings,
    tokens,
    t,
  } = useApp();

  if (!currentTrack) return null;

  const liked = isLiked(currentTrack.id);
  const pct = durationSec > 0 ? Math.min(100, (positionSec / durationSec) * 100) : 0;

  // Compact Floating Mini Player Mode (Ctrl+M, matching ytm-rs Mini player screenshot!)
  if (settings.miniPlayerMode) {
    return (
      <div
        className="fixed bottom-16 md:bottom-4 right-3 left-3 md:left-auto md:w-[360px] z-40 rounded-2xl border p-3 shadow-2xl backdrop-blur-xl transition-all"
        style={{
          backgroundColor: tokens.surface,
          borderColor: tokens.border,
          color: tokens.text,
        }}
      >
        <div className="flex items-center gap-3">
          <button
            type="button"
            onClick={() => setNowPlayingOpen(true)}
            aria-label={`Open Now Playing for ${currentTrack.title}`}
            className="shrink-0"
          >
            <Artwork
              src={currentTrack.thumbnail}
              alt={currentTrack.title}
              className="h-12 w-12"
              radiusPx={8}
            />
          </button>
          <button
            type="button"
            onClick={() => setNowPlayingOpen(true)}
            className="min-w-0 flex-1 text-left"
          >
            <div className="flex items-center gap-1.5 min-w-0">
              <span className="truncate text-sm font-semibold">{currentTrack.title}</span>
              {currentTrack.isExplicit && (
                <span className="rounded bg-white/20 px-1 text-[10px] font-bold">E</span>
              )}
            </div>
            <div className="truncate text-xs" style={{ color: tokens.textDim }}>
              {currentTrack.artist}
            </div>
          </button>

          <div className="flex items-center gap-0.5 shrink-0">
            <button
              type="button"
              onClick={() => toggleLike(currentTrack)}
              aria-label={liked ? `Unlike ${currentTrack.title}` : `Like ${currentTrack.title}`}
              className="min-h-[40px] min-w-[36px] flex items-center justify-center rounded-lg hover:bg-white/10"
            >
              <Heart
                className="h-4 w-4"
                style={{ color: liked ? tokens.accent : tokens.textDim, fill: liked ? tokens.accent : 'none' }}
              />
            </button>
            <button
              type="button"
              onClick={prevTrack}
              aria-label="Previous track"
              className="min-h-[40px] min-w-[36px] flex items-center justify-center rounded-lg hover:bg-white/10"
            >
              <SkipBack className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={togglePlay}
              aria-label={isPlaying ? 'Pause' : 'Play'}
              className="h-9 w-9 flex items-center justify-center rounded-full shadow transition hover:scale-105"
              style={{
                backgroundColor: tokens.isLight ? '#141218' : '#ffffff',
                color: tokens.isLight ? '#ffffff' : '#0c0a0e',
              }}
            >
              {isPlaying ? <Pause className="h-4 w-4 fill-current" /> : <Play className="h-4 w-4 fill-current ml-0.5" />}
            </button>
            <button
              type="button"
              onClick={nextTrack}
              aria-label="Next track"
              className="min-h-[40px] min-w-[36px] flex items-center justify-center rounded-lg hover:bg-white/10"
            >
              <SkipForward className="h-4 w-4" />
            </button>
            <button
              type="button"
              onClick={() => updateSettings({ miniPlayerMode: false })}
              aria-label="Restore full player bar"
              className="min-h-[40px] min-w-[34px] flex items-center justify-center rounded-lg hover:bg-white/10"
            >
              <Maximize2 className="h-3.5 w-3.5" style={{ color: tokens.textDim }} />
            </button>
          </div>
        </div>
        <div className="mt-2 h-1 w-full rounded-full bg-white/10 overflow-hidden">
          <div className="h-full transition-all" style={{ width: `${pct}%`, backgroundColor: tokens.accent }} />
        </div>
      </div>
    );
  }

  return (
    <>
      {/* Mobile Android compact player bar above bottom nav (<= 56px) */}
      <div
        className="md:hidden fixed bottom-14 left-2 right-2 z-30 rounded-xl border backdrop-blur-xl shadow-xl overflow-hidden"
        style={{
          backgroundColor: tokens.surface,
          borderColor: tokens.border,
          color: tokens.text,
        }}
      >
        <div className="flex items-center gap-2.5 px-2.5 py-1.5">
          <button
            type="button"
            onClick={() => setNowPlayingOpen(true)}
            aria-label={`Expand Now Playing for ${currentTrack.title}`}
            className="flex items-center gap-2.5 min-w-0 flex-1 text-left min-h-[44px]"
          >
            <Artwork
              src={currentTrack.thumbnail}
              alt={currentTrack.title}
              className="h-10 w-10 shrink-0"
              radiusPx={6}
            />
            <div className="min-w-0 flex-1">
              <div className="truncate text-xs font-semibold">{currentTrack.title}</div>
              <div className="truncate text-[11px]" style={{ color: tokens.textDim }}>
                {currentTrack.artist}
              </div>
            </div>
          </button>

          <button
            type="button"
            onClick={() => toggleLike(currentTrack)}
            aria-label={liked ? `Unlike ${currentTrack.title}` : `Like ${currentTrack.title}`}
            className="min-h-[44px] min-w-[40px] flex items-center justify-center"
          >
            <Heart
              className="h-4 w-4"
              style={{ color: liked ? tokens.accent : tokens.textDim, fill: liked ? tokens.accent : 'none' }}
            />
          </button>

          <button
            type="button"
            onClick={togglePlay}
            aria-label={isPlaying ? 'Pause' : 'Play'}
            className="min-h-[44px] min-w-[44px] flex items-center justify-center rounded-full"
          >
            {isPlaying ? <Pause className="h-5 w-5 fill-current" /> : <Play className="h-5 w-5 fill-current ml-0.5" />}
          </button>

          <button
            type="button"
            onClick={nextTrack}
            aria-label="Next track"
            className="min-h-[44px] min-w-[40px] flex items-center justify-center"
          >
            <SkipForward className="h-4 w-4" />
          </button>
        </div>
        <div className="h-[2px] w-full bg-white/10">
          <div className="h-full" style={{ width: `${pct}%`, backgroundColor: tokens.accent }} />
        </div>
      </div>

      {/* Desktop floating ytm-rs bottom chrome player bar */}
      <footer
        aria-label="Playback controls"
        className="hidden md:flex fixed bottom-3 left-3 right-3 z-30 items-center gap-4 border px-4 backdrop-blur-xl shadow-2xl"
        style={{
          height: '80px',
          borderRadius: `${tokens.barRadius}px`,
          backgroundColor: tokens.surface,
          borderColor: tokens.border,
          color: tokens.text,
        }}
      >
        {/* Left: Track info */}
        <div className="flex items-center gap-3 min-w-0 w-[28%]">
          <button
            type="button"
            onClick={() => setNowPlayingOpen(true)}
            aria-label={`Open Now Playing for ${currentTrack.title}`}
            className="group relative shrink-0"
          >
            <Artwork
              src={currentTrack.thumbnail}
              alt={currentTrack.title}
              className="h-13 w-13"
              radiusPx={tokens.coverRadius > 100 ? 9999 : 8}
              spin={tokens.isSpinningVinyl}
              isPlaying={isPlaying}
            />
          </button>

          <button
            type="button"
            onClick={() => setNowPlayingOpen(true)}
            className="min-w-0 flex-1 text-left"
          >
            <div className="flex items-center gap-1.5 min-w-0">
              <span className="truncate text-sm font-semibold hover:underline">
                {currentTrack.title}
              </span>
              {currentTrack.isExplicit && (
                <span className="rounded bg-white/15 px-1 text-[10px] font-bold shrink-0">E</span>
              )}
            </div>
            <div className="truncate text-xs mt-0.5" style={{ color: tokens.textDim }}>
              {currentTrack.artist}
            </div>
          </button>

          <button
            type="button"
            onClick={() => toggleLike(currentTrack)}
            aria-label={liked ? `Unlike ${currentTrack.title}` : `Like ${currentTrack.title}`}
            className="min-h-[40px] min-w-[40px] flex items-center justify-center rounded-lg hover:bg-white/10 shrink-0"
          >
            <Heart
              className="h-4 w-4"
              style={{ color: liked ? tokens.accent : tokens.textDim, fill: liked ? tokens.accent : 'none' }}
            />
          </button>
        </div>

        {/* Center: Controls + Seekbar */}
        <div className="flex-1 flex flex-col items-center justify-center gap-1.5 max-w-2xl mx-auto">
          <div className="flex items-center gap-2">
            <button
              type="button"
              onClick={toggleShuffle}
              aria-label="Toggle shuffle"
              aria-pressed={shuffle}
              className="min-h-[36px] min-w-[36px] flex items-center justify-center rounded-lg hover:bg-white/10"
              style={{ color: shuffle ? tokens.accent : tokens.textDim }}
            >
              <Shuffle className="h-4 w-4" />
            </button>

            <button
              type="button"
              onClick={prevTrack}
              aria-label="Previous track"
              className="min-h-[36px] min-w-[36px] flex items-center justify-center rounded-lg hover:bg-white/10"
            >
              <SkipBack className="h-4 w-4 fill-current" />
            </button>

            <button
              type="button"
              onClick={togglePlay}
              aria-label={isPlaying ? 'Pause' : 'Play'}
              className="h-10 w-10 flex items-center justify-center rounded-full shadow-md transition hover:scale-105"
              style={{
                backgroundColor: tokens.isLight ? '#141218' : '#ffffff',
                color: tokens.isLight ? '#ffffff' : '#0c0a0e',
              }}
            >
              {isPlaying ? (
                <Pause className="h-4 w-4 fill-current" />
              ) : (
                <Play className="h-4 w-4 fill-current ml-0.5" />
              )}
            </button>

            <button
              type="button"
              onClick={nextTrack}
              aria-label="Next track"
              className="min-h-[36px] min-w-[36px] flex items-center justify-center rounded-lg hover:bg-white/10"
            >
              <SkipForward className="h-4 w-4 fill-current" />
            </button>

            <button
              type="button"
              onClick={cycleRepeat}
              aria-label={`Repeat mode: ${repeat}`}
              className="min-h-[36px] min-w-[36px] flex items-center justify-center rounded-lg hover:bg-white/10"
              style={{ color: repeat !== 'off' ? tokens.accent : tokens.textDim }}
            >
              {repeat === 'one' ? <Repeat1 className="h-4 w-4" /> : <Repeat className="h-4 w-4" />}
            </button>
          </div>

          <div className="flex w-full items-center gap-2.5">
            <span
              className="text-[11px] font-mono tabular-nums w-10 text-right"
              style={{ color: tokens.textDim }}
            >
              {formatTimeSec(positionSec)}
            </span>
            <input
              type="range"
              min={0}
              max={Math.max(1, durationSec)}
              value={Math.min(positionSec, durationSec || 1)}
              onChange={(e) => seekTo(Number(e.target.value))}
              aria-label="Seek playback position"
              className="flex-1 h-1.5 cursor-pointer accent-[var(--ytm-accent)]"
            />
            <span className="text-[11px] font-mono tabular-nums w-10" style={{ color: tokens.textDim }}>
              {formatTimeSec(durationSec)}
            </span>
          </div>
        </div>

        {/* Right: Volume + EQ + Mini Player + Expand */}
        <div className="flex items-center justify-end gap-1 w-[28%]">
          <button
            type="button"
            onClick={() => setVolume(volume > 0 ? 0 : 0.85)}
            aria-label={volume === 0 ? 'Unmute' : 'Mute'}
            className="min-h-[38px] min-w-[38px] flex items-center justify-center rounded-lg hover:bg-white/10"
          >
            {volume === 0 ? (
              <VolumeX className="h-4 w-4" style={{ color: tokens.textDim }} />
            ) : (
              <Volume2 className="h-4 w-4" style={{ color: tokens.textDim }} />
            )}
          </button>
          <input
            type="range"
            min={0}
            max={1}
            step={0.02}
            value={volume}
            onChange={(e) => setVolume(Number(e.target.value))}
            aria-label="Volume"
            className="w-20 h-1.5 cursor-pointer accent-[var(--ytm-accent)] mr-1"
          />

          <button
            type="button"
            onClick={() => setEqOpen(true)}
            aria-label={t.equalizer}
            title={t.equalizer}
            className="min-h-[38px] min-w-[38px] flex items-center justify-center rounded-lg hover:bg-white/10"
          >
            <SlidersHorizontal className="h-4 w-4" style={{ color: tokens.textDim }} />
          </button>

          <button
            type="button"
            onClick={() => updateSettings({ miniPlayerMode: true })}
            aria-label={t.miniPlayer}
            title={t.miniPlayer}
            className="min-h-[38px] min-w-[38px] flex items-center justify-center rounded-lg hover:bg-white/10"
          >
            <Minimize2 className="h-4 w-4" style={{ color: tokens.textDim }} />
          </button>

          <button
            type="button"
            onClick={() => setNowPlayingOpen(true)}
            aria-label="Open Now Playing and Lyrics"
            className="min-h-[38px] min-w-[38px] flex items-center justify-center rounded-lg hover:bg-white/10"
          >
            <ChevronUp className="h-5 w-5" />
          </button>
        </div>
      </footer>
    </>
  );
}
