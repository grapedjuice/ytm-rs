'use client';

import React, { useEffect, useState } from 'react';
import { ArrowDown, ArrowUp, Bookmark, Download, Play, Shuffle, Trash2 } from 'lucide-react';
import { useApp } from '@/lib/store';
import type { Track } from '@/lib/types';
import { Artwork } from './Artwork';
import { TrackRow } from './TrackRow';

export function PlaylistDetailView({ playlistId }: { playlistId: string }) {
  const {
    library,
    activeAccount,
    settings,
    playTrack,
    toggleSaveAlbum,
    downloadTrackOffline,
    reorderPlaylistTrack,
    removeTrackFromPlaylist,
    findInListQuery,
    tokens,
    showToast,
  } = useApp();

  const localPlaylist = library.playlists.find((p) => p.id === playlistId);

  const [remoteTitle, setRemoteTitle] = useState('Playlist');
  const [remoteSubtitle, setRemoteSubtitle] = useState('');
  const [remoteCover, setRemoteCover] = useState('');
  const [remoteTracks, setRemoteTracks] = useState<Track[]>([]);
  const [loading, setLoading] = useState(!localPlaylist);

  useEffect(() => {
    if (localPlaylist) {
      const timer = setTimeout(() => setLoading(false), 0);
      return () => clearTimeout(timer);
    }
    let active = true;
    const load = async () => {
      setLoading(true);
      try {
        const headers: Record<string, string> = { 'Content-Type': 'application/json' };
        if (activeAccount.ytmCookie) headers['x-ytm-cookie'] = activeAccount.ytmCookie;
        const res = await fetch('/api/ytm/browse', {
          method: 'POST',
          headers,
          body: JSON.stringify({ browseId: playlistId, hl: settings.locale }),
        });
        const data = await res.json();
        if (!active) return;
        if (data.mode === 'playlist') {
          setRemoteTitle(data.title || 'Playlist');
          setRemoteSubtitle(data.subtitle || '');
          setRemoteCover(data.thumbnail || '');
          setRemoteTracks(Array.isArray(data.tracks) ? data.tracks : []);
        } else if (Array.isArray(data.shelves)) {
          const allTracks = data.shelves.flatMap((s: { tracks?: Track[] }) => s.tracks || []);
          setRemoteTitle(data.shelves[0]?.title || 'Collection');
          setRemoteTracks(allTracks);
          setRemoteCover(allTracks[0]?.thumbnail || '');
        }
      } catch {
        // ignore
      } finally {
        if (active) setLoading(false);
      }
    };
    load();
    return () => {
      active = false;
    };
  }, [playlistId, localPlaylist, activeAccount.ytmCookie, settings.locale]);

  const title = localPlaylist ? localPlaylist.title : remoteTitle;
  const subtitle = localPlaylist ? localPlaylist.description || `${localPlaylist.tracks.length} songs` : remoteSubtitle;
  const cover = localPlaylist ? localPlaylist.cover || localPlaylist.tracks[0]?.thumbnail : remoteCover;
  const rawTracks = localPlaylist ? localPlaylist.tracks : remoteTracks;

  const qLower = findInListQuery.trim().toLowerCase();
  const tracks = rawTracks.filter((tr) => {
    if (settings.hideExplicit && tr.isExplicit) return false;
    if (!qLower) return true;
    return tr.title.toLowerCase().includes(qLower) || tr.artist.toLowerCase().includes(qLower);
  });

  const isSaved = library.savedAlbums.some((a) => a.id === playlistId);

  const handleDownloadAll = async () => {
    for (const tr of tracks.slice(0, 15)) {
      await downloadTrackOffline(tr);
    }
    showToast(`Queued ${Math.min(tracks.length, 15)} track(s) for offline playback`);
  };

  return (
    <div className="space-y-6 pb-8">
      <div className="flex flex-col sm:flex-row items-start sm:items-end gap-5">
        <Artwork
          src={cover}
          alt={title}
          className="h-40 w-40 sm:h-48 sm:w-48 shrink-0 shadow-2xl"
          radiusPx={tokens.coverRadius}
        />
        <div className="min-w-0 flex-1 space-y-2">
          <div className="text-xs font-medium" style={{ color: tokens.textDim }}>
            {localPlaylist ? 'Personal Playlist' : 'YouTube Music Collection'}
          </div>
          <h1
            className="text-2xl sm:text-3xl font-bold tracking-tight"
            style={{ fontFamily: 'var(--ytm-font-display)' }}
          >
            {title}
          </h1>
          {subtitle && (
            <p className="text-sm" style={{ color: tokens.textDim }}>
              {subtitle}
            </p>
          )}

          <div className="flex flex-wrap items-center gap-2.5 pt-2">
            <button
              type="button"
              disabled={tracks.length === 0}
              onClick={() => tracks[0] && playTrack(tracks[0], tracks)}
              className="flex items-center gap-2 rounded-full px-5 py-2.5 text-xs font-semibold transition hover:opacity-90 disabled:opacity-40 min-h-[44px]"
              style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
            >
              <Play className="h-4 w-4 fill-current" />
              <span>Play all</span>
            </button>
            <button
              type="button"
              disabled={tracks.length === 0}
              onClick={() => {
                if (tracks.length === 0) return;
                const shuffled = [...tracks].sort(() => Math.random() - 0.5);
                playTrack(shuffled[0], shuffled);
              }}
              className="flex items-center gap-2 rounded-full border px-4 py-2.5 text-xs font-medium hover:bg-white/10 transition min-h-[44px]"
              style={{ borderColor: tokens.border }}
            >
              <Shuffle className="h-4 w-4" />
              <span>Shuffle</span>
            </button>
            {!localPlaylist && (
              <button
                type="button"
                onClick={() =>
                  toggleSaveAlbum({
                    id: playlistId,
                    title,
                    subtitle,
                    thumbnail: cover || '',
                    kind: 'playlist',
                  })
                }
                className="flex items-center gap-2 rounded-full border px-4 py-2.5 text-xs font-medium hover:bg-white/10 transition min-h-[44px]"
                style={{ borderColor: tokens.border }}
              >
                <Bookmark className="h-4 w-4" style={isSaved ? { color: tokens.accent, fill: tokens.accent } : undefined} />
                <span>{isSaved ? 'Saved' : 'Save to library'}</span>
              </button>
            )}
            <button
              type="button"
              disabled={tracks.length === 0}
              onClick={handleDownloadAll}
              className="flex items-center gap-2 rounded-full border px-4 py-2.5 text-xs font-medium hover:bg-white/10 transition min-h-[44px]"
              style={{ borderColor: tokens.border }}
            >
              <Download className="h-4 w-4" />
              <span>Download</span>
            </button>
          </div>
        </div>
      </div>

      {loading ? (
        <div className="space-y-2">
          {Array.from({ length: 6 }).map((_, idx) => (
            <div key={idx} className="h-14 rounded-lg bg-white/5 animate-pulse" />
          ))}
        </div>
      ) : tracks.length === 0 ? (
        <div
          className="rounded-xl border p-8 text-center text-sm"
          style={{ borderColor: tokens.border, color: tokens.textDim }}
        >
          No tracks in this playlist yet. Add songs from Home or Search using the ⋮ menu.
        </div>
      ) : (
        <div className="space-y-1">
          {tracks.map((tr, idx) => (
            <TrackRow
              key={tr.id}
              track={tr}
              index={idx}
              queueContext={tracks}
              rightActions={
                localPlaylist ? (
                  <div className="flex items-center">
                    <button
                      type="button"
                      disabled={idx === 0}
                      onClick={() => reorderPlaylistTrack(localPlaylist.id, idx, idx - 1)}
                      aria-label={`Move ${tr.title} up`}
                      className="min-h-[40px] min-w-[36px] flex items-center justify-center rounded hover:bg-white/10 disabled:opacity-25"
                    >
                      <ArrowUp className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      disabled={idx === tracks.length - 1}
                      onClick={() => reorderPlaylistTrack(localPlaylist.id, idx, idx + 1)}
                      aria-label={`Move ${tr.title} down`}
                      className="min-h-[40px] min-w-[36px] flex items-center justify-center rounded hover:bg-white/10 disabled:opacity-25"
                    >
                      <ArrowDown className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      onClick={() => removeTrackFromPlaylist(localPlaylist.id, tr.id)}
                      aria-label={`Remove ${tr.title} from playlist`}
                      className="min-h-[40px] min-w-[36px] flex items-center justify-center rounded hover:bg-white/10 text-red-400"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                ) : undefined
              }
            />
          ))}
        </div>
      )}
    </div>
  );
}
