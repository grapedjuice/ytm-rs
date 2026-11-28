'use client';

import React, { useEffect, useRef, useState } from 'react';
import { ChevronLeft, ChevronRight, Play, RefreshCw } from 'lucide-react';
import { FALLBACK_QUICK_PICKS } from '@/lib/innertube-parser';
import { useApp } from '@/lib/store';
import type { BrowseCard, MoodChip, MusicShelf, Track } from '@/lib/types';
import { Artwork } from './Artwork';
import { TrackRow } from './TrackRow';

export function HomeView() {
  const { activeAccount, settings, navigate, playTrack, tokens, t } = useApp();
  const [chips, setChips] = useState<MoodChip[]>([]);
  const [shelves, setShelves] = useState<MusicShelf[]>([]);
  const [quickPicks, setQuickPicks] = useState<Track[]>(FALLBACK_QUICK_PICKS);
  const [activeMood, setActiveMood] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const loadHome = async (mood?: MoodChip | null) => {
    setLoading(true);
    try {
      const headers: Record<string, string> = { 'Content-Type': 'application/json' };
      if (activeAccount.ytmCookie) headers['x-ytm-cookie'] = activeAccount.ytmCookie;
      const res = await fetch('/api/ytm/browse', {
        method: 'POST',
        headers,
        body: JSON.stringify({
          browseId: mood?.browseId || 'FEmusic_home',
          params: mood?.params,
          hl: settings.locale,
        }),
      });
      const data = await res.json();
      if (Array.isArray(data.chips) && data.chips.length > 0 && !mood) {
        setChips(data.chips);
      }
      if (Array.isArray(data.shelves)) {
        setShelves(data.shelves);
      }
      if (Array.isArray(data.quickPicks) && data.quickPicks.length > 0) {
        setQuickPicks(data.quickPicks);
      }
    } catch {
      // keep fallback picks
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    const timer = setTimeout(() => {
      void loadHome(null);
    }, 0);
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeAccount.id, settings.locale]);

  const handleMoodClick = (chip: MoodChip) => {
    if (activeMood === chip.title) {
      setActiveMood(null);
      loadHome(null);
    } else {
      setActiveMood(chip.title);
      loadHome(chip);
    }
  };

  const visibleQuickPicks = settings.hideExplicit
    ? quickPicks.filter((tr) => !tr.isExplicit)
    : quickPicks;

  return (
    <div className="space-y-8 pb-8">
      {/* Mood filter chips (ytm-rs top strip) */}
      <div className="flex items-center gap-2 overflow-x-auto pb-1 no-scrollbar">
        <button
          type="button"
          onClick={() => {
            setActiveMood(null);
            loadHome(null);
          }}
          aria-label="Refresh home feed"
          className="min-h-[38px] min-w-[38px] shrink-0 flex items-center justify-center rounded-lg border transition-colors hover:bg-white/10"
          style={{
            borderColor: tokens.border,
            backgroundColor: !activeMood ? tokens.text : 'transparent',
            color: !activeMood ? (tokens.isLight ? '#ffffff' : '#0c0a0e') : tokens.text,
          }}
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? 'animate-spin' : ''}`} />
        </button>

        {chips.map((chip) => {
          const isSelected = activeMood === chip.title;
          return (
            <button
              key={chip.title}
              type="button"
              onClick={() => handleMoodClick(chip)}
              className="min-h-[38px] shrink-0 whitespace-nowrap rounded-lg px-3.5 py-1.5 text-xs font-medium transition-colors border"
              style={{
                borderColor: tokens.border,
                backgroundColor: isSelected
                  ? tokens.text
                  : tokens.isLight
                    ? 'rgba(0,0,0,0.05)'
                    : 'rgba(255,255,255,0.08)',
                color: isSelected ? (tokens.isLight ? '#ffffff' : '#0c0a0e') : tokens.text,
              }}
            >
              {chip.title}
            </button>
          );
        })}
      </div>

      {/* Quick picks 4-column track grid (exact ytm-rs Home anatomy) */}
      <section aria-labelledby="quick-picks-heading">
        <div className="mb-3 flex items-center justify-between">
          <h2 id="quick-picks-heading" className="text-xl font-bold tracking-tight" style={{ fontFamily: 'var(--ytm-font-display)' }}>
            {t.quickPicks}
          </h2>
          <button
            type="button"
            onClick={() => visibleQuickPicks[0] && playTrack(visibleQuickPicks[0], visibleQuickPicks)}
            className="rounded-full border px-3.5 py-1.5 text-xs font-medium transition hover:bg-white/10"
            style={{ borderColor: tokens.border, color: tokens.text }}
          >
            Play all
          </button>
        </div>

        <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 gap-x-4 gap-y-1">
          {visibleQuickPicks.slice(0, 12).map((track) => (
            <TrackRow
              key={track.id}
              track={track}
              queueContext={visibleQuickPicks}
              compact
            />
          ))}
        </div>
      </section>

      {/* Live YouTube Music Shelves */}
      {shelves.map((shelf) =>
        shelf.tracks && shelf.tracks.length > 0 ? (
          <section key={shelf.id} className="space-y-3">
            <h2 className="text-xl font-bold tracking-tight" style={{ fontFamily: 'var(--ytm-font-display)' }}>
              {shelf.title}
            </h2>
            <div className="grid grid-cols-1 sm:grid-cols-2 xl:grid-cols-3 gap-x-4 gap-y-1">
              {shelf.tracks.slice(0, 9).map((track) => (
                <TrackRow key={track.id} track={track} queueContext={shelf.tracks} compact />
              ))}
            </div>
          </section>
        ) : shelf.cards && shelf.cards.length > 0 ? (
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
        ) : null
      )}
    </div>
  );
}

export function CarouselShelf({
  title,
  cards,
  onCardClick,
}: {
  title: string;
  cards: BrowseCard[];
  onCardClick: (card: BrowseCard) => void;
}) {
  const scrollerRef = useRef<HTMLDivElement>(null);
  const { tokens } = useApp();

  const scrollByDir = (dir: -1 | 1) => {
    scrollerRef.current?.scrollBy({ left: dir * 420, behavior: 'smooth' });
  };

  return (
    <section className="space-y-3">
      <div className="flex items-center justify-between gap-4">
        <h2 className="text-xl font-bold tracking-tight truncate" style={{ fontFamily: 'var(--ytm-font-display)' }}>
          {title}
        </h2>
        <div className="hidden sm:flex items-center gap-1.5 shrink-0">
          <button
            type="button"
            onClick={() => scrollByDir(-1)}
            aria-label={`Scroll ${title} left`}
            className="min-h-[36px] min-w-[36px] flex items-center justify-center rounded-full border hover:bg-white/10 transition"
            style={{ borderColor: tokens.border }}
          >
            <ChevronLeft className="h-4 w-4" />
          </button>
          <button
            type="button"
            onClick={() => scrollByDir(1)}
            aria-label={`Scroll ${title} right`}
            className="min-h-[36px] min-w-[36px] flex items-center justify-center rounded-full border hover:bg-white/10 transition"
            style={{ borderColor: tokens.border }}
          >
            <ChevronRight className="h-4 w-4" />
          </button>
        </div>
      </div>

      <div
        ref={scrollerRef}
        className="flex gap-4 overflow-x-auto pb-2 snap-x snap-mandatory no-scrollbar"
      >
        {cards.map((card) => (
          <button
            key={card.id + card.title}
            type="button"
            onClick={() => onCardClick(card)}
            className="group w-36 sm:w-44 shrink-0 snap-start text-left focus-visible:outline-none"
          >
            <div className="relative aspect-square w-full overflow-hidden">
              <Artwork
                src={card.thumbnail}
                alt={card.title}
                className="h-full w-full transition-transform duration-300 group-hover:scale-[1.03]"
                radiusPx={card.kind === 'artist' ? 9999 : tokens.cardRadius}
              />
              <span
                aria-hidden="true"
                className="absolute bottom-2.5 right-2.5 flex h-10 w-10 items-center justify-center rounded-full bg-black/75 text-white opacity-0 shadow-lg transition-opacity group-hover:opacity-100"
              >
                <Play className="h-4 w-4 fill-white ml-0.5" />
              </span>
            </div>
            <div className="mt-2.5 truncate text-sm font-semibold" style={{ color: tokens.text }}>
              {card.title}
            </div>
            {card.subtitle && (
              <div className="mt-0.5 line-clamp-2 text-xs" style={{ color: tokens.textDim }}>
                {card.subtitle}
              </div>
            )}
          </button>
        ))}
      </div>
    </section>
  );
}
