'use client';

import React, { useEffect, useState } from 'react';
import { Headphones, Play, Search } from 'lucide-react';
import { useApp } from '@/lib/store';
import type { BrowseCard, SearchFilter, Track } from '@/lib/types';
import { Artwork } from './Artwork';
import { TrackRow } from './TrackRow';

const FILTERS: { id: SearchFilter; label: string }[] = [
  { id: 'all', label: 'All' },
  { id: 'songs', label: 'Songs' },
  { id: 'albums', label: 'Albums' },
  { id: 'artists', label: 'Artists' },
  { id: 'playlists', label: 'Playlists' },
];

export function SearchView() {
  const {
    searchQuery,
    setSearchQuery,
    activeAccount,
    settings,
    playTrack,
    navigate,
    findInListQuery,
    setRecognizeOpen,
    tokens,
  } = useApp();

  const [filter, setFilter] = useState<SearchFilter>('all');
  const [loading, setLoading] = useState(false);
  const [topResult, setTopResult] = useState<BrowseCard | Track | null>(null);
  const [tracks, setTracks] = useState<Track[]>([]);
  const [cards, setCards] = useState<BrowseCard[]>([]);

  useEffect(() => {
    const q = searchQuery.trim();
    if (!q) {
      const clearTimer = setTimeout(() => {
        setTopResult(null);
        setTracks([]);
        setCards([]);
      }, 0);
      return () => clearTimeout(clearTimer);
    }

    let active = true;
    const run = async () => {
      setLoading(true);
      try {
        const headers: Record<string, string> = { 'Content-Type': 'application/json' };
        if (activeAccount.ytmCookie) headers['x-ytm-cookie'] = activeAccount.ytmCookie;
        const res = await fetch('/api/ytm/search', {
          method: 'POST',
          headers,
          body: JSON.stringify({ query: q, filter, hl: settings.locale }),
        });
        const data = await res.json();
        if (!active) return;
        setTopResult(data.topResult || null);
        setTracks(Array.isArray(data.tracks) ? data.tracks : []);
        setCards(Array.isArray(data.cards) ? data.cards : []);
      } catch {
        // ignore
      } finally {
        if (active) setLoading(false);
      }
    };

    const timer = setTimeout(run, 180);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  }, [searchQuery, filter, activeAccount.id, activeAccount.ytmCookie, settings.locale]);

  const qLower = findInListQuery.trim().toLowerCase();
  const visibleTracks = tracks.filter((tr) => {
    if (settings.hideExplicit && tr.isExplicit) return false;
    if (!qLower) return true;
    return tr.title.toLowerCase().includes(qLower) || tr.artist.toLowerCase().includes(qLower);
  });

  return (
    <div className="space-y-6 pb-8">
      {/* Filter tabs */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-1.5 overflow-x-auto pb-1">
          {FILTERS.map((f) => {
            const active = filter === f.id;
            return (
              <button
                key={f.id}
                type="button"
                onClick={() => setFilter(f.id)}
                className="min-h-[38px] whitespace-nowrap rounded-lg px-3.5 py-1.5 text-xs font-medium transition border"
                style={{
                  borderColor: tokens.border,
                  backgroundColor: active
                    ? tokens.text
                    : tokens.isLight
                      ? 'rgba(0,0,0,0.05)'
                      : 'rgba(255,255,255,0.08)',
                  color: active ? (tokens.isLight ? '#ffffff' : '#0c0a0e') : tokens.text,
                }}
              >
                {f.label}
              </button>
            );
          })}
        </div>

        <button
          type="button"
          onClick={() => setRecognizeOpen(true)}
          className="flex items-center gap-2 rounded-lg border px-3 py-2 text-xs font-medium hover:bg-white/10 transition min-h-[38px]"
          style={{ borderColor: tokens.border }}
        >
          <Headphones className="h-3.5 w-3.5" style={{ color: tokens.accent }} />
          <span>Recognize song</span>
        </button>
      </div>

      {!searchQuery.trim() ? (
        <div
          className="flex flex-col items-center justify-center rounded-2xl border py-16 px-6 text-center"
          style={{ borderColor: tokens.border }}
        >
          <Search className="h-10 w-10 mb-3 opacity-40" />
          <p className="text-base font-semibold">Search YouTube Music</p>
          <p className="mt-1 text-sm max-w-md" style={{ color: tokens.textDim }}>
            Find songs, albums, artists, or playlists. Try searching &ldquo;Espresso&rdquo;, &ldquo;Billie Eilish&rdquo;, or use Recognize Song.
          </p>
          <div className="mt-5 flex flex-wrap justify-center gap-2">
            {['Sabrina Carpenter Espresso', 'Die With A Smile', 'Chappell Roan', 'Lo-fi Chill'].map((sample) => (
              <button
                key={sample}
                type="button"
                onClick={() => setSearchQuery(sample)}
                className="rounded-lg border px-3 py-1.5 text-xs hover:bg-white/10"
                style={{ borderColor: tokens.border }}
              >
                {sample}
              </button>
            ))}
          </div>
        </div>
      ) : loading ? (
        <div className="space-y-3">
          {Array.from({ length: 6 }).map((_, idx) => (
            <div key={idx} className="flex items-center gap-3 p-2 animate-pulse">
              <div className="h-12 w-12 rounded bg-white/10" />
              <div className="flex-1 space-y-2">
                <div className="h-4 w-1/3 rounded bg-white/10" />
                <div className="h-3 w-1/4 rounded bg-white/5" />
              </div>
            </div>
          ))}
        </div>
      ) : (
        <div className="space-y-8">
          {/* Top result */}
          {topResult && (
            <section className="space-y-3">
              <h2 className="text-lg font-bold tracking-tight" style={{ fontFamily: 'var(--ytm-font-display)' }}>
                Top result
              </h2>
              <div
                className="flex items-center gap-4 rounded-2xl border p-4 max-w-xl"
                style={{
                  borderColor: tokens.border,
                  backgroundColor: tokens.isLight ? 'rgba(0,0,0,0.03)' : 'rgba(255,255,255,0.05)',
                }}
              >
                <Artwork
                  src={topResult.thumbnail}
                  alt={topResult.title}
                  className="h-20 w-20 shrink-0"
                  radiusPx={'kind' in topResult && topResult.kind === 'artist' ? 9999 : tokens.cardRadius}
                />
                <div className="min-w-0 flex-1">
                  <div className="truncate text-lg font-bold">{topResult.title}</div>
                  <div className="truncate text-xs mt-1" style={{ color: tokens.textDim }}>
                    {'artist' in topResult ? topResult.artist : topResult.subtitle}
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() => {
                    if ('artist' in topResult) {
                      playTrack(topResult, visibleTracks);
                    } else {
                      navigate('playlist', { playlistId: topResult.id });
                    }
                  }}
                  aria-label={`Open or play ${topResult.title}`}
                  className="flex h-12 w-12 shrink-0 items-center justify-center rounded-full shadow-lg transition hover:scale-105"
                  style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
                >
                  <Play className="h-5 w-5 fill-current ml-0.5" />
                </button>
              </div>
            </section>
          )}

          {/* Tracks */}
          {visibleTracks.length > 0 && (
            <section className="space-y-2">
              <h2 className="text-lg font-bold tracking-tight" style={{ fontFamily: 'var(--ytm-font-display)' }}>
                Songs
              </h2>
              <div className="space-y-1">
                {visibleTracks.map((tr) => (
                  <TrackRow key={tr.id} track={tr} queueContext={visibleTracks} />
                ))}
              </div>
            </section>
          )}

          {/* Albums / Artists / Playlists */}
          {cards.length > 0 && (
            <section className="space-y-3">
              <h2 className="text-lg font-bold tracking-tight" style={{ fontFamily: 'var(--ytm-font-display)' }}>
                Albums, Artists & Playlists
              </h2>
              <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
                {cards.map((card) => (
                  <button
                    key={card.id + card.title}
                    type="button"
                    onClick={() => navigate('playlist', { playlistId: card.id })}
                    className="group text-left"
                  >
                    <Artwork
                      src={card.thumbnail}
                      alt={card.title}
                      className="aspect-square w-full"
                      radiusPx={card.kind === 'artist' ? 9999 : tokens.cardRadius}
                    />
                    <div className="mt-2 truncate text-sm font-semibold">{card.title}</div>
                    <div className="truncate text-xs" style={{ color: tokens.textDim }}>
                      {card.subtitle}
                    </div>
                  </button>
                ))}
              </div>
            </section>
          )}
        </div>
      )}
    </div>
  );
}
