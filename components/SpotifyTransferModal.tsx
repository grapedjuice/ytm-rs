'use client';

import React, { useState } from 'react';
import { ArrowRight, CheckCircle2, HelpCircle, X } from 'lucide-react';
import { useApp } from '@/lib/store';
import type { Track } from '@/lib/types';
import { Artwork } from './Artwork';

interface MatchItem {
  sourceQuery: string;
  matched: Track | null;
  alternatives: Track[];
  confidence: 'high' | 'review' | 'none';
}

export function SpotifyTransferModal() {
  const { spotifyOpen, setSpotifyOpen, createPlaylist, navigate, tokens, showToast } = useApp();
  const [input, setInput] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [playlistTitle, setPlaylistTitle] = useState('Spotify Transfer');
  const [matches, setMatches] = useState<MatchItem[]>([]);

  if (!spotifyOpen) return null;

  const handleMatch = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!input.trim()) return;
    setLoading(true);
    setError('');
    try {
      const res = await fetch('/api/spotify-transfer', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ input }),
      });
      const data = await res.json();
      if (!res.ok) {
        setError(data.error || 'Could not parse playlist');
      } else {
        setPlaylistTitle(data.playlistTitle || 'Spotify Transfer');
        setMatches(data.matches || []);
      }
    } catch {
      setError('Network error while matching tracks');
    } finally {
      setLoading(false);
    }
  };

  const handleImport = () => {
    const valid = matches.map((m) => m.matched).filter((t): t is Track => Boolean(t));
    if (valid.length === 0) return;
    const pl = createPlaylist(playlistTitle, 'Transferred from Spotify', valid);
    setSpotifyOpen(false);
    setMatches([]);
    setInput('');
    navigate('playlist', { playlistId: pl.id });
    showToast(`Imported ${valid.length} songs into "${pl.title}"`);
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-sm p-4"
      role="dialog"
      aria-modal="true"
      aria-label="Transfer from Spotify"
    >
      <div
        className="w-full max-w-xl rounded-2xl border p-6 shadow-2xl space-y-4 max-h-[88vh] flex flex-col"
        style={{ backgroundColor: tokens.menu, borderColor: tokens.border, color: tokens.text }}
      >
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-lg font-bold">Transfer from Spotify</h2>
            <p className="text-xs mt-0.5" style={{ color: tokens.textDim }}>
              Paste a public Spotify playlist URL or song lines (&ldquo;Artist - Title&rdquo;) to match and import.
            </p>
          </div>
          <button
            type="button"
            onClick={() => setSpotifyOpen(false)}
            aria-label="Close Spotify transfer"
            className="min-h-[40px] min-w-[40px] flex items-center justify-center rounded-lg hover:bg-white/10"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        <form onSubmit={handleMatch} className="space-y-3">
          <textarea
            rows={4}
            value={input}
            onChange={(e) => setInput(e.target.value)}
            placeholder={`https://open.spotify.com/playlist/...\n\nor paste tracks:\nSabrina Carpenter - Espresso\nLady Gaga - Die With A Smile`}
            aria-label="Spotify playlist link or tracks"
            className="w-full rounded-xl border bg-black/20 p-3 text-xs outline-none"
            style={{ borderColor: tokens.border }}
          />
          {error && <p className="text-xs text-red-400">{error}</p>}
          <div className="flex justify-end">
            <button
              type="submit"
              disabled={loading || !input.trim()}
              className="flex items-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold disabled:opacity-40"
              style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
            >
              <span>{loading ? 'Matching tracks...' : 'Find matches on YouTube Music'}</span>
              <ArrowRight className="h-3.5 w-3.5" />
            </button>
          </div>
        </form>

        {matches.length > 0 && (
          <>
            <div className="flex-1 overflow-y-auto space-y-2 border-t pt-3" style={{ borderColor: tokens.border }}>
              {matches.map((m, idx) => (
                <div
                  key={idx}
                  className="flex items-center gap-3 rounded-xl border p-2.5"
                  style={{ borderColor: tokens.border }}
                >
                  {m.matched ? (
                    <Artwork src={m.matched.thumbnail} alt={m.matched.title} className="h-10 w-10 shrink-0" radiusPx={6} />
                  ) : (
                    <div className="h-10 w-10 rounded bg-white/10 shrink-0" />
                  )}
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-xs" style={{ color: tokens.textDim }}>
                      Source: {m.sourceQuery}
                    </div>
                    <div className="truncate text-xs font-semibold">
                      {m.matched ? `${m.matched.title} — ${m.matched.artist}` : 'No match found'}
                    </div>
                  </div>
                  {m.confidence === 'high' ? (
                    <CheckCircle2 className="h-4 w-4 text-emerald-400 shrink-0" />
                  ) : m.confidence === 'review' ? (
                    <HelpCircle className="h-4 w-4 text-amber-400 shrink-0" />
                  ) : null}
                </div>
              ))}
            </div>
            <div className="flex justify-between items-center pt-2">
              <span className="text-xs" style={{ color: tokens.textDim }}>
                Matched {matches.filter((m) => m.matched).length} of {matches.length} tracks
              </span>
              <button
                type="button"
                onClick={handleImport}
                className="rounded-lg px-4 py-2 text-xs font-semibold"
                style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
              >
                Import into playlist
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
