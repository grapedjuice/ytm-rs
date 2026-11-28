'use client';

import React, { useRef, useState } from 'react';
import {
  Disc,
  Download,
  Edit3,
  Heart,
  History,
  ImagePlus,
  ListMusic,
  Plus,
  Search,
  Trash2,
  Upload,
} from 'lucide-react';
import { useApp } from '@/lib/store';
import type { LibrarySubTab, Playlist } from '@/lib/types';
import { Artwork } from './Artwork';
import { TrackRow } from './TrackRow';

export function LibraryView() {
  const {
    library,
    librarySubTab,
    setLibrarySubTab,
    uploads,
    downloads,
    createPlaylist,
    updatePlaylist,
    deletePlaylist,
    uploadLocalFiles,
    deleteUpload,
    removeOfflineDownload,
    navigate,
    playTrack,
    findInListQuery,
    setFindInListQuery,
    setSpotifyOpen,
    tokens,
    t,
  } = useApp();

  const [creatingPlaylist, setCreatingPlaylist] = useState(false);
  const [newPlTitle, setNewPlTitle] = useState('');
  const [newPlDesc, setNewPlDesc] = useState('');
  const [editingPlaylist, setEditingPlaylist] = useState<Playlist | null>(null);
  const [dragActive, setDragActive] = useState(false);
  const uploadInputRef = useRef<HTMLInputElement>(null);
  const coverInputRef = useRef<HTMLInputElement>(null);

  const subTabs: { id: LibrarySubTab; label: string; icon: React.ComponentType<{ className?: string }> }[] = [
    { id: 'liked', label: t.likedSongs, icon: Heart },
    { id: 'playlists', label: t.playlists, icon: ListMusic },
    { id: 'albums', label: t.albums, icon: Disc },
    { id: 'history', label: t.history, icon: History },
    { id: 'uploads', label: t.uploads, icon: Upload },
    { id: 'downloads', label: t.downloads, icon: Download },
  ];

  const qLower = findInListQuery.trim().toLowerCase();
  const filterTracks = <T extends { title: string; artist: string }>(arr: T[]) =>
    qLower
      ? arr.filter((x) => x.title.toLowerCase().includes(qLower) || x.artist.toLowerCase().includes(qLower))
      : arr;

  const handleCreatePlaylist = (e: React.FormEvent) => {
    e.preventDefault();
    if (!newPlTitle.trim()) return;
    createPlaylist(newPlTitle, newPlDesc);
    setNewPlTitle('');
    setNewPlDesc('');
    setCreatingPlaylist(false);
  };

  const handleCoverPick = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file || !editingPlaylist) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        updatePlaylist(editingPlaylist.id, { cover: reader.result });
        setEditingPlaylist((prev) => (prev ? { ...prev, cover: reader.result as string } : null));
      }
    };
    reader.readAsDataURL(file);
  };

  return (
    <div className="space-y-6 pb-8">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h1 className="text-2xl font-bold tracking-tight" style={{ fontFamily: 'var(--ytm-font-display)' }}>
          {t.library}
        </h1>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setSpotifyOpen(true)}
            className="flex items-center gap-2 rounded-lg border px-3.5 py-2 text-xs font-medium hover:bg-white/10 transition min-h-[40px]"
            style={{ borderColor: tokens.border }}
          >
            <span>{t.spotifyTransfer}</span>
          </button>
          <button
            type="button"
            onClick={() => setCreatingPlaylist(true)}
            className="flex items-center gap-1.5 rounded-lg px-3.5 py-2 text-xs font-semibold transition hover:opacity-90 min-h-[40px]"
            style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
          >
            <Plus className="h-4 w-4" />
            <span>{t.newPlaylist}</span>
          </button>
        </div>
      </div>

      {/* Sub-navigation tabs */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-1.5 overflow-x-auto pb-1">
          {subTabs.map((st) => {
            const Icon = st.icon;
            const active = librarySubTab === st.id;
            return (
              <button
                key={st.id}
                type="button"
                onClick={() => setLibrarySubTab(st.id)}
                className="flex items-center gap-2 min-h-[40px] whitespace-nowrap rounded-lg px-3.5 py-1.5 text-xs font-medium border transition"
                style={{
                  borderColor: tokens.border,
                  backgroundColor: active
                    ? tokens.text
                    : tokens.isLight
                      ? 'rgba(0,0,0,0.04)'
                      : 'rgba(255,255,255,0.06)',
                  color: active ? (tokens.isLight ? '#ffffff' : '#0c0a0e') : tokens.text,
                }}
              >
                <Icon className="h-3.5 w-3.5" />
                <span>{st.label}</span>
              </button>
            );
          })}
        </div>

        {/* Find box (Ctrl+F) */}
        <div
          className="flex items-center gap-2 rounded-lg border px-3 py-1.5 min-h-[38px]"
          style={{ borderColor: tokens.border }}
        >
          <Search className="h-3.5 w-3.5 opacity-60" />
          <input
            type="search"
            value={findInListQuery}
            onChange={(e) => setFindInListQuery(e.target.value)}
            placeholder={t.findInList}
            aria-label={t.findInList}
            className="bg-transparent text-xs outline-none w-36 sm:w-44"
            style={{ color: tokens.text }}
          />
        </div>
      </div>

      {/* Create playlist inline form */}
      {creatingPlaylist && (
        <form
          onSubmit={handleCreatePlaylist}
          className="rounded-2xl border p-4 space-y-3 max-w-md"
          style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
        >
          <div className="text-sm font-semibold">Create new playlist</div>
          <div>
            <label htmlFor="new-pl-title" className="block text-xs mb-1" style={{ color: tokens.textDim }}>
              Playlist title
            </label>
            <input
              id="new-pl-title"
              type="text"
              required
              value={newPlTitle}
              onChange={(e) => setNewPlTitle(e.target.value)}
              placeholder="Late night drive"
              className="w-full rounded-lg border bg-transparent px-3 py-2 text-sm outline-none"
              style={{ borderColor: tokens.border }}
            />
          </div>
          <div>
            <label htmlFor="new-pl-desc" className="block text-xs mb-1" style={{ color: tokens.textDim }}>
              Description (optional)
            </label>
            <input
              id="new-pl-desc"
              type="text"
              value={newPlDesc}
              onChange={(e) => setNewPlDesc(e.target.value)}
              placeholder="Synthwave & chill"
              className="w-full rounded-lg border bg-transparent px-3 py-2 text-sm outline-none"
              style={{ borderColor: tokens.border }}
            />
          </div>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setCreatingPlaylist(false)}
              className="rounded-lg border px-3.5 py-2 text-xs font-medium"
              style={{ borderColor: tokens.border }}
            >
              Cancel
            </button>
            <button
              type="submit"
              className="rounded-lg px-4 py-2 text-xs font-semibold"
              style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
            >
              Create
            </button>
          </div>
        </form>
      )}

      {/* Sub-tab views */}
      {librarySubTab === 'liked' && (
        <div className="space-y-2">
          {filterTracks(library.likedTracks).length === 0 ? (
            <EmptyLibraryState
              title="No liked songs yet"
              body="Tap the heart icon on any song while browsing or listening to add it here."
            />
          ) : (
            filterTracks(library.likedTracks).map((tr, i) => (
              <TrackRow key={tr.id} track={tr} index={i} queueContext={library.likedTracks} />
            ))
          )}
        </div>
      )}

      {librarySubTab === 'playlists' && (
        <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
          {library.playlists.map((pl) => (
            <div
              key={pl.id}
              className="flex items-center gap-3.5 rounded-xl border p-3 transition hover:bg-white/[0.04]"
              style={{ borderColor: tokens.border }}
            >
              <button
                type="button"
                onClick={() => navigate('playlist', { playlistId: pl.id })}
                className="flex items-center gap-3.5 min-w-0 flex-1 text-left"
              >
                <Artwork
                  src={pl.cover || pl.tracks[0]?.thumbnail}
                  alt={pl.title}
                  className="h-16 w-16 shrink-0"
                  radiusPx={tokens.cardRadius}
                />
                <div className="min-w-0 flex-1">
                  <div className="truncate text-sm font-semibold">{pl.title}</div>
                  <div className="truncate text-xs mt-0.5" style={{ color: tokens.textDim }}>
                    {pl.tracks.length} songs
                  </div>
                </div>
              </button>
              <button
                type="button"
                onClick={() => setEditingPlaylist(pl)}
                aria-label={`Edit ${pl.title}`}
                className="min-h-[40px] min-w-[40px] flex items-center justify-center rounded-lg hover:bg-white/10"
              >
                <Edit3 className="h-4 w-4" style={{ color: tokens.textDim }} />
              </button>
              <button
                type="button"
                onClick={() => deletePlaylist(pl.id)}
                aria-label={`Delete ${pl.title}`}
                className="min-h-[40px] min-w-[40px] flex items-center justify-center rounded-lg hover:bg-white/10 text-red-400"
              >
                <Trash2 className="h-4 w-4" />
              </button>
            </div>
          ))}
        </div>
      )}

      {librarySubTab === 'albums' && (
        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
          {library.savedAlbums.length === 0 ? (
            <div className="col-span-full">
              <EmptyLibraryState
                title="No saved albums"
                body="Open any album or playlist from Home or Explore and click Save to library."
              />
            </div>
          ) : (
            library.savedAlbums.map((card) => (
              <button
                key={card.id}
                type="button"
                onClick={() => navigate('playlist', { playlistId: card.id })}
                className="text-left group"
              >
                <Artwork
                  src={card.thumbnail}
                  alt={card.title}
                  className="aspect-square w-full"
                  radiusPx={tokens.cardRadius}
                />
                <div className="mt-2 truncate text-sm font-semibold">{card.title}</div>
                <div className="truncate text-xs" style={{ color: tokens.textDim }}>
                  {card.subtitle}
                </div>
              </button>
            ))
          )}
        </div>
      )}

      {librarySubTab === 'history' && (
        <div className="space-y-1">
          {filterTracks(library.history).length === 0 ? (
            <EmptyLibraryState
              title="Listening history is empty"
              body="Tracks you play appear here automatically per account."
            />
          ) : (
            filterTracks(library.history).map((tr, i) => (
              <TrackRow key={`${tr.id}-${i}`} track={tr} index={i} queueContext={library.history} />
            ))
          )}
        </div>
      )}

      {librarySubTab === 'uploads' && (
        <div className="space-y-4">
          <div
            onDragOver={(e) => {
              e.preventDefault();
              setDragActive(true);
            }}
            onDragLeave={() => setDragActive(false)}
            onDrop={(e) => {
              e.preventDefault();
              setDragActive(false);
              if (e.dataTransfer.files?.length) uploadLocalFiles(e.dataTransfer.files);
            }}
            className="flex flex-col items-center justify-center rounded-2xl border-2 border-dashed p-8 text-center transition"
            style={{
              borderColor: dragActive ? tokens.accent : tokens.border,
              backgroundColor: dragActive ? 'rgba(255,255,255,0.06)' : 'transparent',
            }}
          >
            <Upload className="h-8 w-8 mb-2 opacity-60" />
            <div className="text-sm font-semibold">Drop audio files here (.mp3, .m4a, .flac, .ogg, .wav)</div>
            <p className="text-xs mt-1" style={{ color: tokens.textDim }}>
              Stored locally on your device/Android IndexedDB with full 10-band EQ & offline playback.
            </p>
            <input
              ref={uploadInputRef}
              type="file"
              multiple
              accept=".mp3,.m4a,.flac,.ogg,.wav,.aac,.opus,audio/*"
              onChange={(e) => {
                if (e.target.files?.length) uploadLocalFiles(e.target.files);
              }}
              className="hidden"
            />
            <button
              type="button"
              onClick={() => uploadInputRef.current?.click()}
              className="mt-4 rounded-lg px-4 py-2 text-xs font-semibold"
              style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
            >
              {t.uploadAudio}
            </button>
          </div>

          {filterTracks(uploads).map((tr, i) => (
            <TrackRow
              key={tr.id}
              track={tr}
              index={i}
              queueContext={uploads}
              rightActions={
                <button
                  type="button"
                  onClick={() => deleteUpload(tr.id)}
                  aria-label={`Delete uploaded ${tr.title}`}
                  className="min-h-[40px] min-w-[40px] flex items-center justify-center rounded-lg hover:bg-white/10 text-red-400"
                >
                  <Trash2 className="h-4 w-4" />
                </button>
              }
            />
          ))}
        </div>
      )}

      {librarySubTab === 'downloads' && (
        <div className="space-y-2">
          {filterTracks(downloads).length === 0 ? (
            <EmptyLibraryState
              title="No offline downloads yet"
              body="Open any song's ⋮ menu or playlist header and choose Download offline to save it for offline playback."
            />
          ) : (
            <>
              <div className="flex justify-end pb-2">
                <button
                  type="button"
                  onClick={() => downloads[0] && playTrack(downloads[0], downloads)}
                  className="rounded-lg px-4 py-2 text-xs font-semibold"
                  style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
                >
                  Play all offline
                </button>
              </div>
              {filterTracks(downloads).map((tr, i) => (
                <TrackRow
                  key={tr.id}
                  track={tr}
                  index={i}
                  queueContext={downloads}
                  rightActions={
                    <button
                      type="button"
                      onClick={() => removeOfflineDownload(tr.id)}
                      aria-label={`Remove offline download ${tr.title}`}
                      className="min-h-[40px] min-w-[40px] flex items-center justify-center rounded-lg hover:bg-white/10 text-red-400"
                    >
                      <Trash2 className="h-4 w-4" />
                    </button>
                  }
                />
              ))}
            </>
          )}
        </div>
      )}

      {/* Edit Playlist Modal */}
      {editingPlaylist && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm p-4"
          role="dialog"
          aria-modal="true"
          aria-label="Edit playlist"
        >
          <div
            className="w-full max-w-md rounded-2xl border p-6 space-y-4 shadow-2xl"
            style={{ backgroundColor: tokens.menu, borderColor: tokens.border }}
          >
            <h2 className="text-lg font-bold">Edit playlist</h2>
            <div className="flex items-center gap-4">
              <Artwork
                src={editingPlaylist.cover || editingPlaylist.tracks[0]?.thumbnail}
                alt={editingPlaylist.title}
                className="h-20 w-20 shrink-0"
                radiusPx={tokens.cardRadius}
              />
              <div>
                <input
                  ref={coverInputRef}
                  type="file"
                  accept="image/*"
                  onChange={handleCoverPick}
                  className="hidden"
                />
                <button
                  type="button"
                  onClick={() => coverInputRef.current?.click()}
                  className="flex items-center gap-2 rounded-lg border px-3 py-2 text-xs font-medium hover:bg-white/10"
                  style={{ borderColor: tokens.border }}
                >
                  <ImagePlus className="h-4 w-4" />
                  <span>Change picture</span>
                </button>
              </div>
            </div>
            <div>
              <label htmlFor="edit-pl-title" className="block text-xs mb-1" style={{ color: tokens.textDim }}>
                Title
              </label>
              <input
                id="edit-pl-title"
                type="text"
                value={editingPlaylist.title}
                onChange={(e) => {
                  const val = e.target.value;
                  setEditingPlaylist((p) => (p ? { ...p, title: val } : null));
                  updatePlaylist(editingPlaylist.id, { title: val });
                }}
                className="w-full rounded-lg border bg-transparent px-3 py-2 text-sm outline-none"
                style={{ borderColor: tokens.border }}
              />
            </div>
            <div className="flex justify-end">
              <button
                type="button"
                onClick={() => setEditingPlaylist(null)}
                className="rounded-lg px-4 py-2 text-xs font-semibold"
                style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
              >
                Done
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function EmptyLibraryState({ title, body }: { title: string; body: string }) {
  const { tokens } = useApp();
  return (
    <div
      className="rounded-2xl border p-10 text-center"
      style={{ borderColor: tokens.border }}
    >
      <div className="text-sm font-semibold">{title}</div>
      <p className="mt-1 text-xs max-w-md mx-auto" style={{ color: tokens.textDim }}>
        {body}
      </p>
    </div>
  );
}
