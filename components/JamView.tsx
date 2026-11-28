'use client';

import React, { useState } from 'react';
import { Check, Copy, LogOut, Radio, Users } from 'lucide-react';
import { useApp } from '@/lib/store';
import { Artwork } from './Artwork';
import { TrackRow } from './TrackRow';

export function JamView() {
  const {
    activeAccount,
    jamRoom,
    jamParticipantId,
    createJam,
    joinJam,
    leaveJam,
    updateJamPermissions,
    tokens,
    t,
    showToast,
  } = useApp();

  const [displayName, setDisplayName] = useState(activeAccount.name || 'Guest');
  const [joinCode, setJoinCode] = useState('');
  const [busy, setBusy] = useState(false);
  const [copied, setCopied] = useState(false);

  const isHost = jamRoom?.hostId === jamParticipantId;

  const handleStart = async () => {
    setBusy(true);
    try {
      await createJam(displayName);
    } finally {
      setBusy(false);
    }
  };

  const handleJoin = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!joinCode.trim()) return;
    setBusy(true);
    try {
      await joinJam(joinCode, displayName);
    } finally {
      setBusy(false);
    }
  };

  const copyInviteLink = () => {
    if (!jamRoom) return;
    const url = `${window.location.origin}/?jam=${jamRoom.code}`;
    navigator.clipboard?.writeText(url);
    setCopied(true);
    showToast(`Copied Jam link (${jamRoom.code})`);
    setTimeout(() => setCopied(false), 2000);
  };

  if (jamRoom) {
    return (
      <div className="max-w-3xl space-y-6 pb-8">
        <div
          className="rounded-2xl border p-6 space-y-5"
          style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
        >
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div className="space-y-1">
              <div className="flex items-center gap-2 text-xs font-medium" style={{ color: tokens.accent }}>
                <Radio className="h-4 w-4" />
                <span>Live Jam Session · {jamRoom.participants.length} / 16 listeners</span>
              </div>
              <h1 className="text-2xl font-bold font-mono tracking-wider tabular-nums">
                {jamRoom.code}
              </h1>
            </div>

            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={copyInviteLink}
                className="flex items-center gap-2 rounded-lg border px-4 py-2.5 text-xs font-medium hover:bg-white/10 min-h-[44px]"
                style={{ borderColor: tokens.border }}
              >
                {copied ? <Check className="h-4 w-4 text-emerald-400" /> : <Copy className="h-4 w-4" />}
                <span>Share link</span>
              </button>
              <button
                type="button"
                onClick={leaveJam}
                className="flex items-center gap-2 rounded-lg bg-red-500/15 text-red-400 px-4 py-2.5 text-xs font-semibold hover:bg-red-500/25 min-h-[44px]"
              >
                <LogOut className="h-4 w-4" />
                <span>{isHost ? 'End jam' : 'Leave'}</span>
              </button>
            </div>
          </div>

          {/* Current Track */}
          {jamRoom.currentTrack && (
            <div
              className="flex items-center gap-3.5 rounded-xl border p-3"
              style={{ borderColor: tokens.border }}
            >
              <Artwork
                src={jamRoom.currentTrack.thumbnail}
                alt={jamRoom.currentTrack.title}
                className="h-14 w-14 shrink-0"
                radiusPx={8}
              />
              <div className="min-w-0 flex-1">
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  Now playing together
                </div>
                <div className="truncate text-sm font-semibold">{jamRoom.currentTrack.title}</div>
                <div className="truncate text-xs" style={{ color: tokens.textDim }}>
                  {jamRoom.currentTrack.artist}
                </div>
              </div>
            </div>
          )}

          {/* Host permissions */}
          {isHost && (
            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3 pt-1">
              <label
                className="flex items-center justify-between gap-3 rounded-xl border p-3.5 cursor-pointer"
                style={{ borderColor: tokens.border }}
              >
                <span className="text-xs font-medium">Guests can control playback</span>
                <input
                  type="checkbox"
                  checked={jamRoom.allowGuestControl}
                  onChange={(e) => updateJamPermissions({ allowGuestControl: e.target.checked })}
                  className="h-4 w-4 accent-[var(--ytm-accent)]"
                />
              </label>
              <label
                className="flex items-center justify-between gap-3 rounded-xl border p-3.5 cursor-pointer"
                style={{ borderColor: tokens.border }}
              >
                <span className="text-xs font-medium">Guests can add songs to queue</span>
                <input
                  type="checkbox"
                  checked={jamRoom.allowGuestQueue}
                  onChange={(e) => updateJamPermissions({ allowGuestQueue: e.target.checked })}
                  className="h-4 w-4 accent-[var(--ytm-accent)]"
                />
              </label>
            </div>
          )}

          {/* Participants */}
          <div className="space-y-2">
            <div className="text-xs font-semibold" style={{ color: tokens.textDim }}>
              Listeners
            </div>
            <div className="flex flex-wrap gap-2">
              {jamRoom.participants.map((p) => (
                <div
                  key={p.id}
                  className="flex items-center gap-2 rounded-lg border px-3 py-1.5 text-xs"
                  style={{ borderColor: tokens.border }}
                >
                  <span className="font-medium">{p.name}</span>
                  {p.isHost && (
                    <span className="text-[11px]" style={{ color: tokens.accent }}>
                      · Host
                    </span>
                  )}
                </div>
              ))}
            </div>
          </div>
        </div>

        {jamRoom.queue.length > 0 && (
          <div className="space-y-2">
            <h2 className="text-base font-bold">Shared queue</h2>
            {jamRoom.queue.slice(0, 10).map((tr, i) => (
              <TrackRow key={`${tr.id}-${i}`} track={tr} index={i} queueContext={jamRoom.queue} />
            ))}
          </div>
        )}
      </div>
    );
  }

  // Exact ytm-rs Listen together setup screen matching screenshot!
  return (
    <div className="max-w-2xl space-y-6 pb-8">
      <div>
        <h1 className="text-2xl font-bold tracking-tight" style={{ fontFamily: 'var(--ytm-font-display)' }}>
          {t.listenTogether}
        </h1>
        <p className="mt-1 text-sm" style={{ color: tokens.textDim }}>
          Up to 16 people hear the same song at the same moment.
        </p>
      </div>

      {/* Start a jam panel */}
      <div
        className="rounded-2xl border p-5 space-y-5"
        style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
      >
        <h2 className="text-lg font-semibold">{t.startJam}</h2>

        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div>
            <label htmlFor="jam-name" className="text-sm font-medium block">
              {t.yourName}
            </label>
            <div className="text-xs" style={{ color: tokens.textDim }}>
              What others in the jam see.
            </div>
          </div>
          <input
            id="jam-name"
            type="text"
            value={displayName}
            onChange={(e) => setDisplayName(e.target.value)}
            className="rounded-lg border bg-black/20 px-3.5 py-2 text-sm outline-none w-full sm:w-56 min-h-[42px]"
            style={{ borderColor: tokens.border }}
          />
        </div>

        <div className="border-t pt-4 flex flex-col sm:flex-row sm:items-center justify-between gap-3" style={{ borderColor: tokens.border }}>
          <div>
            <div className="text-sm font-medium">{t.hostJam}</div>
            <div className="text-xs" style={{ color: tokens.textDim }}>
              {t.hostJamDesc}
            </div>
          </div>
          <button
            type="button"
            disabled={busy}
            onClick={handleStart}
            className="flex items-center justify-center gap-2 rounded-full px-5 py-2.5 text-xs font-semibold transition hover:opacity-90 shrink-0 min-h-[44px]"
            style={{
              backgroundColor: tokens.isLight ? '#18181b' : '#ffffff',
              color: tokens.isLight ? '#ffffff' : '#0c0a0e',
            }}
          >
            <Users className="h-4 w-4" />
            <span>{t.start}</span>
          </button>
        </div>
      </div>

      {/* Join a jam panel */}
      <form
        onSubmit={handleJoin}
        className="rounded-2xl border p-5 space-y-4"
        style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
      >
        <h2 className="text-lg font-semibold">{t.joinJam}</h2>
        <p className="text-xs" style={{ color: tokens.textDim }}>
          {t.joinJamDesc}
        </p>
        <div className="flex items-center gap-3">
          <input
            type="text"
            value={joinCode}
            onChange={(e) => setJoinCode(e.target.value.toUpperCase())}
            placeholder="ABC234"
            aria-label="Jam room code"
            maxLength={8}
            className="flex-1 rounded-lg border bg-black/20 px-4 py-2.5 text-sm font-mono uppercase tracking-widest outline-none min-h-[44px]"
            style={{ borderColor: tokens.border }}
          />
          <button
            type="submit"
            disabled={busy || !joinCode.trim()}
            className="rounded-full px-5 py-2.5 text-xs font-semibold transition hover:opacity-90 disabled:opacity-40 min-h-[44px]"
            style={{
              backgroundColor: tokens.isLight ? '#18181b' : '#ffffff',
              color: tokens.isLight ? '#ffffff' : '#0c0a0e',
            }}
          >
            {t.join}
          </button>
        </div>
      </form>
    </div>
  );
}
