'use client';

import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { HybridAudioEngine } from './audio-engine';
import { applyEqPreset, DEFAULT_EQ_STATE } from './eq';
import { getTranslations, type Translations } from './i18n';
import { FALLBACK_QUICK_PICKS } from './innertube-parser';
import {
  deleteAudioRecord,
  getAudioRecord,
  listAudioRecords,
  saveAudioRecord,
} from './offline-db';
import { DEFAULT_THEME_ID, resolveThemeTokens, type ResolvedThemeTokens } from './themes';
import type {
  AccountLibraryState,
  AccountProfile,
  AppSettings,
  AppTab,
  BrowseCard,
  EqualizerState,
  IntegrationsState,
  JamRoom,
  LibrarySubTab,
  Playlist,
  RepeatMode,
  Track,
} from './types';

const STORAGE_KEY = 'ytm_rs_app_state_v1';

const DEFAULT_SETTINGS: AppSettings = {
  themeId: DEFAULT_THEME_ID,
  colorMode: 'dark',
  customAccent: null,
  themeConfRaw: '',
  animatedBg: true,
  bgIntensity: 0.85,
  zoomPercent: 100,
  locale: 'en',
  audioQuality: 'opus256',
  volumeNormalization: true,
  crossfadeSec: 0,
  skipSilence: false,
  sponsorBlock: true,
  hideExplicit: false,
  playbackSpeed: 1,
  preservePitch: true,
  miniPlayerMode: false,
  updateChannel: 'stable',
};

const DEFAULT_INTEGRATIONS: IntegrationsState = {
  discordEnabled: false,
  discordStatusText: 'Listening on ytm-rs Android',
  lastfmConnected: false,
  lastfmUsername: '',
  listenBrainzToken: '',
  listenBrainzUsername: '',
  spotifyConnected: false,
};

const DEFAULT_ACCOUNT: AccountProfile = {
  id: 'default-local',
  name: 'Guest',
  handle: '@local',
  avatarColor: '#ff3048',
  kind: 'local',
  createdAt: 1732800000000,
};

const EMPTY_LIBRARY: AccountLibraryState = {
  likedTracks: [],
  playlists: [
    {
      id: 'pl-favorites',
      title: 'Quick Mix',
      description: 'Saved tracks ready to play anytime.',
      tracks: FALLBACK_QUICK_PICKS.slice(0, 4),
      createdAt: 1732800000000,
      updatedAt: 1732800000000,
    },
  ],
  savedAlbums: [],
  history: [],
  downloadedIds: [],
  lyricOffsetsMs: {},
};

interface PersistedData {
  accounts: AccountProfile[];
  activeAccountId: string;
  libraries: Record<string, AccountLibraryState>;
  settings: AppSettings;
  eq: EqualizerState;
  integrations: IntegrationsState;
  volume: number;
}

interface NavEntry {
  tab: AppTab;
  playlistId?: string;
  librarySubTab?: LibrarySubTab;
}

interface AppContextValue {
  // Navigation
  activeTab: AppTab;
  selectedPlaylistId: string | null;
  librarySubTab: LibrarySubTab;
  setLibrarySubTab: (sub: LibrarySubTab) => void;
  navigate: (tab: AppTab, opts?: { playlistId?: string; librarySubTab?: LibrarySubTab }) => void;
  goBack: () => void;
  goForward: () => void;
  canGoBack: boolean;
  canGoForward: boolean;
  searchQuery: string;
  setSearchQuery: (q: string) => void;
  findInListQuery: string;
  setFindInListQuery: (q: string) => void;
  findBarOpen: boolean;
  setFindBarOpen: (open: boolean) => void;

  // Modals & sheets
  nowPlayingOpen: boolean;
  setNowPlayingOpen: (open: boolean) => void;
  eqOpen: boolean;
  setEqOpen: (open: boolean) => void;
  accountsOpen: boolean;
  setAccountsOpen: (open: boolean) => void;
  spotifyOpen: boolean;
  setSpotifyOpen: (open: boolean) => void;
  recognizeOpen: boolean;
  setRecognizeOpen: (open: boolean) => void;
  sidebarCollapsed: boolean;
  setSidebarCollapsed: (v: boolean) => void;

  // Accounts & library
  accounts: AccountProfile[];
  activeAccount: AccountProfile;
  library: AccountLibraryState;
  uploads: Track[];
  downloads: Track[];
  switchAccount: (id: string) => void;
  addLocalAccount: (name: string) => void;
  connectYtmAccount: (name: string, cookie: string, isPremium: boolean) => void;
  removeAccount: (id: string) => void;
  isLiked: (trackId: string) => boolean;
  toggleLike: (track: Track) => void;
  toggleSaveAlbum: (card: BrowseCard) => void;
  createPlaylist: (title: string, description?: string, initialTracks?: Track[]) => Playlist;
  updatePlaylist: (id: string, patch: Partial<Playlist>) => void;
  deletePlaylist: (id: string) => void;
  addTrackToPlaylist: (playlistId: string, track: Track) => void;
  reorderPlaylistTrack: (playlistId: string, fromIdx: number, toIdx: number) => void;
  removeTrackFromPlaylist: (playlistId: string, trackId: string) => void;
  uploadLocalFiles: (files: FileList | File[]) => Promise<void>;
  deleteUpload: (id: string) => Promise<void>;
  downloadTrackOffline: (track: Track) => Promise<void>;
  removeOfflineDownload: (id: string) => Promise<void>;
  setTrackLyricOffset: (trackId: string, offsetMs: number) => void;

  // Playback
  currentTrack: Track | null;
  queue: Track[];
  isPlaying: boolean;
  positionSec: number;
  durationSec: number;
  volume: number;
  shuffle: boolean;
  smartShuffle: boolean;
  repeat: RepeatMode;
  autoplay: boolean;
  videoMode: boolean;
  setVideoMode: (v: boolean) => void;
  abLoop: { a: number | null; b: number | null };
  setAbLoopPoint: (which: 'a' | 'b' | 'clear') => void;
  sleepTimerRemainingMin: number | null;
  setSleepTimer: (minutes: number | null) => void;
  playTrack: (track: Track, newQueue?: Track[]) => Promise<void>;
  togglePlay: () => void;
  nextTrack: () => void;
  prevTrack: () => void;
  seekTo: (sec: number) => void;
  setVolume: (v: number) => void;
  toggleShuffle: () => void;
  toggleSmartShuffle: () => void;
  cycleRepeat: () => void;
  setAutoplay: (v: boolean) => void;
  addToQueue: (track: Track, playNext?: boolean) => void;
  removeFromQueue: (index: number) => void;
  reorderQueue: (fromIdx: number, toIdx: number) => void;
  ensureYouTubeIframe: (containerId: string) => void;
  getSpectrumBytes: (target: Uint8Array<ArrayBuffer>) => boolean;

  // Theme & Settings
  settings: AppSettings;
  updateSettings: (patch: Partial<AppSettings>) => void;
  tokens: ResolvedThemeTokens;
  t: Translations;
  eq: EqualizerState;
  updateEq: (patch: Partial<EqualizerState>) => void;
  setEqPreset: (name: string) => void;
  integrations: IntegrationsState;
  updateIntegrations: (patch: Partial<IntegrationsState>) => void;

  // Jam
  jamRoom: JamRoom | null;
  jamParticipantId: string;
  createJam: (name: string) => Promise<void>;
  joinJam: (code: string, name: string) => Promise<boolean>;
  leaveJam: () => Promise<void>;
  updateJamPermissions: (patch: { allowGuestControl?: boolean; allowGuestQueue?: boolean }) => Promise<void>;

  // Toast
  toast: string | null;
  showToast: (msg: string) => void;
}

const AppContext = createContext<AppContextValue | null>(null);

export function AppProvider({ children }: { children: React.ReactNode }) {
  const [hydrated, setHydrated] = useState(false);

  // Navigation history
  const [navStack, setNavStack] = useState<NavEntry[]>([{ tab: 'home', librarySubTab: 'liked' }]);
  const [navIndex, setNavIndex] = useState(0);
  const currentNav = navStack[navIndex] || { tab: 'home', librarySubTab: 'liked' };

  const [searchQuery, setSearchQuery] = useState('');
  const [findInListQuery, setFindInListQuery] = useState('');
  const [findBarOpen, setFindBarOpen] = useState(false);

  // Modals
  const [nowPlayingOpen, setNowPlayingOpen] = useState(false);
  const [eqOpen, setEqOpen] = useState(false);
  const [accountsOpen, setAccountsOpen] = useState(false);
  const [spotifyOpen, setSpotifyOpen] = useState(false);
  const [recognizeOpen, setRecognizeOpen] = useState(false);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);

  // Persisted core data
  const [accounts, setAccounts] = useState<AccountProfile[]>([DEFAULT_ACCOUNT]);
  const [activeAccountId, setActiveAccountId] = useState<string>(DEFAULT_ACCOUNT.id);
  const [libraries, setLibraries] = useState<Record<string, AccountLibraryState>>({
    [DEFAULT_ACCOUNT.id]: EMPTY_LIBRARY,
  });
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [eq, setEq] = useState<EqualizerState>(DEFAULT_EQ_STATE);
  const [integrations, setIntegrations] = useState<IntegrationsState>(DEFAULT_INTEGRATIONS);
  const [volume, setVolumeState] = useState(0.85);
  const [systemPrefersLight, setSystemPrefersLight] = useState(false);

  // Offline / uploads from IndexedDB
  const [uploads, setUploads] = useState<Track[]>([]);
  const [downloads, setDownloads] = useState<Track[]>([]);

  // Playback state
  const [currentTrack, setCurrentTrack] = useState<Track | null>(FALLBACK_QUICK_PICKS[0]);
  const [queue, setQueue] = useState<Track[]>(FALLBACK_QUICK_PICKS);
  const [isPlaying, setIsPlaying] = useState(false);
  const [positionSec, setPositionSec] = useState(0);
  const [durationSec, setDurationSec] = useState(FALLBACK_QUICK_PICKS[0].durationSec);
  const [shuffle, setShuffle] = useState(false);
  const [smartShuffle, setSmartShuffle] = useState(false);
  const [repeat, setRepeat] = useState<RepeatMode>('off');
  const [autoplay, setAutoplay] = useState(true);
  const [videoMode, setVideoMode] = useState(false);
  const [abLoop, setAbLoop] = useState<{ a: number | null; b: number | null }>({ a: null, b: null });
  const [sleepTimerRemainingMin, setSleepTimerRemainingMin] = useState<number | null>(null);

  // Jam state
  const [jamRoom, setJamRoom] = useState<JamRoom | null>(null);
  const [jamParticipantId] = useState(() => `user-${Math.random().toString(36).slice(2, 9)}`);

  // Toast
  const [toast, setToast] = useState<string | null>(null);
  const toastTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const showToast = useCallback((msg: string) => {
    setToast(msg);
    if (toastTimerRef.current) clearTimeout(toastTimerRef.current);
    toastTimerRef.current = setTimeout(() => setToast(null), 3200);
  }, []);

  // Engine instance
  const engineRef = useRef<HybridAudioEngine | null>(null);
  useEffect(() => {
    if (!engineRef.current) {
      engineRef.current = new HybridAudioEngine();
    }
  }, []);

  const ensureYouTubeIframe = useCallback((containerId: string) => {
    if (!engineRef.current && typeof window !== 'undefined') {
      engineRef.current = new HybridAudioEngine();
    }
    engineRef.current?.ensureYouTubeIframe(containerId);
  }, []);

  const getSpectrumBytes = useCallback((target: Uint8Array<ArrayBuffer>): boolean => {
    return engineRef.current?.getSpectrumBytes(target) ?? false;
  }, []);

  // Load persisted data once on mount (deferred via microtask to avoid sync setState in effect)
  useEffect(() => {
    const timer = setTimeout(() => {
      try {
        const raw = localStorage.getItem(STORAGE_KEY);
        if (raw) {
          const parsed = JSON.parse(raw) as Partial<PersistedData>;
          if (Array.isArray(parsed.accounts) && parsed.accounts.length > 0) setAccounts(parsed.accounts);
          if (parsed.activeAccountId) setActiveAccountId(parsed.activeAccountId);
          if (parsed.libraries) setLibraries(parsed.libraries);
          if (parsed.settings) setSettings({ ...DEFAULT_SETTINGS, ...parsed.settings });
          if (parsed.eq) setEq({ ...DEFAULT_EQ_STATE, ...parsed.eq });
          if (parsed.integrations) setIntegrations({ ...DEFAULT_INTEGRATIONS, ...parsed.integrations });
          if (typeof parsed.volume === 'number') setVolumeState(parsed.volume);
        }
      } catch {
        // ignore corrupted storage
      }
      if (typeof window !== 'undefined' && window.matchMedia) {
        setSystemPrefersLight(window.matchMedia('(prefers-color-scheme: light)').matches);
      }
      setHydrated(true);
    }, 0);

    let mq: MediaQueryList | undefined;
    const listener = (e: MediaQueryListEvent) => setSystemPrefersLight(e.matches);
    if (typeof window !== 'undefined' && window.matchMedia) {
      mq = window.matchMedia('(prefers-color-scheme: light)');
      mq.addEventListener('change', listener);
    }
    return () => {
      clearTimeout(timer);
      mq?.removeEventListener('change', listener);
    };
  }, []);

  // Load IndexedDB uploads & downloads
  const refreshOfflineRecords = useCallback(async () => {
    const all = await listAudioRecords();
    setUploads(all.filter((r) => r.kind === 'upload').map((r) => r.track));
    setDownloads(all.filter((r) => r.kind === 'download').map((r) => r.track));
  }, []);

  useEffect(() => {
    const timer = setTimeout(() => {
      void refreshOfflineRecords();
    }, 0);
    return () => clearTimeout(timer);
  }, [refreshOfflineRecords]);

  // Persist changes
  useEffect(() => {
    if (!hydrated) return;
    try {
      const data: PersistedData = {
        accounts,
        activeAccountId,
        libraries,
        settings,
        eq,
        integrations,
        volume,
      };
      localStorage.setItem(STORAGE_KEY, JSON.stringify(data));
    } catch {
      // storage quota exceeded
    }
  }, [hydrated, accounts, activeAccountId, libraries, settings, eq, integrations, volume]);

  const activeAccount = useMemo(
    () => accounts.find((a) => a.id === activeAccountId) || accounts[0] || DEFAULT_ACCOUNT,
    [accounts, activeAccountId]
  );

  const library = useMemo(
    () => libraries[activeAccount.id] || EMPTY_LIBRARY,
    [libraries, activeAccount.id]
  );

  const tokens = useMemo(
    () =>
      resolveThemeTokens({
        themeId: settings.themeId,
        colorMode: settings.colorMode,
        systemPrefersLight,
        customAccent: settings.customAccent,
        themeConfRaw: settings.themeConfRaw,
      }),
    [settings.themeId, settings.colorMode, systemPrefersLight, settings.customAccent, settings.themeConfRaw]
  );

  // Sync CSS variables + html.dark class whenever theme tokens change
  useEffect(() => {
    if (typeof document === 'undefined') return;
    const root = document.documentElement;
    if (tokens.isLight) root.classList.remove('dark');
    else root.classList.add('dark');

    root.style.setProperty('--ytm-bg', tokens.bg);
    root.style.setProperty('--ytm-surface', tokens.surface);
    root.style.setProperty('--ytm-menu', tokens.menu);
    root.style.setProperty('--ytm-text', tokens.text);
    root.style.setProperty('--ytm-text-dim', tokens.textDim);
    root.style.setProperty('--ytm-text-faint', tokens.textFaint);
    root.style.setProperty('--ytm-accent', tokens.accent);
    root.style.setProperty('--ytm-on-accent', tokens.onAccent);
    root.style.setProperty('--ytm-border', tokens.border);
    root.style.setProperty('--ytm-card-radius', `${tokens.cardRadius}px`);
    root.style.setProperty('--ytm-panel-radius', `${tokens.panelRadius}px`);
    root.style.setProperty('--ytm-bar-radius', `${tokens.barRadius}px`);
    root.style.setProperty('--ytm-search-radius', `${tokens.searchRadius}px`);
    root.style.setProperty('--ytm-cover-radius', `${tokens.coverRadius}px`);
    root.style.fontSize = `${(16 * settings.zoomPercent) / 100}px`;
  }, [tokens, settings.zoomPercent]);

  const t = useMemo(() => getTranslations(settings.locale), [settings.locale]);

  const updateLibrary = useCallback(
    (updater: (prev: AccountLibraryState) => AccountLibraryState) => {
      setLibraries((prev) => {
        const cur = prev[activeAccount.id] || EMPTY_LIBRARY;
        return { ...prev, [activeAccount.id]: updater(cur) };
      });
    },
    [activeAccount.id]
  );

  // Navigation helpers
  const navigate = useCallback(
    (tab: AppTab, opts?: { playlistId?: string; librarySubTab?: LibrarySubTab }) => {
      setNavStack((prev) => {
        const nextEntry: NavEntry = {
          tab,
          playlistId: opts?.playlistId,
          librarySubTab: opts?.librarySubTab || currentNav.librarySubTab || 'liked',
        };
        const sliced = prev.slice(0, navIndex + 1);
        return [...sliced, nextEntry];
      });
      setNavIndex((i) => i + 1);
      setFindBarOpen(false);
      setFindInListQuery('');
    },
    [navIndex, currentNav.librarySubTab]
  );

  const setLibrarySubTab = useCallback((sub: LibrarySubTab) => {
    setNavStack((prev) => prev.map((e, idx) => (idx === navIndex ? { ...e, librarySubTab: sub } : e)));
  }, [navIndex]);

  const goBack = useCallback(() => {
    setNavIndex((i) => Math.max(0, i - 1));
  }, []);

  const goForward = useCallback(() => {
    setNavIndex((i) => Math.min(navStack.length - 1, i + 1));
  }, [navStack.length]);

  // Scrobble helper
  const scrobbleTrack = useCallback(
    (track: Track, mode: 'playing_now' | 'single') => {
      if (!integrations.listenBrainzToken) return;
      fetch('/api/integrations/scrobble', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          service: 'listenbrainz',
          token: integrations.listenBrainzToken,
          title: track.title,
          artist: track.artist,
          album: track.album,
          mode,
        }),
      }).catch(() => {});
    },
    [integrations.listenBrainzToken]
  );

  // Play track
  const playTrack = useCallback(
    async (track: Track, newQueue?: Track[]) => {
      setCurrentTrack(track);
      setPositionSec(0);
      setDurationSec(track.durationSec || 210);
      setAbLoop({ a: null, b: null });

      if (newQueue && newQueue.length > 0) {
        const filtered = settings.hideExplicit ? newQueue.filter((x) => !x.isExplicit) : newQueue;
        setQueue(filtered.length > 0 ? filtered : [track]);
      } else if (!queue.some((q) => q.id === track.id)) {
        setQueue((prev) => [track, ...prev]);
      }

      // Add to history
      updateLibrary((lib) => ({
        ...lib,
        history: [track, ...lib.history.filter((h) => h.id !== track.id)].slice(0, 60),
      }));

      setIsPlaying(true);

      // Check local/offline blob first
      const engine = engineRef.current;
      if (engine) {
        let blobUrl: string | undefined;
        let directUrl: string | undefined;
        const offlineRec = await getAudioRecord(track.id);
        if (offlineRec?.blob) {
          blobUrl = URL.createObjectURL(offlineRec.blob);
        } else if (!track.isLocal) {
          try {
            const headers: Record<string, string> = { 'Content-Type': 'application/json' };
            if (activeAccount.ytmCookie) headers['x-ytm-cookie'] = activeAccount.ytmCookie;
            const sRes = await fetch('/api/ytm/stream', {
              method: 'POST',
              headers,
              body: JSON.stringify({ videoId: track.id, quality: settings.audioQuality }),
            });
            const sData = await sRes.json();
            if (sData.mode === 'direct' && sData.proxyUrl) {
              directUrl = sData.proxyUrl;
            }
          } catch {
            // fallback to iframe
          }
        }

        await engine.loadTrack({
          track,
          blobUrl,
          directUrl,
          autoPlay: true,
          volume,
          playbackRate: settings.playbackSpeed,
          preservePitch: settings.preservePitch,
        });
        engine.applyEqualizer(eq);
      }

      scrobbleTrack(track, 'playing_now');

      // Fetch Song Radio if queue is short and autoplay is on
      if (autoplay && !track.isLocal && (!newQueue || newQueue.length <= 1)) {
        fetch('/api/ytm/next', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ videoId: track.id, hl: settings.locale }),
        })
          .then((r) => r.json())
          .then((d) => {
            if (Array.isArray(d.tracks) && d.tracks.length > 0) {
              setQueue((prev) => {
                const seen = new Set(prev.map((x) => x.id));
                const extras = (d.tracks as Track[]).filter(
                  (x) => !seen.has(x.id) && (!settings.hideExplicit || !x.isExplicit)
                );
                return [...prev, ...extras].slice(0, 40);
              });
            }
          })
          .catch(() => {});
      }

      // Sync Jam if host
      if (jamRoom && (jamRoom.hostId === jamParticipantId || jamRoom.allowGuestControl)) {
        fetch('/api/jam', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({
            action: 'sync',
            code: jamRoom.code,
            participantId: jamParticipantId,
            currentTrack: track,
            isPlaying: true,
            positionSec: 0,
          }),
        }).catch(() => {});
      }
    },
    [
      activeAccount.ytmCookie,
      autoplay,
      eq,
      jamParticipantId,
      jamRoom,
      queue,
      scrobbleTrack,
      settings.audioQuality,
      settings.hideExplicit,
      settings.locale,
      settings.playbackSpeed,
      settings.preservePitch,
      updateLibrary,
      volume,
    ]
  );

  const nextTrack = useCallback(() => {
    if (!currentTrack || queue.length === 0) return;
    if (repeat === 'one') {
      engineRef.current?.seekTo(0);
      engineRef.current?.play();
      setPositionSec(0);
      return;
    }
    const idx = queue.findIndex((t) => t.id === currentTrack.id);
    if (shuffle) {
      const pool = queue.filter((t) => t.id !== currentTrack.id);
      if (pool.length > 0) {
        const pick = pool[Math.floor(Math.random() * pool.length)];
        playTrack(pick);
        return;
      }
    }
    const nextIdx = idx + 1;
    if (nextIdx < queue.length) {
      playTrack(queue[nextIdx]);
    } else if (repeat === 'all' && queue.length > 0) {
      playTrack(queue[0]);
    } else {
      setIsPlaying(false);
      engineRef.current?.pause();
    }
  }, [currentTrack, playTrack, queue, repeat, shuffle]);

  const prevTrack = useCallback(() => {
    if (positionSec > 4) {
      engineRef.current?.seekTo(0);
      setPositionSec(0);
      return;
    }
    if (!currentTrack || queue.length === 0) return;
    const idx = queue.findIndex((t) => t.id === currentTrack.id);
    const prevIdx = idx > 0 ? idx - 1 : queue.length - 1;
    playTrack(queue[prevIdx]);
  }, [currentTrack, playTrack, positionSec, queue]);

  const togglePlay = useCallback(() => {
    const nextState = !isPlaying;
    setIsPlaying(nextState);
    if (nextState) engineRef.current?.play();
    else engineRef.current?.pause();

    if (jamRoom && (jamRoom.hostId === jamParticipantId || jamRoom.allowGuestControl)) {
      fetch('/api/jam', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          action: 'sync',
          code: jamRoom.code,
          participantId: jamParticipantId,
          isPlaying: nextState,
          positionSec,
        }),
      }).catch(() => {});
    }
  }, [isPlaying, jamParticipantId, jamRoom, positionSec]);

  const seekTo = useCallback((sec: number) => {
    setPositionSec(sec);
    engineRef.current?.seekTo(sec);
  }, []);

  // Wire engine callbacks + Media Session API for Android lockscreen
  useEffect(() => {
    const engine = engineRef.current;
    if (!engine) return;
    engine.onTimeUpdate = (cur, dur) => {
      setPositionSec(cur);
      if (dur > 0) setDurationSec(dur);
    };
    engine.onPlayStateChange = (playing) => {
      setIsPlaying(playing);
    };
    engine.onEnded = () => {
      nextTrack();
    };
  }, [nextTrack]);

  // A-B Repeat loop enforcement + simulated progress fallback if iframe hasn't loaded in headless env
  useEffect(() => {
    if (!isPlaying) return;
    const timer = setInterval(() => {
      if (abLoop.a !== null && abLoop.b !== null && abLoop.b > abLoop.a && positionSec >= abLoop.b) {
        seekTo(abLoop.a);
      }
    }, 300);
    return () => clearInterval(timer);
  }, [abLoop.a, abLoop.b, isPlaying, positionSec, seekTo]);

  // Android lockscreen MediaSession integration
  useEffect(() => {
    if (typeof navigator === 'undefined' || !('mediaSession' in navigator) || !currentTrack) return;
    try {
      navigator.mediaSession.metadata = new MediaMetadata({
        title: currentTrack.title,
        artist: currentTrack.artist,
        album: currentTrack.album || 'ytm-rs Music',
        artwork: currentTrack.thumbnail
          ? [{ src: currentTrack.thumbnail, sizes: '512x512', type: 'image/jpeg' }]
          : [],
      });
      navigator.mediaSession.playbackState = isPlaying ? 'playing' : 'paused';
      navigator.mediaSession.setActionHandler('play', () => togglePlay());
      navigator.mediaSession.setActionHandler('pause', () => togglePlay());
      navigator.mediaSession.setActionHandler('previoustrack', () => prevTrack());
      navigator.mediaSession.setActionHandler('nexttrack', () => nextTrack());
      navigator.mediaSession.setActionHandler('seekto', (details) => {
        if (typeof details.seekTime === 'number') seekTo(details.seekTime);
      });
    } catch {
      // ignore unsupported MediaSession actions
    }
  }, [currentTrack, isPlaying, nextTrack, prevTrack, seekTo, togglePlay]);

  // Sleep timer countdown
  useEffect(() => {
    if (sleepTimerRemainingMin === null) return;
    if (sleepTimerRemainingMin <= 0) {
      const pauseTimer = setTimeout(() => {
        setIsPlaying(false);
        engineRef.current?.pause();
        setSleepTimerRemainingMin(null);
        showToast('Sleep timer ended — playback paused.');
      }, 0);
      return () => clearTimeout(pauseTimer);
    }
    const id = setTimeout(() => {
      setSleepTimerRemainingMin((m) => (m !== null ? m - 1 : null));
    }, 60_000);
    return () => clearTimeout(id);
  }, [sleepTimerRemainingMin, showToast]);

  // Ctrl+F Find shortcut
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
        if (currentNav.tab === 'library' || currentNav.tab === 'playlist' || currentNav.tab === 'search') {
          e.preventDefault();
          setFindBarOpen((o) => !o);
        }
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'm') {
        e.preventDefault();
        setSettings((s) => ({ ...s, miniPlayerMode: !s.miniPlayerMode }));
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [currentNav.tab]);

  // Jam live polling sync
  useEffect(() => {
    if (!jamRoom?.code) return;
    const code = jamRoom.code;
    const interval = setInterval(async () => {
      try {
        const res = await fetch(`/api/jam?code=${encodeURIComponent(code)}`);
        if (!res.ok) return;
        const data = await res.json();
        if (data.room) {
          const r = data.room as JamRoom;
          setJamRoom(r);
          if (r.hostId !== jamParticipantId && r.currentTrack && r.currentTrack.id !== currentTrack?.id) {
            playTrack(r.currentTrack);
          }
        }
      } catch {
        // ignore transient poll error
      }
    }, 2500);
    return () => clearInterval(interval);
  }, [jamRoom?.code, jamParticipantId, currentTrack?.id, playTrack]);

  // Account actions
  const switchAccount = useCallback(
    (id: string) => {
      setActiveAccountId(id);
      const found = accounts.find((a) => a.id === id);
      if (found) showToast(`Switched to ${found.name}`);
    },
    [accounts, showToast]
  );

  const addLocalAccount = useCallback(
    (name: string) => {
      const clean = name.trim();
      if (!clean) return;
      const colors = ['#ff3048', '#3b82f6', '#10b981', '#f59e0b', '#ec4899', '#8b5cf6'];
      const id = `local-${Date.now()}`;
      const newAcc: AccountProfile = {
        id,
        name: clean,
        handle: `@${clean.toLowerCase().replace(/[^a-z0-9]/g, '') || 'user'}`,
        avatarColor: colors[accounts.length % colors.length],
        kind: 'local',
        createdAt: Date.now(),
      };
      setAccounts((prev) => [...prev, newAcc]);
      setLibraries((prev) => ({ ...prev, [id]: { ...EMPTY_LIBRARY, playlists: [] } }));
      setActiveAccountId(id);
      showToast(`Account "${clean}" added`);
    },
    [accounts.length, showToast]
  );

  const connectYtmAccount = useCallback(
    (name: string, cookie: string, isPremium: boolean) => {
      const clean = name.trim() || 'YouTube Music';
      const id = `ytm-${Date.now()}`;
      const newAcc: AccountProfile = {
        id,
        name: clean,
        handle: isPremium ? 'YouTube Premium' : 'YouTube Music',
        avatarColor: '#ff0000',
        kind: 'ytm-cookie',
        ytmCookie: cookie.trim(),
        isPremium,
        createdAt: Date.now(),
      };
      setAccounts((prev) => [...prev, newAcc]);
      setLibraries((prev) => ({ ...prev, [id]: { ...EMPTY_LIBRARY } }));
      setActiveAccountId(id);
      showToast(`Connected YouTube Music account "${clean}"`);
    },
    [showToast]
  );

  const removeAccount = useCallback(
    (id: string) => {
      if (accounts.length <= 1) return;
      setAccounts((prev) => prev.filter((a) => a.id !== id));
      if (activeAccountId === id) {
        const remaining = accounts.find((a) => a.id !== id);
        if (remaining) setActiveAccountId(remaining.id);
      }
    },
    [accounts, activeAccountId]
  );

  // Library actions
  const isLiked = useCallback(
    (trackId: string) => library.likedTracks.some((t) => t.id === trackId),
    [library.likedTracks]
  );

  const toggleLike = useCallback(
    (track: Track) => {
      const exists = library.likedTracks.some((t) => t.id === track.id);
      updateLibrary((lib) => ({
        ...lib,
        likedTracks: exists
          ? lib.likedTracks.filter((t) => t.id !== track.id)
          : [{ ...track, addedAt: Date.now() }, ...lib.likedTracks],
      }));
      showToast(exists ? 'Removed from Liked songs' : 'Added to Liked songs');
    },
    [library.likedTracks, showToast, updateLibrary]
  );

  const toggleSaveAlbum = useCallback(
    (card: BrowseCard) => {
      const exists = library.savedAlbums.some((a) => a.id === card.id);
      updateLibrary((lib) => ({
        ...lib,
        savedAlbums: exists ? lib.savedAlbums.filter((a) => a.id !== card.id) : [card, ...lib.savedAlbums],
      }));
      showToast(exists ? 'Removed from Albums' : 'Saved to Library › Albums');
    },
    [library.savedAlbums, showToast, updateLibrary]
  );

  const createPlaylist = useCallback(
    (title: string, description = '', initialTracks: Track[] = []): Playlist => {
      const pl: Playlist = {
        id: `pl-${Date.now()}`,
        title: title.trim() || 'Untitled Playlist',
        description,
        cover: initialTracks[0]?.thumbnail,
        tracks: initialTracks,
        createdAt: Date.now(),
        updatedAt: Date.now(),
      };
      updateLibrary((lib) => ({ ...lib, playlists: [pl, ...lib.playlists] }));
      showToast(`Playlist "${pl.title}" created`);
      return pl;
    },
    [showToast, updateLibrary]
  );

  const updatePlaylist = useCallback(
    (id: string, patch: Partial<Playlist>) => {
      updateLibrary((lib) => ({
        ...lib,
        playlists: lib.playlists.map((p) => (p.id === id ? { ...p, ...patch, updatedAt: Date.now() } : p)),
      }));
    },
    [updateLibrary]
  );

  const deletePlaylist = useCallback(
    (id: string) => {
      updateLibrary((lib) => ({
        ...lib,
        playlists: lib.playlists.filter((p) => p.id !== id),
      }));
      showToast('Playlist deleted');
    },
    [showToast, updateLibrary]
  );

  const addTrackToPlaylist = useCallback(
    (playlistId: string, track: Track) => {
      updateLibrary((lib) => ({
        ...lib,
        playlists: lib.playlists.map((p) => {
          if (p.id !== playlistId) return p;
          if (p.tracks.some((x) => x.id === track.id)) return p;
          return { ...p, tracks: [...p.tracks, track], updatedAt: Date.now() };
        }),
      }));
      showToast(`Added "${track.title}" to playlist`);
    },
    [showToast, updateLibrary]
  );

  const reorderPlaylistTrack = useCallback(
    (playlistId: string, fromIdx: number, toIdx: number) => {
      updateLibrary((lib) => ({
        ...lib,
        playlists: lib.playlists.map((p) => {
          if (p.id !== playlistId) return p;
          const copy = [...p.tracks];
          const [moved] = copy.splice(fromIdx, 1);
          if (!moved) return p;
          copy.splice(toIdx, 0, moved);
          return { ...p, tracks: copy, updatedAt: Date.now() };
        }),
      }));
    },
    [updateLibrary]
  );

  const removeTrackFromPlaylist = useCallback(
    (playlistId: string, trackId: string) => {
      updateLibrary((lib) => ({
        ...lib,
        playlists: lib.playlists.map((p) =>
          p.id === playlistId
            ? { ...p, tracks: p.tracks.filter((x) => x.id !== trackId), updatedAt: Date.now() }
            : p
        ),
      }));
    },
    [updateLibrary]
  );

  const uploadLocalFiles = useCallback(
    async (files: FileList | File[]) => {
      const list = Array.from(files);
      const valid = list.filter((f) => /\.(mp3|m4a|flac|ogg|wav|aac|opus)$/i.test(f.name));
      if (valid.length === 0) {
        showToast('Supported audio formats: mp3, m4a, flac, ogg, wav');
        return;
      }
      for (const file of valid) {
        const cleanTitle = file.name.replace(/\.[^.]+$/, '');
        const track: Track = {
          id: `local:${Date.now()}-${Math.random().toString(36).slice(2, 6)}`,
          title: cleanTitle,
          artist: activeAccount.name,
          album: 'Uploads',
          durationSec: 180,
          durationText: '3:00',
          thumbnail: '',
          isLocal: true,
          localMime: file.type || 'audio/mpeg',
          addedAt: Date.now(),
        };
        await saveAudioRecord({ id: track.id, track, blob: file, kind: 'upload', savedAt: Date.now() });
      }
      await refreshOfflineRecords();
      showToast(`Uploaded ${valid.length} song(s) to Library › Uploads`);
    },
    [activeAccount.name, refreshOfflineRecords, showToast]
  );

  const deleteUpload = useCallback(
    async (id: string) => {
      await deleteAudioRecord(id);
      await refreshOfflineRecords();
      showToast('Removed uploaded song');
    },
    [refreshOfflineRecords, showToast]
  );

  const downloadTrackOffline = useCallback(
    async (track: Track) => {
      // Save track metadata + offline stream cache if direct stream is available
      let blob = new Blob([JSON.stringify({ id: track.id, title: track.title, artist: track.artist })], {
        type: 'application/json',
      });
      try {
        const headers: Record<string, string> = { 'Content-Type': 'application/json' };
        if (activeAccount.ytmCookie) headers['x-ytm-cookie'] = activeAccount.ytmCookie;
        const sRes = await fetch('/api/ytm/stream', {
          method: 'POST',
          headers,
          body: JSON.stringify({ videoId: track.id, quality: 'aac' }),
        });
        const sData = await sRes.json();
        if (sData.mode === 'direct' && sData.proxyUrl) {
          const audioRes = await fetch(sData.proxyUrl);
          if (audioRes.ok) {
            blob = await audioRes.blob();
          }
        }
      } catch {
        // Store offline track metadata entry
      }
      const savedTrack: Track = { ...track, isDownloaded: true, addedAt: Date.now() };
      await saveAudioRecord({ id: track.id, track: savedTrack, blob, kind: 'download', savedAt: Date.now() });
      updateLibrary((lib) => ({
        ...lib,
        downloadedIds: lib.downloadedIds.includes(track.id)
          ? lib.downloadedIds
          : [track.id, ...lib.downloadedIds],
      }));
      await refreshOfflineRecords();
      showToast(`Saved "${track.title}" to Library › Downloads`);
    },
    [activeAccount.ytmCookie, refreshOfflineRecords, showToast, updateLibrary]
  );

  const removeOfflineDownload = useCallback(
    async (id: string) => {
      await deleteAudioRecord(id);
      updateLibrary((lib) => ({
        ...lib,
        downloadedIds: lib.downloadedIds.filter((x) => x !== id),
      }));
      await refreshOfflineRecords();
      showToast('Removed offline download');
    },
    [refreshOfflineRecords, showToast, updateLibrary]
  );

  const setTrackLyricOffset = useCallback(
    (trackId: string, offsetMs: number) => {
      updateLibrary((lib) => ({
        ...lib,
        lyricOffsetsMs: { ...lib.lyricOffsetsMs, [trackId]: offsetMs },
      }));
    },
    [updateLibrary]
  );

  // Playback controls
  const setVolume = useCallback((v: number) => {
    const clamped = Math.max(0, Math.min(1, v));
    setVolumeState(clamped);
    engineRef.current?.setVolume(clamped);
  }, []);

  const toggleShuffle = useCallback(() => setShuffle((s) => !s), []);

  const toggleSmartShuffle = useCallback(async () => {
    const next = !smartShuffle;
    setSmartShuffle(next);
    if (next && currentTrack && !currentTrack.isLocal) {
      try {
        const res = await fetch('/api/ytm/next', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ videoId: currentTrack.id }),
        });
        const data = await res.json();
        if (Array.isArray(data.tracks)) {
          setQueue((prev) => {
            const existing = new Set(prev.map((x) => x.id));
            const similar = (data.tracks as Track[]).filter((x) => !existing.has(x.id)).slice(0, 6);
            return [...prev, ...similar];
          });
          showToast('Smart Shuffle mixed similar tracks into queue');
        }
      } catch {
        // ignore
      }
    }
  }, [currentTrack, showToast, smartShuffle]);

  const cycleRepeat = useCallback(() => {
    setRepeat((r) => (r === 'off' ? 'all' : r === 'all' ? 'one' : 'off'));
  }, []);

  const setAbLoopPoint = useCallback(
    (which: 'a' | 'b' | 'clear') => {
      if (which === 'clear') {
        setAbLoop({ a: null, b: null });
        showToast('A-B repeat cleared');
      } else if (which === 'a') {
        setAbLoop((prev) => ({ ...prev, a: positionSec }));
        showToast(`Loop point A set at ${Math.floor(positionSec)}s`);
      } else {
        setAbLoop((prev) => ({ a: prev.a ?? 0, b: positionSec }));
        showToast(`Loop point B set at ${Math.floor(positionSec)}s`);
      }
    },
    [positionSec, showToast]
  );

  const setSleepTimer = useCallback(
    (minutes: number | null) => {
      setSleepTimerRemainingMin(minutes);
      showToast(minutes ? `Sleep timer set for ${minutes} min` : 'Sleep timer cancelled');
    },
    [showToast]
  );

  const addToQueue = useCallback(
    (track: Track, playNext = false) => {
      setQueue((prev) => {
        const filtered = prev.filter((x) => x.id !== track.id);
        if (playNext && currentTrack) {
          const idx = filtered.findIndex((x) => x.id === currentTrack.id);
          const copy = [...filtered];
          copy.splice(idx + 1, 0, track);
          return copy;
        }
        return [...filtered, track];
      });
      showToast(playNext ? `Playing "${track.title}" next` : `Added "${track.title}" to queue`);
    },
    [currentTrack, showToast]
  );

  const removeFromQueue = useCallback((index: number) => {
    setQueue((prev) => prev.filter((_, i) => i !== index));
  }, []);

  const reorderQueue = useCallback((fromIdx: number, toIdx: number) => {
    setQueue((prev) => {
      const copy = [...prev];
      const [moved] = copy.splice(fromIdx, 1);
      if (!moved) return prev;
      copy.splice(toIdx, 0, moved);
      return copy;
    });
  }, []);

  const updateSettings = useCallback((patch: Partial<AppSettings>) => {
    setSettings((prev) => {
      const next = { ...prev, ...patch };
      if (patch.playbackSpeed !== undefined || patch.preservePitch !== undefined) {
        engineRef.current?.setPlaybackRate(next.playbackSpeed, next.preservePitch);
      }
      return next;
    });
  }, []);

  const updateEq = useCallback((patch: Partial<EqualizerState>) => {
    setEq((prev) => {
      const next = { ...prev, ...patch };
      engineRef.current?.applyEqualizer(next);
      return next;
    });
  }, []);

  const setEqPreset = useCallback((name: string) => {
    setEq((prev) => {
      const next = applyEqPreset(prev, name);
      engineRef.current?.applyEqualizer(next);
      return next;
    });
  }, []);

  const updateIntegrations = useCallback((patch: Partial<IntegrationsState>) => {
    setIntegrations((prev) => ({ ...prev, ...patch }));
  }, []);

  // Jam actions
  const createJam = useCallback(
    async (name: string) => {
      const res = await fetch('/api/jam', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          action: 'create',
          participantId: jamParticipantId,
          name,
          currentTrack,
          isPlaying,
          positionSec,
          queue,
        }),
      });
      const data = await res.json();
      if (data.room) {
        setJamRoom(data.room);
        showToast(`Jam started! Code: ${data.room.code}`);
      }
    },
    [currentTrack, isPlaying, jamParticipantId, positionSec, queue, showToast]
  );

  const joinJam = useCallback(
    async (code: string, name: string): Promise<boolean> => {
      const res = await fetch('/api/jam', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          action: 'join',
          code: code.trim().toUpperCase(),
          participantId: jamParticipantId,
          name,
        }),
      });
      const data = await res.json();
      if (res.ok && data.room) {
        const room = data.room as JamRoom;
        setJamRoom(room);
        if (room.currentTrack) {
          playTrack(room.currentTrack, room.queue);
        }
        showToast(`Joined Jam ${room.code}`);
        return true;
      }
      showToast(data.error || 'Could not join Jam');
      return false;
    },
    [jamParticipantId, playTrack, showToast]
  );

  const leaveJam = useCallback(async () => {
    if (!jamRoom) return;
    await fetch('/api/jam', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        action: 'leave',
        code: jamRoom.code,
        participantId: jamParticipantId,
      }),
    }).catch(() => {});
    setJamRoom(null);
    showToast('Left Jam');
  }, [jamParticipantId, jamRoom, showToast]);

  const updateJamPermissions = useCallback(
    async (patch: { allowGuestControl?: boolean; allowGuestQueue?: boolean }) => {
      if (!jamRoom) return;
      const res = await fetch('/api/jam', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          action: 'sync',
          code: jamRoom.code,
          participantId: jamParticipantId,
          ...patch,
        }),
      });
      const data = await res.json();
      if (data.room) setJamRoom(data.room);
    },
    [jamParticipantId, jamRoom]
  );

  const value: AppContextValue = {
    activeTab: currentNav.tab,
    selectedPlaylistId: currentNav.playlistId || null,
    librarySubTab: currentNav.librarySubTab || 'liked',
    setLibrarySubTab,
    navigate,
    goBack,
    goForward,
    canGoBack: navIndex > 0,
    canGoForward: navIndex < navStack.length - 1,
    searchQuery,
    setSearchQuery,
    findInListQuery,
    setFindInListQuery,
    findBarOpen,
    setFindBarOpen,
    nowPlayingOpen,
    setNowPlayingOpen,
    eqOpen,
    setEqOpen,
    accountsOpen,
    setAccountsOpen,
    spotifyOpen,
    setSpotifyOpen,
    recognizeOpen,
    setRecognizeOpen,
    sidebarCollapsed,
    setSidebarCollapsed,
    accounts,
    activeAccount,
    library,
    uploads,
    downloads,
    switchAccount,
    addLocalAccount,
    connectYtmAccount,
    removeAccount,
    isLiked,
    toggleLike,
    toggleSaveAlbum,
    createPlaylist,
    updatePlaylist,
    deletePlaylist,
    addTrackToPlaylist,
    reorderPlaylistTrack,
    removeTrackFromPlaylist,
    uploadLocalFiles,
    deleteUpload,
    downloadTrackOffline,
    removeOfflineDownload,
    setTrackLyricOffset,
    currentTrack,
    queue,
    isPlaying,
    positionSec,
    durationSec,
    volume,
    shuffle,
    smartShuffle,
    repeat,
    autoplay,
    videoMode,
    setVideoMode,
    abLoop,
    setAbLoopPoint,
    sleepTimerRemainingMin,
    setSleepTimer,
    playTrack,
    togglePlay,
    nextTrack,
    prevTrack,
    seekTo,
    setVolume,
    toggleShuffle,
    toggleSmartShuffle,
    cycleRepeat,
    setAutoplay,
    addToQueue,
    removeFromQueue,
    reorderQueue,
    ensureYouTubeIframe,
    getSpectrumBytes,
    settings,
    updateSettings,
    tokens,
    t,
    eq,
    updateEq,
    setEqPreset,
    integrations,
    updateIntegrations,
    jamRoom,
    jamParticipantId,
    createJam,
    joinJam,
    leaveJam,
    updateJamPermissions,
    toast,
    showToast,
  };

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}

export function useApp(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error('useApp must be used inside AppProvider');
  return ctx;
}
