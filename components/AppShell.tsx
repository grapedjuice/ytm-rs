'use client';

import React, { useEffect } from 'react';
import Image from 'next/image';
import {
  ChevronLeft,
  ChevronRight,
  Compass,
  Headphones,
  Home,
  Library,
  Menu,
  Radio,
  Search,
  Settings,
  User,
} from 'lucide-react';
import { useApp } from '@/lib/store';
import { AccountsModal } from './AccountsModal';
import { EqualizerModal } from './EqualizerModal';
import { ExploreView } from './ExploreView';
import { HomeView } from './HomeView';
import { JamView } from './JamView';
import { KawarpBackground } from './KawarpBackground';
import { LibraryView } from './LibraryView';
import { NowPlayingSheet } from './NowPlayingSheet';
import { PlayerBar } from './PlayerBar';
import { PlaylistDetailView } from './PlaylistDetailView';
import { OfflineIndicator, PWAInstallButton } from './PWAInstallButton';
import { RecognizeSongModal } from './RecognizeSongModal';
import { SearchView } from './SearchView';
import { SettingsView } from './SettingsView';
import { SpotifyTransferModal } from './SpotifyTransferModal';

export function AppShell() {
  const {
    activeTab,
    selectedPlaylistId,
    navigate,
    goBack,
    goForward,
    canGoBack,
    canGoForward,
    searchQuery,
    setSearchQuery,
    sidebarCollapsed,
    setSidebarCollapsed,
    activeAccount,
    setAccountsOpen,
    setRecognizeOpen,
    jamRoom,
    joinJam,
    tokens,
    t,
    toast,
  } = useApp();

  // Auto-join jam if ?jam=CODE is in the URL
  useEffect(() => {
    if (typeof window === 'undefined') return;
    const params = new URLSearchParams(window.location.search);
    const jamCode = params.get('jam');
    if (jamCode && !jamRoom) {
      joinJam(jamCode, activeAccount.name);
      navigate('jam');
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const navItems = [
    { id: 'home', label: t.home, icon: Home },
    { id: 'explore', label: t.explore, icon: Compass },
    { id: 'library', label: t.library, icon: Library },
    { id: 'jam', label: t.listenTogether, icon: Radio },
  ] as const;

  const handleSearchSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (activeTab !== 'search') navigate('search');
  };

  return (
    <div className="relative h-dvh overflow-hidden flex flex-col" style={{ color: tokens.text }}>
      <KawarpBackground />
      <OfflineIndicator />

      <div className="flex flex-1 min-h-0">
        {/* Desktop Collapsible Left Sidebar (matching ytm-rs PC layout!) */}
        <aside
          aria-label="Primary navigation"
          className={`hidden md:flex flex-col shrink-0 border-r transition-all duration-200 ${
            sidebarCollapsed ? 'w-[76px]' : 'w-[228px]'
          } pb-28`}
          style={{
            borderColor: tokens.border,
            backgroundColor: tokens.isLight ? 'rgba(255,255,255,0.55)' : 'rgba(14,12,18,0.55)',
            backdropFilter: 'blur(20px)',
          }}
        >
          {/* Brand Row */}
          <div className="flex items-center gap-3 px-4 h-16 shrink-0">
            <button
              type="button"
              onClick={() => setSidebarCollapsed(!sidebarCollapsed)}
              aria-label="Toggle sidebar"
              className="min-h-[40px] min-w-[40px] flex items-center justify-center rounded-lg hover:bg-white/10"
            >
              <Menu className="h-5 w-5" />
            </button>
            {!sidebarCollapsed && (
              <button
                type="button"
                onClick={() => navigate('home')}
                className="flex items-center gap-2 text-lg font-bold tracking-tight whitespace-nowrap"
                style={{ fontFamily: 'var(--ytm-font-display)' }}
              >
                <Image src="/icon.svg" alt="" width={28} height={28} referrerPolicy="no-referrer" />
                <span>Music</span>
              </button>
            )}
          </div>

          {/* Nav items */}
          <nav className="px-2.5 space-y-1">
            {navItems.map((item) => {
              const Icon = item.icon;
              const active = activeTab === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => navigate(item.id)}
                  className={`flex w-full items-center gap-3.5 rounded-xl px-3.5 py-2.5 text-sm font-medium transition min-h-[44px] ${
                    sidebarCollapsed ? 'justify-center px-0' : ''
                  }`}
                  style={{
                    backgroundColor: active
                      ? tokens.isLight
                        ? 'rgba(0,0,0,0.08)'
                        : 'rgba(255,255,255,0.12)'
                      : 'transparent',
                    color: active ? tokens.text : tokens.textDim,
                  }}
                >
                  <Icon className="h-5 w-5 shrink-0" style={active ? { color: tokens.accent } : undefined} />
                  {!sidebarCollapsed && <span className="truncate">{item.label}</span>}
                </button>
              );
            })}
          </nav>

          {/* Sign in / Active Account card */}
          {!sidebarCollapsed && (
            <div className="px-3 mt-6">
              <div
                className="rounded-xl border p-3.5 space-y-2.5"
                style={{ borderColor: tokens.border, backgroundColor: 'rgba(255,255,255,0.03)' }}
              >
                <div className="text-xs" style={{ color: tokens.textDim }}>
                  {activeAccount.kind === 'ytm-cookie' ? activeAccount.handle : t.signInPrompt}
                </div>
                <button
                  type="button"
                  onClick={() => setAccountsOpen(true)}
                  className="flex w-full items-center justify-center gap-2 rounded-lg border py-2 text-xs font-semibold hover:bg-white/10 transition"
                  style={{ borderColor: tokens.border }}
                >
                  <User className="h-3.5 w-3.5" />
                  <span>{activeAccount.kind === 'ytm-cookie' ? activeAccount.name : t.signIn}</span>
                </button>
              </div>
            </div>
          )}

          {/* Bottom Settings */}
          <div className="mt-auto px-2.5 pt-4 space-y-1">
            <button
              type="button"
              onClick={() => navigate('settings')}
              className={`flex w-full items-center gap-3.5 rounded-xl px-3.5 py-2.5 text-sm font-medium transition min-h-[44px] ${
                sidebarCollapsed ? 'justify-center px-0' : ''
              }`}
              style={{
                backgroundColor:
                  activeTab === 'settings'
                    ? tokens.isLight
                      ? 'rgba(0,0,0,0.08)'
                      : 'rgba(255,255,255,0.12)'
                    : 'transparent',
                color: activeTab === 'settings' ? tokens.text : tokens.textDim,
              }}
            >
              <Settings className="h-5 w-5 shrink-0" />
              {!sidebarCollapsed && <span>{t.settings}</span>}
            </button>
          </div>
        </aside>

        {/* Main Content Column */}
        <div className="flex-1 min-w-0 flex flex-col">
          {/* Top Header Bar */}
          <header
            className="flex items-center justify-between gap-3 px-4 md:px-6 h-14 md:h-16 shrink-0 border-b"
            style={{ borderColor: tokens.border }}
          >
            {/* Mobile Brand + Desktop History Arrows */}
            <div className="flex items-center gap-2 shrink-0">
              <button
                type="button"
                onClick={() => navigate('home')}
                className="flex md:hidden items-center gap-2 font-bold text-base whitespace-nowrap"
                style={{ fontFamily: 'var(--ytm-font-display)' }}
              >
                <Image src="/icon.svg" alt="" width={28} height={28} referrerPolicy="no-referrer" />
                <span>Music</span>
              </button>

              <div className="hidden md:flex items-center gap-1">
                <button
                  type="button"
                  disabled={!canGoBack}
                  onClick={goBack}
                  aria-label="Go back"
                  className="min-h-[38px] min-w-[38px] flex items-center justify-center rounded-full hover:bg-white/10 disabled:opacity-30"
                >
                  <ChevronLeft className="h-5 w-5" />
                </button>
                <button
                  type="button"
                  disabled={!canGoForward}
                  onClick={goForward}
                  aria-label="Go forward"
                  className="min-h-[38px] min-w-[38px] flex items-center justify-center rounded-full hover:bg-white/10 disabled:opacity-30"
                >
                  <ChevronRight className="h-5 w-5" />
                </button>
              </div>
            </div>

            {/* Pill Search Input + Recognize Song */}
            <form
              onSubmit={handleSearchSubmit}
              className="flex-1 max-w-md flex items-center gap-2 border px-3.5 h-10 transition focus-within:ring-2"
              style={{
                borderRadius: `${tokens.searchRadius}px`,
                borderColor: tokens.border,
                backgroundColor: tokens.isLight ? 'rgba(0,0,0,0.05)' : 'rgba(255,255,255,0.08)',
                ['--tw-ring-color' as string]: tokens.accent,
              }}
            >
              <Search className="h-4 w-4 shrink-0 opacity-65" />
              <input
                type="search"
                value={searchQuery}
                onFocus={() => {
                  if (activeTab !== 'search') navigate('search');
                }}
                onChange={(e) => {
                  setSearchQuery(e.target.value);
                  if (activeTab !== 'search') navigate('search');
                }}
                placeholder={t.searchPlaceholder}
                aria-label={t.searchPlaceholder}
                className="w-full bg-transparent text-xs sm:text-sm outline-none"
                style={{ color: tokens.text }}
              />
              <button
                type="button"
                onClick={() => setRecognizeOpen(true)}
                aria-label={t.recognizeSong}
                title={t.recognizeSong}
                className="min-h-[34px] min-w-[34px] flex items-center justify-center rounded-full hover:bg-white/10 shrink-0"
              >
                <Headphones className="h-4 w-4" style={{ color: tokens.textDim }} />
              </button>
            </form>

            {/* Right Zone: PWA Install + Account Avatar */}
            <div className="flex items-center gap-2 shrink-0">
              <div className="hidden sm:block">
                <PWAInstallButton compact />
              </div>
              <button
                type="button"
                onClick={() => setAccountsOpen(true)}
                aria-label={`Account menu (${activeAccount.name})`}
                className="flex h-9 w-9 items-center justify-center rounded-full text-xs font-bold text-white shadow ring-1 ring-white/20 transition hover:scale-105"
                style={{ backgroundColor: activeAccount.avatarColor }}
              >
                {activeAccount.name.slice(0, 1).toUpperCase()}
              </button>
            </div>
          </header>

          {/* Main Scrollable Viewport */}
          <main className="flex-1 overflow-y-auto px-4 md:px-8 pt-5 pb-36 md:pb-28">
            {activeTab === 'home' && <HomeView />}
            {activeTab === 'explore' && <ExploreView />}
            {activeTab === 'search' && <SearchView />}
            {activeTab === 'library' && <LibraryView />}
            {activeTab === 'jam' && <JamView />}
            {activeTab === 'settings' && <SettingsView />}
            {activeTab === 'playlist' && selectedPlaylistId && (
              <PlaylistDetailView playlistId={selectedPlaylistId} />
            )}
          </main>
        </div>
      </div>

      {/* Android Mobile Thumb-Zone Bottom Navigation Bar (<= 56px) */}
      <nav
        aria-label="Mobile navigation"
        className="md:hidden fixed bottom-0 left-0 right-0 z-30 grid grid-cols-5 items-center h-14 border-t backdrop-blur-xl pb-safe"
        style={{
          backgroundColor: tokens.surface,
          borderColor: tokens.border,
          color: tokens.text,
        }}
      >
        {[
          { id: 'home', label: t.home, icon: Home },
          { id: 'explore', label: t.explore, icon: Compass },
          { id: 'library', label: t.library, icon: Library },
          { id: 'jam', label: 'Jam', icon: Radio },
          { id: 'settings', label: t.settings, icon: Settings },
        ].map((item) => {
          const Icon = item.icon;
          const active = activeTab === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => navigate(item.id as typeof activeTab)}
              className="flex flex-col items-center justify-center min-h-[44px] py-1 transition-colors"
              style={{ color: active ? tokens.accent : tokens.textDim }}
            >
              <Icon className="h-5 w-5" />
              <span className="mt-0.5 text-[10px] font-medium truncate max-w-[64px]">
                {item.label}
              </span>
            </button>
          );
        })}
      </nav>

      {/* Persistent Player Bar + Fullscreen Now Playing + Modals */}
      <PlayerBar />
      <NowPlayingSheet />
      <EqualizerModal />
      <AccountsModal />
      <SpotifyTransferModal />
      <RecognizeSongModal />

      {/* Toast Notification */}
      {toast && (
        <div
          role="status"
          className="fixed bottom-32 md:bottom-28 left-1/2 -translate-x-1/2 z-[60] rounded-full border px-4 py-2 text-xs font-medium shadow-2xl backdrop-blur-xl whitespace-nowrap"
          style={{
            backgroundColor: tokens.menu,
            borderColor: tokens.border,
            color: tokens.text,
          }}
        >
          {toast}
        </div>
      )}
    </div>
  );
}
