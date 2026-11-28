export type AppTab = 'home' | 'explore' | 'search' | 'library' | 'jam' | 'settings' | 'playlist';

export type LibrarySubTab = 'liked' | 'playlists' | 'albums' | 'history' | 'uploads' | 'downloads';

export type SearchFilter = 'all' | 'songs' | 'albums' | 'artists' | 'playlists';

export type RepeatMode = 'off' | 'all' | 'one';

export type ColorMode = 'dark' | 'light' | 'system';

export type AudioQuality = 'opus256' | 'opus130' | 'aac';

export type SupportedLocale = 'en' | 'pt-BR' | 'es';

export interface Track {
  id: string; // YouTube videoId or local:<uuid>
  title: string;
  artist: string;
  album?: string;
  albumId?: string;
  durationSec: number;
  durationText?: string;
  playsText?: string;
  thumbnail: string;
  isExplicit?: boolean;
  isLocal?: boolean;
  isDownloaded?: boolean;
  localMime?: string;
  addedAt?: number;
}

export interface BrowseCard {
  id: string; // browseId or playlistId
  title: string;
  subtitle: string;
  thumbnail: string;
  kind: 'playlist' | 'album' | 'artist' | 'song';
  videoId?: string;
}

export interface MoodChip {
  title: string;
  browseId: string;
  params?: string;
  selected?: boolean;
}

export interface MusicShelf {
  id: string;
  title: string;
  subtitle?: string;
  kind: 'grid_tracks' | 'carousel' | 'list_tracks';
  tracks?: Track[];
  cards?: BrowseCard[];
}

export interface Playlist {
  id: string;
  title: string;
  description?: string;
  cover?: string;
  tracks: Track[];
  keepDownloaded?: boolean;
  createdAt: number;
  updatedAt: number;
}

export interface AccountProfile {
  id: string;
  name: string;
  handle: string;
  avatarColor: string;
  kind: 'local' | 'ytm-cookie';
  ytmCookie?: string;
  isPremium?: boolean;
  channelId?: string;
  createdAt: number;
}

export interface AccountLibraryState {
  likedTracks: Track[];
  playlists: Playlist[];
  savedAlbums: BrowseCard[];
  history: Track[];
  downloadedIds: string[];
  lyricOffsetsMs: Record<string, number>;
}

export interface LyricWord {
  text: string;
  startMs: number;
  endMs: number;
}

export interface LyricLine {
  startMs: number;
  endMs: number;
  text: string;
  romanized?: string;
  translation?: string;
  words?: LyricWord[];
}

export interface LyricsResult {
  provider: 'unison' | 'betterlyrics' | 'lrclib' | 'none';
  syncKind: 'word' | 'line' | 'plain' | 'none';
  lines: LyricLine[];
  plainText?: string;
  curator?: string;
}

export interface EqualizerState {
  enabled: boolean;
  preset: string;
  bands: number[]; // 10 bands in dB (-12 to +12)
  preventClipping: boolean;
}

export interface IntegrationsState {
  discordEnabled: boolean;
  discordStatusText: string;
  lastfmConnected: boolean;
  lastfmUsername: string;
  listenBrainzToken: string;
  listenBrainzUsername: string;
  spotifyConnected: boolean;
}

export interface AppSettings {
  themeId: string;
  colorMode: ColorMode;
  customAccent: string | null;
  themeConfRaw: string;
  animatedBg: boolean;
  bgIntensity: number;
  zoomPercent: number;
  locale: SupportedLocale;
  audioQuality: AudioQuality;
  volumeNormalization: boolean;
  crossfadeSec: number;
  skipSilence: boolean;
  sponsorBlock: boolean;
  hideExplicit: boolean;
  playbackSpeed: number;
  preservePitch: boolean;
  miniPlayerMode: boolean;
  updateChannel: 'stable' | 'nightly';
}

export interface JamParticipant {
  id: string;
  name: string;
  isHost: boolean;
  joinedAt: number;
}

export interface JamRoom {
  code: string;
  hostId: string;
  hostName: string;
  allowGuestControl: boolean;
  allowGuestQueue: boolean;
  currentTrack: Track | null;
  isPlaying: boolean;
  positionSec: number;
  updatedAt: number;
  queue: Track[];
  participants: JamParticipant[];
}

export interface GitHubRelease {
  tag_name: string;
  name: string;
  published_at: string;
  html_url: string;
  body: string;
  prerelease: boolean;
  assets: { name: string; size: number; browser_download_url: string }[];
}

export interface ThemePreset {
  id: string;
  name: string;
  creators?: string[];
  blurb?: string;
  source?: string;
  accent?: string;
  background?: {
    mode?: string;
    solid?: string;
    solid_light?: string;
    intensity?: number;
    saturation?: number;
    speed?: number;
    np_dim?: number;
    scrim?: number;
  };
  lyrics?: {
    font?: string;
    rem?: number;
    dim_alpha?: number;
    past?: number[][];
    upcoming?: number[][];
  };
  cover?: {
    radius?: number;
    shadow?: number;
    shadow_blur?: number;
    spin?: boolean;
    shape?: string;
  };
  now_playing?: {
    title_align?: string;
    title_px?: number;
    artist_px?: number;
    layout?: string;
  };
  chrome?: {
    bar_height?: number;
    bar_radius?: number;
    bar_margin?: number[];
    play_button?: string;
  };
  app?: {
    font?: string;
    page_bg?: string;
    sidebar?: string;
    bar_alpha?: number;
    card_radius?: number;
    thumb_radius?: number;
    panel_radius?: number;
    search_radius?: number;
    text_color?: string;
    text_dim?: string;
    menu_color?: string;
  };
}
