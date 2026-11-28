import type { SupportedLocale } from './types';

export interface Translations {
  home: string;
  explore: string;
  library: string;
  listenTogether: string;
  settings: string;
  searchPlaceholder: string;
  recognizeSong: string;
  quickPicks: string;
  signIn: string;
  signInPrompt: string;
  accounts: string;
  switchAccount: string;
  addAccount: string;
  likedSongs: string;
  playlists: string;
  albums: string;
  history: string;
  uploads: string;
  downloads: string;
  upNext: string;
  lyrics: string;
  equalizer: string;
  miniPlayer: string;
  installAndroid: string;
  startJam: string;
  joinJam: string;
  yourName: string;
  hostJam: string;
  hostJamDesc: string;
  joinJamDesc: string;
  start: string;
  join: string;
  appearance: string;
  audioPlayback: string;
  connections: string;
  language: string;
  aboutUpdates: string;
  themes30: string;
  lightMode: string;
  darkMode: string;
  systemMode: string;
  preventClipping: string;
  hideExplicit: string;
  sponsorBlock: string;
  songMode: string;
  videoMode: string;
  findInList: string;
  newPlaylist: string;
  uploadAudio: string;
  spotifyTransfer: string;
  noLyrics: string;
  offlineMode: string;
}

const EN: Translations = {
  home: 'Home',
  explore: 'Explore',
  library: 'Library',
  listenTogether: 'Listen together',
  settings: 'Settings',
  searchPlaceholder: 'Search songs, albums, artists',
  recognizeSong: 'Recognize song',
  quickPicks: 'Quick picks',
  signIn: 'Sign in',
  signInPrompt: 'Sign in to see your playlists',
  accounts: 'Accounts',
  switchAccount: 'Switch account',
  addAccount: 'Add account',
  likedSongs: 'Liked songs',
  playlists: 'Playlists',
  albums: 'Albums',
  history: 'History',
  uploads: 'Uploads',
  downloads: 'Downloads',
  upNext: 'Up next',
  lyrics: 'Lyrics',
  equalizer: 'Equalizer',
  miniPlayer: 'Mini player',
  installAndroid: 'Install App',
  startJam: 'Start a jam',
  joinJam: 'Join a jam',
  yourName: 'Your name',
  hostJam: 'Host a jam',
  hostJamDesc: 'You get a code and a link to share. You control playback.',
  joinJamDesc: 'Type the code from the host, or open the link they shared.',
  start: 'Start',
  join: 'Join',
  appearance: 'Appearance',
  audioPlayback: 'Audio & Playback',
  connections: 'Connections',
  language: 'Language',
  aboutUpdates: 'About & Updates',
  themes30: 'Themes (30 presets)',
  lightMode: 'Light',
  darkMode: 'Dark',
  systemMode: 'System',
  preventClipping: 'Prevent clipping',
  hideExplicit: 'Hide explicit songs',
  sponsorBlock: 'Skip non-music parts (SponsorBlock)',
  songMode: 'Song',
  videoMode: 'Video',
  findInList: 'Find in list',
  newPlaylist: 'New playlist',
  uploadAudio: 'Upload audio files',
  spotifyTransfer: 'Transfer from Spotify',
  noLyrics: 'No synced lyrics found for this track.',
  offlineMode: 'Offline Mode — Cached songs available in Library.',
};

const PT_BR: Translations = {
  home: 'Início',
  explore: 'Explorar',
  library: 'Biblioteca',
  listenTogether: 'Ouvir juntos',
  settings: 'Configurações',
  searchPlaceholder: 'Buscar músicas, álbuns, artistas',
  recognizeSong: 'Reconhecer música',
  quickPicks: 'Escolhas rápidas',
  signIn: 'Entrar',
  signInPrompt: 'Entre para ver suas playlists',
  accounts: 'Contas',
  switchAccount: 'Trocar conta',
  addAccount: 'Adicionar conta',
  likedSongs: 'Músicas curtidas',
  playlists: 'Playlists',
  albums: 'Álbuns',
  history: 'Histórico',
  uploads: 'Envios',
  downloads: 'Downloads',
  upNext: 'A seguir',
  lyrics: 'Letras',
  equalizer: 'Equalizador',
  miniPlayer: 'Mini player',
  installAndroid: 'Instalar App',
  startJam: 'Iniciar uma jam',
  joinJam: 'Entrar em uma jam',
  yourName: 'Seu nome',
  hostJam: 'Hospedar uma jam',
  hostJamDesc: 'Você recebe um código e um link para compartilhar. Você controla a reprodução.',
  joinJamDesc: 'Digite o código do anfitrião ou abra o link compartilhado.',
  start: 'Iniciar',
  join: 'Entrar',
  appearance: 'Aparência',
  audioPlayback: 'Áudio e Reprodução',
  connections: 'Conexões',
  language: 'Idioma',
  aboutUpdates: 'Sobre e Atualizações',
  themes30: 'Temas (30 estilos)',
  lightMode: 'Claro',
  darkMode: 'Escuro',
  systemMode: 'Sistema',
  preventClipping: 'Evitar distorção (clipping)',
  hideExplicit: 'Ocultar músicas explícitas',
  sponsorBlock: 'Pular partes sem música (SponsorBlock)',
  songMode: 'Música',
  videoMode: 'Vídeo',
  findInList: 'Filtrar na lista',
  newPlaylist: 'Nova playlist',
  uploadAudio: 'Enviar arquivos de áudio',
  spotifyTransfer: 'Transferir do Spotify',
  noLyrics: 'Nenhuma letra sincronizada encontrada para esta faixa.',
  offlineMode: 'Modo Offline — Músicas salvas disponíveis na Biblioteca.',
};

const ES: Translations = {
  home: 'Inicio',
  explore: 'Explorar',
  library: 'Biblioteca',
  listenTogether: 'Escuchar juntos',
  settings: 'Ajustes',
  searchPlaceholder: 'Buscar canciones, álbumes, artistas',
  recognizeSong: 'Reconocer canción',
  quickPicks: 'Selección rápida',
  signIn: 'Iniciar sesión',
  signInPrompt: 'Inicia sesión para ver tus playlists',
  accounts: 'Cuentas',
  switchAccount: 'Cambiar cuenta',
  addAccount: 'Agregar cuenta',
  likedSongs: 'Me gusta',
  playlists: 'Playlists',
  albums: 'Álbumes',
  history: 'Historial',
  uploads: 'Subidas',
  downloads: 'Descargas',
  upNext: 'A continuación',
  lyrics: 'Letras',
  equalizer: 'Ecualizador',
  miniPlayer: 'Mini reproductor',
  installAndroid: 'Instalar App',
  startJam: 'Iniciar una jam',
  joinJam: 'Unirse a una jam',
  yourName: 'Tu nombre',
  hostJam: 'Crear una jam',
  hostJamDesc: 'Obtienes un código y un enlace para compartir. Tú controlas la reproducción.',
  joinJamDesc: 'Escribe el código del anfitrión o abre el enlace compartido.',
  start: 'Iniciar',
  join: 'Unirse',
  appearance: 'Apariencia',
  audioPlayback: 'Audio y Reproducción',
  connections: 'Conexiones',
  language: 'Idioma',
  aboutUpdates: 'Acerca y Actualizaciones',
  themes30: 'Temas (30 estilos)',
  lightMode: 'Claro',
  darkMode: 'Oscuro',
  systemMode: 'Sistema',
  preventClipping: 'Evitar saturación',
  hideExplicit: 'Ocultar canciones explícitas',
  sponsorBlock: 'Saltar partes sin música (SponsorBlock)',
  songMode: 'Canción',
  videoMode: 'Video',
  findInList: 'Buscar en la lista',
  newPlaylist: 'Nueva playlist',
  uploadAudio: 'Subir archivos de audio',
  spotifyTransfer: 'Transferir desde Spotify',
  noLyrics: 'No se encontraron letras sincronizadas.',
  offlineMode: 'Modo Sin Conexión — Canciones guardadas disponibles.',
};

const DICTS: Record<SupportedLocale, Translations> = {
  en: EN,
  'pt-BR': PT_BR,
  es: ES,
};

export function getTranslations(locale: SupportedLocale): Translations {
  return DICTS[locale] || EN;
}
