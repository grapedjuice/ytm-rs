'use client';

import React, { useEffect, useMemo, useState } from 'react';
import {
  Check,
  ExternalLink,
  Globe,
  Link2,
  Palette,
  RefreshCw,
  SlidersHorizontal,
  Sparkles,
  Volume2,
} from 'lucide-react';
import { useApp } from '@/lib/store';
import { exportThemeConf, getAllThemes } from '@/lib/themes';
import type { AudioQuality, ColorMode, GitHubRelease, SupportedLocale } from '@/lib/types';
import { PWAInstallButton } from './PWAInstallButton';

export function SettingsView() {
  const {
    settings,
    updateSettings,
    tokens,
    t,
    setEqOpen,
    setAccountsOpen,
    setSpotifyOpen,
    activeAccount,
    integrations,
    updateIntegrations,
    showToast,
  } = useApp();

  const [section, setSection] = useState<'appearance' | 'audio' | 'connections' | 'language' | 'updates'>(
    'appearance'
  );
  const [releases, setReleases] = useState<GitHubRelease[]>([]);
  const [loadingReleases, setLoadingReleases] = useState(false);

  const allThemes = useMemo(() => getAllThemes(), []);

  const loadReleases = async () => {
    setLoadingReleases(true);
    try {
      const res = await fetch('/api/releases');
      const data = await res.json();
      if (Array.isArray(data.releases)) setReleases(data.releases);
    } catch {
      // ignore
    } finally {
      setLoadingReleases(false);
    }
  };

  useEffect(() => {
    if (section === 'updates' && releases.length === 0) {
      const timer = setTimeout(() => {
        void loadReleases();
      }, 0);
      return () => clearTimeout(timer);
    }
  }, [section, releases.length]);

  const sections = [
    { id: 'appearance', label: t.appearance, icon: Palette },
    { id: 'audio', label: t.audioPlayback, icon: Volume2 },
    { id: 'connections', label: t.connections, icon: Link2 },
    { id: 'language', label: t.language, icon: Globe },
    { id: 'updates', label: t.aboutUpdates, icon: Sparkles },
  ] as const;

  return (
    <div className="max-w-5xl space-y-6 pb-8">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="text-2xl font-bold tracking-tight" style={{ fontFamily: 'var(--ytm-font-display)' }}>
          {t.settings}
        </h1>
        <PWAInstallButton />
      </div>

      {/* Category tabs */}
      <div className="flex items-center gap-1.5 overflow-x-auto pb-1">
        {sections.map((s) => {
          const Icon = s.icon;
          const active = section === s.id;
          return (
            <button
              key={s.id}
              type="button"
              onClick={() => setSection(s.id)}
              className="flex items-center gap-2 min-h-[40px] whitespace-nowrap rounded-lg border px-3.5 py-2 text-xs font-medium transition"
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
              <span>{s.label}</span>
            </button>
          );
        })}
      </div>

      {/* APPEARANCE + 30 THEMES */}
      {section === 'appearance' && (
        <div className="space-y-6">
          {/* Mode + Accent + Zoom */}
          <div
            className="rounded-2xl border p-5 space-y-5"
            style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
          >
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div>
                <div className="text-sm font-semibold">Color mode</div>
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  Every theme supports light or dark mode.
                </div>
              </div>
              <div className="flex items-center gap-1.5">
                {(['dark', 'light', 'system'] as ColorMode[]).map((m) => (
                  <button
                    key={m}
                    type="button"
                    onClick={() => updateSettings({ colorMode: m })}
                    className="rounded-lg border px-3.5 py-2 text-xs font-medium capitalize min-h-[38px]"
                    style={{
                      borderColor: settings.colorMode === m ? tokens.accent : tokens.border,
                      backgroundColor: settings.colorMode === m ? tokens.accent : 'transparent',
                      color: settings.colorMode === m ? tokens.onAccent : tokens.text,
                    }}
                  >
                    {m === 'dark' ? t.darkMode : m === 'light' ? t.lightMode : t.systemMode}
                  </button>
                ))}
              </div>
            </div>

            <div className="border-t pt-4 flex flex-wrap items-center justify-between gap-4" style={{ borderColor: tokens.border }}>
              <div>
                <div className="text-sm font-semibold">Accent colour</div>
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  Follow active theme or pick any custom colour.
                </div>
              </div>
              <div className="flex items-center gap-2">
                <input
                  type="color"
                  value={settings.customAccent || tokens.accent}
                  onChange={(e) => updateSettings({ customAccent: e.target.value })}
                  aria-label="Custom accent colour"
                  className="h-9 w-12 cursor-pointer rounded border bg-transparent"
                  style={{ borderColor: tokens.border }}
                />
                {settings.customAccent && (
                  <button
                    type="button"
                    onClick={() => updateSettings({ customAccent: null })}
                    className="rounded-lg border px-3 py-1.5 text-xs"
                    style={{ borderColor: tokens.border }}
                  >
                    Reset to theme
                  </button>
                )}
              </div>
            </div>

            <div className="border-t pt-4 flex flex-wrap items-center justify-between gap-4" style={{ borderColor: tokens.border }}>
              <div>
                <div className="text-sm font-semibold">Animated album-art background</div>
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  Drifting colour backdrop behind pages and Now Playing.
                </div>
              </div>
              <input
                type="checkbox"
                checked={settings.animatedBg}
                onChange={(e) => updateSettings({ animatedBg: e.target.checked })}
                aria-label="Toggle animated background"
                className="h-4 w-4 accent-[var(--ytm-accent)]"
              />
            </div>

            <div className="border-t pt-4 flex flex-wrap items-center justify-between gap-4" style={{ borderColor: tokens.border }}>
              <div>
                <div className="text-sm font-semibold">Interface zoom ({settings.zoomPercent}%)</div>
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  Scale typography and controls cleanly.
                </div>
              </div>
              <div className="flex items-center gap-1.5">
                {[90, 100, 110, 120].map((z) => (
                  <button
                    key={z}
                    type="button"
                    onClick={() => updateSettings({ zoomPercent: z })}
                    className="rounded-lg border px-3 py-1.5 text-xs font-mono tabular-nums"
                    style={{
                      borderColor: settings.zoomPercent === z ? tokens.accent : tokens.border,
                      backgroundColor: settings.zoomPercent === z ? tokens.accent : 'transparent',
                      color: settings.zoomPercent === z ? tokens.onAccent : tokens.text,
                    }}
                  >
                    {z}%
                  </button>
                ))}
              </div>
            </div>
          </div>

          {/* 30 Themes Grid */}
          <div className="space-y-3">
            <h2 className="text-lg font-bold">{t.themes30}</h2>
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3">
              {allThemes.map((preset) => {
                const active = settings.themeId === preset.id;
                const swatch =
                  preset.accent && preset.accent.startsWith('#')
                    ? preset.accent
                    : preset.id === 'fluent'
                      ? '#60a5fa'
                      : '#ff3048';
                const previewBg = preset.background?.solid || '#141218';

                return (
                  <button
                    key={preset.id}
                    type="button"
                    onClick={() => updateSettings({ themeId: preset.id })}
                    className="flex flex-col justify-between rounded-xl border p-4 text-left transition hover:bg-white/[0.06]"
                    style={{
                      borderColor: active ? tokens.accent : tokens.border,
                      backgroundColor: active ? 'rgba(255,255,255,0.08)' : tokens.surface,
                    }}
                  >
                    <div className="flex items-start justify-between gap-2 w-full">
                      <div>
                        <div className="text-sm font-bold flex items-center gap-2">
                          <span>{preset.name}</span>
                          {active && <Check className="h-3.5 w-3.5" style={{ color: tokens.accent }} />}
                        </div>
                        {preset.creators && (
                          <div className="text-[11px] mt-0.5" style={{ color: tokens.textFaint }}>
                            by {preset.creators.join(', ')}
                          </div>
                        )}
                      </div>
                      <div className="flex items-center gap-1 shrink-0">
                        <span
                          className="h-4 w-4 rounded-full border border-white/20"
                          style={{ backgroundColor: previewBg }}
                        />
                        <span
                          className="h-4 w-4 rounded-full border border-white/20"
                          style={{ backgroundColor: swatch }}
                        />
                      </div>
                    </div>
                    {preset.blurb && (
                      <p className="mt-2.5 text-xs line-clamp-2" style={{ color: tokens.textDim }}>
                        {preset.blurb}
                      </p>
                    )}
                  </button>
                );
              })}
            </div>
          </div>

          {/* theme.conf editor */}
          <div
            className="rounded-2xl border p-5 space-y-3"
            style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <div className="text-sm font-semibold">Custom theme.conf (wallust / pywal)</div>
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  Paste <code className="px-1 rounded bg-white/10">name = #rrggbb</code> overrides to restyle every surface.
                </div>
              </div>
              <button
                type="button"
                onClick={() =>
                  updateSettings({ themeConfRaw: exportThemeConf(tokens.accent, tokens.isLight) })
                }
                className="rounded-lg border px-3 py-1.5 text-xs"
                style={{ borderColor: tokens.border }}
              >
                Load starter template
              </button>
            </div>
            <textarea
              rows={5}
              value={settings.themeConfRaw}
              onChange={(e) => updateSettings({ themeConfRaw: e.target.value })}
              placeholder={`accent = #e0af68\nbackground = #1a1b26\ntext = #c0caf5`}
              aria-label="Custom theme.conf editor"
              className="w-full rounded-xl border bg-black/25 p-3 text-xs font-mono outline-none"
              style={{ borderColor: tokens.border }}
            />
          </div>
        </div>
      )}

      {/* AUDIO & PLAYBACK */}
      {section === 'audio' && (
        <div
          className="rounded-2xl border p-5 space-y-5"
          style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
        >
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div>
              <div className="text-sm font-semibold">10-Band Equalizer & Limiter</div>
              <div className="text-xs" style={{ color: tokens.textDim }}>
                Shape bass, mids, treble and prevent clipping on local/direct streams.
              </div>
            </div>
            <button
              type="button"
              onClick={() => setEqOpen(true)}
              className="flex items-center gap-2 rounded-lg px-4 py-2 text-xs font-semibold"
              style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
            >
              <SlidersHorizontal className="h-4 w-4" />
              <span>Open Equalizer</span>
            </button>
          </div>

          <div className="border-t pt-4 flex flex-wrap items-center justify-between gap-4" style={{ borderColor: tokens.border }}>
            <div>
              <div className="text-sm font-semibold">Stream quality</div>
              <div className="text-xs" style={{ color: tokens.textDim }}>
                Opus ~256 kbps with Premium, ~130 kbps standard, or AAC fallback.
              </div>
            </div>
            <select
              value={settings.audioQuality}
              onChange={(e) => updateSettings({ audioQuality: e.target.value as AudioQuality })}
              aria-label="Audio quality"
              className="rounded-lg border px-3 py-2 text-xs outline-none"
              style={{ borderColor: tokens.border, backgroundColor: tokens.menu }}
            >
              <option value="opus256">Opus 256 kbps (Premium)</option>
              <option value="opus130">Opus 130 kbps (Standard)</option>
              <option value="aac">AAC (Compatibility)</option>
            </select>
          </div>

          {[
            {
              key: 'volumeNormalization',
              title: 'Volume normalization',
              desc: 'Balance loudness across tracks toward YouTube -14 LUFS target.',
              val: settings.volumeNormalization,
            },
            {
              key: 'hideExplicit',
              title: t.hideExplicit,
              desc: 'Filter explicit tracks from shelves, search results, and queue.',
              val: settings.hideExplicit,
            },
            {
              key: 'sponsorBlock',
              title: t.sponsorBlock,
              desc: 'Skip intros, talking skits, and non-music breaks in music videos.',
              val: settings.sponsorBlock,
            },
            {
              key: 'preservePitch',
              title: 'Keep pitch when changing playback speed',
              desc: 'Turn off for classic vinyl/record speed-pitch effect.',
              val: settings.preservePitch,
            },
          ].map((row) => (
            <label
              key={row.key}
              className="border-t pt-4 flex items-center justify-between gap-4 cursor-pointer"
              style={{ borderColor: tokens.border }}
            >
              <div>
                <div className="text-sm font-semibold">{row.title}</div>
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  {row.desc}
                </div>
              </div>
              <input
                type="checkbox"
                checked={row.val}
                onChange={(e) => updateSettings({ [row.key]: e.target.checked })}
                className="h-4 w-4 shrink-0 accent-[var(--ytm-accent)]"
              />
            </label>
          ))}
        </div>
      )}

      {/* CONNECTIONS & ACCOUNTS (matching ytm_features.jpg Connections card) */}
      {section === 'connections' && (
        <div className="space-y-4">
          <div
            className="rounded-2xl border p-5 space-y-4"
            style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
          >
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div>
                <div className="text-sm font-semibold">YouTube Music & Local Accounts</div>
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  Active: {activeAccount.name} ({activeAccount.handle})
                </div>
              </div>
              <button
                type="button"
                onClick={() => setAccountsOpen(true)}
                className="rounded-lg px-4 py-2 text-xs font-semibold"
                style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
              >
                Manage accounts
              </button>
            </div>

            <div className="border-t pt-4 flex flex-wrap items-center justify-between gap-4" style={{ borderColor: tokens.border }}>
              <div>
                <div className="text-sm font-semibold">Spotify playlist transfer</div>
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  Migrate playlists and Liked Songs to YouTube Music.
                </div>
              </div>
              <button
                type="button"
                onClick={() => setSpotifyOpen(true)}
                className="rounded-lg border px-4 py-2 text-xs font-medium hover:bg-white/10"
                style={{ borderColor: tokens.border }}
              >
                {t.spotifyTransfer}
              </button>
            </div>
          </div>

          <div
            className="rounded-2xl border p-5 space-y-4"
            style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
          >
            <h2 className="text-sm font-semibold">Connections</h2>

            <label className="flex items-center justify-between gap-4 cursor-pointer">
              <div>
                <div className="text-sm font-medium">Discord</div>
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  Show what you&apos;re playing on your Discord profile status.
                </div>
              </div>
              <input
                type="checkbox"
                checked={integrations.discordEnabled}
                onChange={(e) => {
                  updateIntegrations({ discordEnabled: e.target.checked });
                  showToast(e.target.checked ? 'Discord Rich Presence enabled' : 'Discord Rich Presence disabled');
                }}
                className="h-4 w-4 accent-[var(--ytm-accent)]"
              />
            </label>

            <div className="border-t pt-4 flex flex-wrap items-center justify-between gap-3" style={{ borderColor: tokens.border }}>
              <div>
                <div className="text-sm font-medium">Last.fm</div>
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  Scrobble what you play to your Last.fm profile.
                </div>
              </div>
              <div className="flex items-center gap-2">
                <input
                  type="text"
                  value={integrations.lastfmUsername}
                  onChange={(e) => updateIntegrations({ lastfmUsername: e.target.value })}
                  placeholder="Last.fm username"
                  aria-label="Last.fm username"
                  className="rounded-lg border bg-black/20 px-3 py-1.5 text-xs outline-none w-36"
                  style={{ borderColor: tokens.border }}
                />
                <button
                  type="button"
                  onClick={() => {
                    updateIntegrations({ lastfmConnected: !integrations.lastfmConnected });
                    showToast(
                      integrations.lastfmConnected ? 'Disconnected Last.fm' : 'Last.fm scrobbling connected'
                    );
                  }}
                  className="rounded-lg border px-3.5 py-1.5 text-xs font-medium"
                  style={{
                    borderColor: tokens.border,
                    backgroundColor: integrations.lastfmConnected ? tokens.accent : 'transparent',
                    color: integrations.lastfmConnected ? tokens.onAccent : tokens.text,
                  }}
                >
                  {integrations.lastfmConnected ? 'Connected' : 'Connect'}
                </button>
              </div>
            </div>

            <div className="border-t pt-4 flex flex-wrap items-center justify-between gap-3" style={{ borderColor: tokens.border }}>
              <div>
                <div className="text-sm font-medium">ListenBrainz</div>
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  Paste your ListenBrainz user token to submit live listens automatically.
                </div>
              </div>
              <input
                type="password"
                value={integrations.listenBrainzToken}
                onChange={(e) => updateIntegrations({ listenBrainzToken: e.target.value })}
                placeholder="ListenBrainz User Token"
                aria-label="ListenBrainz User Token"
                className="rounded-lg border bg-black/20 px-3 py-1.5 text-xs outline-none w-52"
                style={{ borderColor: tokens.border }}
              />
            </div>
          </div>
        </div>
      )}

      {/* LANGUAGE */}
      {section === 'language' && (
        <div
          className="rounded-2xl border p-5 space-y-4"
          style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
        >
          <div className="text-sm font-semibold">Interface & YouTube Music catalog language</div>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-3">
            {[
              { id: 'en', label: 'English (US)' },
              { id: 'pt-BR', label: 'Português (Brasil)' },
              { id: 'es', label: 'Español' },
            ].map((lang) => {
              const active = settings.locale === lang.id;
              return (
                <button
                  key={lang.id}
                  type="button"
                  onClick={() => updateSettings({ locale: lang.id as SupportedLocale })}
                  className="flex items-center justify-between rounded-xl border px-4 py-3 text-sm font-medium"
                  style={{
                    borderColor: active ? tokens.accent : tokens.border,
                    backgroundColor: active ? 'rgba(255,255,255,0.08)' : 'transparent',
                  }}
                >
                  <span>{lang.label}</span>
                  {active && <Check className="h-4 w-4" style={{ color: tokens.accent }} />}
                </button>
              );
            })}
          </div>
        </div>
      )}

      {/* ABOUT & UPSTREAM RELEASES TRACKER */}
      {section === 'updates' && (
        <div className="space-y-4">
          <div
            className="rounded-2xl border p-5 flex flex-wrap items-center justify-between gap-4"
            style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
          >
            <div>
              <div className="text-base font-bold">ytm-rs Android Web Edition</div>
              <div className="text-xs mt-0.5" style={{ color: tokens.textDim }}>
                Synced with upstream grapedjuice/ytm-rs v0.4.0 · Channel: {settings.updateChannel}
              </div>
            </div>
            <div className="flex items-center gap-2">
              <select
                value={settings.updateChannel}
                onChange={(e) =>
                  updateSettings({ updateChannel: e.target.value as 'stable' | 'nightly' })
                }
                aria-label="Update channel"
                className="rounded-lg border px-3 py-2 text-xs outline-none"
                style={{ borderColor: tokens.border, backgroundColor: tokens.menu }}
              >
                <option value="stable">Stable</option>
                <option value="nightly">Nightly</option>
              </select>
              <button
                type="button"
                onClick={loadReleases}
                className="flex items-center gap-1.5 rounded-lg border px-3 py-2 text-xs hover:bg-white/10"
                style={{ borderColor: tokens.border }}
              >
                <RefreshCw className={`h-3.5 w-3.5 ${loadingReleases ? 'animate-spin' : ''}`} />
                <span>Check releases</span>
              </button>
            </div>
          </div>

          <div
            className="rounded-2xl border p-5 space-y-2.5"
            style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
          >
            <div className="text-sm font-semibold">Android APK & iOS Build (GitHub Actions + Capacitor)</div>
            <p className="text-xs leading-relaxed" style={{ color: tokens.textDim }}>
              Push this codebase to your GitHub repository to compile a standalone branded{' '}
              <code className="px-1 rounded bg-white/10">.apk</code> via{' '}
              <code className="px-1 rounded bg-white/10">.github/workflows/build-android-apk.yml</code>{' '}
              or an unsigned iPhone <code className="px-1 rounded bg-white/10">.ipa</code> via{' '}
              <code className="px-1 rounded bg-white/10">build-ios-ipa.yml</code> connected to this same backend API.
            </p>
          </div>

          <div className="space-y-3">
            {releases.map((rel) => (
              <div
                key={rel.tag_name}
                className="rounded-2xl border p-4 space-y-2"
                style={{ borderColor: tokens.border, backgroundColor: tokens.surface }}
              >
                <div className="flex items-center justify-between gap-3">
                  <div>
                    <div className="text-sm font-bold">{rel.name}</div>
                    <div className="text-xs" style={{ color: tokens.textDim }}>
                      {rel.tag_name} · {new Date(rel.published_at).toLocaleDateString()}
                    </div>
                  </div>
                  <a
                    href={rel.html_url}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium hover:bg-white/10"
                    style={{ borderColor: tokens.border }}
                  >
                    <span>GitHub</span>
                    <ExternalLink className="h-3.5 w-3.5" />
                  </a>
                </div>
                {rel.body && (
                  <p className="text-xs whitespace-pre-line line-clamp-4" style={{ color: tokens.textDim }}>
                    {rel.body}
                  </p>
                )}
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
