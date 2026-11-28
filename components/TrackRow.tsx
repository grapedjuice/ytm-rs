'use client';

import React, { useState } from 'react';
import {
  Check,
  Download,
  Heart,
  ListPlus,
  MoreVertical,
  Pause,
  Play,
  Plus,
} from 'lucide-react';
import { useApp } from '@/lib/store';
import type { Track } from '@/lib/types';
import { Artwork } from './Artwork';

interface TrackRowProps {
  track: Track;
  queueContext?: Track[];
  compact?: boolean;
  index?: number;
  rightActions?: React.ReactNode;
}

export function TrackRow({
  track,
  queueContext,
  compact = false,
  index,
  rightActions,
}: TrackRowProps) {
  const {
    currentTrack,
    isPlaying,
    playTrack,
    togglePlay,
    isLiked,
    toggleLike,
    addToQueue,
    library,
    addTrackToPlaylist,
    downloadTrackOffline,
    tokens,
  } = useApp();

  const [menuOpen, setMenuOpen] = useState(false);

  const isCurrent = currentTrack?.id === track.id;
  const liked = isLiked(track.id);
  const isDownloaded = library.downloadedIds.includes(track.id) || track.isDownloaded;

  const handleRowPlay = () => {
    if (isCurrent) {
      togglePlay();
    } else {
      playTrack(track, queueContext);
    }
  };

  return (
    <div
      className="group relative flex items-center gap-3 rounded-lg px-2 py-1.5 transition-colors hover:bg-white/[0.06]"
      style={
        isCurrent
          ? { backgroundColor: tokens.isLight ? 'rgba(0,0,0,0.06)' : 'rgba(255,255,255,0.09)' }
          : undefined
      }
    >
      {typeof index === 'number' && (
        <span
          className="w-6 text-right text-xs font-mono tabular-nums shrink-0"
          style={{ color: isCurrent ? tokens.accent : tokens.textFaint }}
        >
          {index + 1}
        </span>
      )}

      <button
        type="button"
        onClick={handleRowPlay}
        aria-label={isCurrent && isPlaying ? `Pause ${track.title}` : `Play ${track.title}`}
        className="relative shrink-0 min-h-[44px] min-w-[44px] flex items-center justify-center rounded-md overflow-hidden"
      >
        <Artwork
          src={track.thumbnail}
          alt={track.title}
          className={compact ? 'h-11 w-11' : 'h-12 w-12'}
          radiusPx={5}
        />
        <span
          className={`absolute inset-0 flex items-center justify-center bg-black/50 transition-opacity ${
            isCurrent ? 'opacity-100' : 'opacity-0 group-hover:opacity-100 group-focus-within:opacity-100'
          }`}
        >
          {isCurrent && isPlaying ? (
            <Pause className="h-4 w-4 text-white fill-white" />
          ) : (
            <Play className="h-4 w-4 text-white fill-white ml-0.5" />
          )}
        </span>
      </button>

      <button
        type="button"
        onClick={handleRowPlay}
        className="min-w-0 flex-1 text-left py-1"
      >
        <div className="flex items-center gap-1.5 min-w-0">
          <span
            className="truncate text-sm font-medium"
            style={{ color: isCurrent ? tokens.accent : tokens.text }}
          >
            {track.title}
          </span>
          {track.isExplicit && (
            <span
              className="inline-flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] text-[10px] font-bold leading-none"
              style={{
                backgroundColor: tokens.isLight ? 'rgba(0,0,0,0.12)' : 'rgba(255,255,255,0.16)',
                color: tokens.textDim,
              }}
              title="Explicit"
            >
              E
            </span>
          )}
          {isDownloaded && (
            <Check
              className="h-3.5 w-3.5 shrink-0"
              style={{ color: tokens.accent }}
              aria-label="Downloaded offline"
            />
          )}
        </div>
        <div
          className="flex items-center gap-1.5 truncate text-xs mt-0.5"
          style={{ color: tokens.textDim }}
        >
          <span className="truncate">{track.artist}</span>
          {!compact && track.album && (
            <>
              <span aria-hidden="true">·</span>
              <span className="truncate">{track.album}</span>
            </>
          )}
          {track.playsText && (
            <>
              <span aria-hidden="true">·</span>
              <span className="shrink-0">{track.playsText}</span>
            </>
          )}
        </div>
      </button>

      {!compact && track.durationText && (
        <span
          className="hidden sm:inline-block text-xs font-mono tabular-nums shrink-0 mr-1"
          style={{ color: tokens.textFaint }}
        >
          {track.durationText}
        </span>
      )}

      {rightActions}

      <div className="relative flex items-center shrink-0">
        {!compact && (
          <button
            type="button"
            onClick={() => toggleLike(track)}
            aria-label={liked ? `Unlike ${track.title}` : `Like ${track.title}`}
            className="min-h-[44px] min-w-[44px] flex items-center justify-center rounded-lg hover:bg-white/10 transition-colors"
          >
            <Heart
              className="h-4 w-4"
              style={{
                color: liked ? tokens.accent : tokens.textDim,
                fill: liked ? tokens.accent : 'none',
              }}
            />
          </button>
        )}

        <button
          type="button"
          onClick={() => setMenuOpen((o) => !o)}
          aria-label={`More actions for ${track.title}`}
          aria-expanded={menuOpen}
          className="min-h-[44px] min-w-[44px] flex items-center justify-center rounded-lg hover:bg-white/10 transition-colors"
        >
          <MoreVertical className="h-4 w-4" style={{ color: tokens.textDim }} />
        </button>

        {menuOpen && (
          <div
            className="absolute right-0 top-11 z-40 w-52 rounded-xl border p-1.5 shadow-2xl"
            style={{ backgroundColor: tokens.menu, borderColor: tokens.border, color: tokens.text }}
          >
            <button
              type="button"
              onClick={() => {
                addToQueue(track, true);
                setMenuOpen(false);
              }}
              className="flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-left text-xs hover:bg-white/10"
            >
              <ListPlus className="h-4 w-4" />
              <span>Play next</span>
            </button>
            <button
              type="button"
              onClick={() => {
                addToQueue(track, false);
                setMenuOpen(false);
              }}
              className="flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-left text-xs hover:bg-white/10"
            >
              <Plus className="h-4 w-4" />
              <span>Add to queue</span>
            </button>
            <button
              type="button"
              onClick={() => {
                toggleLike(track);
                setMenuOpen(false);
              }}
              className="flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-left text-xs hover:bg-white/10"
            >
              <Heart className="h-4 w-4" />
              <span>{liked ? 'Remove from Liked' : 'Add to Liked songs'}</span>
            </button>
            {!track.isLocal && (
              <button
                type="button"
                onClick={() => {
                  downloadTrackOffline(track);
                  setMenuOpen(false);
                }}
                className="flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-left text-xs hover:bg-white/10"
              >
                <Download className="h-4 w-4" />
                <span>Download offline</span>
              </button>
            )}
            {library.playlists.length > 0 && (
              <div className="my-1 border-t pt-1" style={{ borderColor: tokens.border }}>
                <div className="px-3 py-1 text-[11px]" style={{ color: tokens.textFaint }}>
                  Add to playlist
                </div>
                {library.playlists.slice(0, 4).map((pl) => (
                  <button
                    key={pl.id}
                    type="button"
                    onClick={() => {
                      addTrackToPlaylist(pl.id, track);
                      setMenuOpen(false);
                    }}
                    className="flex w-full items-center truncate rounded-lg px-3 py-1.5 text-left text-xs hover:bg-white/10"
                  >
                    {pl.title}
                  </button>
                ))}
              </div>
            )}
          </div>
        )}
      </div>
    </div>
  );
}
