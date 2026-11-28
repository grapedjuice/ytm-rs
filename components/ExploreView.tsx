'use client';

import React, { useEffect, useState } from 'react';
import { Flame, Music2, Sparkles } from 'lucide-react';
import { FALLBACK_QUICK_PICKS } from '@/lib/innertube-parser';
import { useApp } from '@/lib/store';
import type { MusicShelf } from '@/lib/types';
import { CarouselShelf } from './HomeView';
import { TrackRow } from './TrackRow';

export function ExploreView() {
  const { activeAccount, settings, navigate, playTrack, tokens, t } = useApp();
  const [shelves, setShelves] = useState<MusicShelf[]>([]);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let active = true;
    const load = async () => {
      setLoading(true);
      try {
        const headers: Record<string, string> = { 'Content-Type': 'application/json' };
        if (activeAccount.ytmCookie) headers['x-ytm-cookie'] = activeAccount.ytmCookie;
        const res = await fetch('/api/ytm/browse', {
          method: 'POST',
          headers,
          body: JSON.stringify({ browseId: 'FEmusic_explore', hl: settings.locale }),
        });
        const data = await res.json();
        if (active && Array.isArray(data.shelves)) {
          setShelves(data.shelves);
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
  }, [activeAccount.id, activeAccount.ytmCookie, settings.locale]);

  const exploreQuickActions = [
    {
      id: 'FEmusic_new_releases',
      label: 'New releases',
      icon: Sparkles,
    },
    {
      id: 'FEmusic_charts',
      label: 'Charts',
      icon: Flame,
    },
    {
      id: 'FEmusic_moods_and_genres',
      label: 'Moods & genres',
      icon: Music2,
    },
  ];

  return (
    <div className="space-y-8 pb-8">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="text-2xl font-bold tracking-tight" style={{ fontFamily: 'var(--ytm-font-display)' }}>
          {t.explore}
        </h1>
      </div>

      {/* Category cards (New releases, Charts, Moods) */}
      <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
        {exploreQuickActions.map((item) => {
          const Icon = item.icon;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => navigate('playlist', { playlistId: item.id })}
              className="flex items-center gap-3 rounded-xl border px-4 py-4 text-left transition hover:bg-white/[0.07] min-h-[56px]"
              style={{
                borderColor: tokens.border,
                backgroundColor: tokens.isLight ? 'rgba(0,0,0,0.03)' : 'rgba(255,255,255,0.04)',
              }}
            >
              <Icon className="h-5 w-5 shrink-0" style={{ color: tokens.accent }} />
              <span className="text-sm font-semibold">{item.label}</span>
            </button>
          );
        })}
      </div>

      {loading && shelves.length === 0 ? (
        <div className="grid grid-cols-2 sm:grid-cols-4 lg:grid-cols-5 gap-4">
          {Array.from({ length: 10 }).map((_, idx) => (
            <div key={idx} className="space-y-2 animate-pulse">
              <div className="aspect-square rounded-lg bg-white/10" />
              <div className="h-3.5 w-3/4 rounded bg-white/10" />
              <div className="h-3 w-1/2 rounded bg-white/5" />
            </div>
          ))}
        </div>
      ) : (
        shelves.map((shelf) =>
          shelf.cards && shelf.cards.length > 0 ? (
            <CarouselShelf
              key={shelf.id}
              title={shelf.title}
              cards={shelf.cards}
              onCardClick={(card) => {
                if (card.videoId) {
                  playTrack({
                    id: card.videoId,
                    title: card.title,
                    artist: card.subtitle || 'YouTube Music',
                    durationSec: 210,
                    thumbnail: card.thumbnail,
                  });
                } else {
                  navigate('playlist', { playlistId: card.id });
                }
              }}
            />
          ) : shelf.tracks && shelf.tracks.length > 0 ? (
            <section key={shelf.id} className="space-y-2">
              <h2 className="text-xl font-bold tracking-tight" style={{ fontFamily: 'var(--ytm-font-display)' }}>
                {shelf.title}
              </h2>
              <div className="grid grid-cols-1 md:grid-cols-2 gap-x-4 gap-y-1">
                {shelf.tracks.map((track, idx) => (
                  <TrackRow key={track.id} track={track} index={idx} queueContext={shelf.tracks} />
                ))}
              </div>
            </section>
          ) : null
        )
      )}

      {!loading && shelves.length === 0 && (
        <section className="space-y-2">
          <h2 className="text-xl font-bold tracking-tight">Top Charts</h2>
          <div className="grid grid-cols-1 md:grid-cols-2 gap-x-4 gap-y-1">
            {FALLBACK_QUICK_PICKS.map((track, idx) => (
              <TrackRow key={track.id} track={track} index={idx} queueContext={FALLBACK_QUICK_PICKS} />
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
