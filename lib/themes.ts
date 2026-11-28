import presetsJson from './presets.json';
import type { ColorMode, ThemePreset } from './types';

export const DEFAULT_THEME_ID = 'ytm-rs';

const RAW_PRESETS = presetsJson as ThemePreset[];

export function getAllThemes(): ThemePreset[] {
  const rank = (p: ThemePreset) => {
    if (p.id === DEFAULT_THEME_ID) return 0;
    if (p.id === 'classic') return 1;
    return 2;
  };
  return [...RAW_PRESETS].sort((a, b) => {
    const r = rank(a) - rank(b);
    if (r !== 0) return r;
    return a.name.localeCompare(b.name);
  });
}

export function getThemeById(id: string): ThemePreset {
  return RAW_PRESETS.find((p) => p.id === id) || RAW_PRESETS.find((p) => p.id === DEFAULT_THEME_ID) || RAW_PRESETS[0];
}

export interface FileTheme {
  accent?: string;
  background?: string;
  surface?: string;
  menu?: string;
  text?: string;
  textDim?: string;
  textFaint?: string;
}

const HEX_COLOR_RE = /^#([0-9a-fA-F]{6}|[0-9a-fA-F]{3})$/;

export function isValidHexColor(val: string): boolean {
  return HEX_COLOR_RE.test(val.trim());
}

/**
 * Parses a ytm-rs `theme.conf` file (used by wallust / pywal / custom themes).
 */
export function parseThemeConf(raw: string): FileTheme {
  const result: FileTheme = {};
  if (!raw) return result;
  for (const rawLine of raw.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line || line.startsWith('#') || line.startsWith('//') || line.startsWith(';')) continue;
    const sep = line.includes('=') ? '=' : line.includes(':') ? ':' : null;
    if (!sep) continue;
    const idx = line.indexOf(sep);
    const key = line.slice(0, idx).trim().replace(/['"]/g, '').toLowerCase().replace(/_/g, '-');
    const val = line.slice(idx + 1).trim().replace(/^['"]|['",;]+$/g, '');
    if (!isValidHexColor(val)) continue;
    if (key === 'accent') result.accent = val;
    else if (key === 'background' || key === 'bg') result.background = val;
    else if (key === 'surface') result.surface = val;
    else if (key === 'menu') result.menu = val;
    else if (key === 'text' || key === 'foreground' || key === 'fg') result.text = val;
    else if (key === 'text-dim' || key === 'aux-foreground' || key === 'secondary') result.textDim = val;
    else if (key === 'text-faint' || key === 'faint') result.textFaint = val;
  }
  return result;
}

export function exportThemeConf(accent: string, isLight: boolean): string {
  const bg = isLight ? '#f4f4f6' : '#0c0a0e';
  const surface = isLight ? '#ffffff' : '#1c1820';
  const menu = isLight ? '#ffffff' : '#26222a';
  const text = isLight ? '#141218' : '#f3eff7';
  const textDim = isLight ? '#555060' : '#b2acba';
  const textFaint = isLight ? '#868090' : '#7a7384';
  return [
    '# ytm-rs theme.conf — one "name = #rrggbb" per line.',
    `accent = ${accent}`,
    `text = ${text}`,
    `text-dim = ${textDim}`,
    `text-faint = ${textFaint}`,
    `# background = ${bg}`,
    `# surface = ${surface}`,
    `# menu = ${menu}`,
  ].join('\n');
}

export interface ResolvedThemeTokens {
  isLight: boolean;
  bg: string;
  surface: string;
  menu: string;
  text: string;
  textDim: string;
  textFaint: string;
  accent: string;
  onAccent: string;
  border: string;
  cardRadius: number;
  panelRadius: number;
  barRadius: number;
  searchRadius: number;
  coverRadius: number;
  isSpinningVinyl: boolean;
  isSplitCover: boolean;
  bgMode: 'kawarp' | 'accent_gradient' | 'solid' | 'cover_fullbleed' | 'cover_static';
  npTitleAlign: 'left' | 'center';
}

function hexLuminance(hex: string): number {
  const clean = hex.replace('#', '');
  const full = clean.length === 3 ? clean.split('').map((c) => c + c).join('') : clean;
  const r = parseInt(full.slice(0, 2), 16) || 0;
  const g = parseInt(full.slice(2, 4), 16) || 0;
  const b = parseInt(full.slice(4, 6), 16) || 0;
  return 0.299 * r + 0.587 * g + 0.114 * b;
}

export function resolveThemeTokens(params: {
  themeId: string;
  colorMode: ColorMode;
  systemPrefersLight?: boolean;
  customAccent?: string | null;
  themeConfRaw?: string;
  coverDominantHex?: string;
}): ResolvedThemeTokens {
  const preset = getThemeById(params.themeId);
  const fileTheme = params.themeConfRaw ? parseThemeConf(params.themeConfRaw) : {};

  let isLight = params.colorMode === 'light';
  if (params.colorMode === 'system') {
    isLight = Boolean(params.systemPrefersLight);
  }
  if (fileTheme.background) {
    isLight = hexLuminance(fileTheme.background) > 140;
  }

  let accent = '#ff3048';
  if (fileTheme.accent) {
    accent = fileTheme.accent;
  } else if (params.customAccent && isValidHexColor(params.customAccent)) {
    accent = params.customAccent;
  } else if (preset.accent === 'cover') {
    accent = params.coverDominantHex || '#8b5cf6';
  } else if (preset.accent === 'system') {
    accent = '#60a5fa';
  } else if (preset.accent && isValidHexColor(preset.accent)) {
    // Classic white accents on dark presets become high-contrast slate in light mode
    if (isLight && preset.accent.toLowerCase() === '#ffffff') {
      accent = '#18181b';
    } else {
      accent = preset.accent;
    }
  } else if (params.coverDominantHex) {
    accent = params.coverDominantHex;
  }

  const onAccent = hexLuminance(accent) > 160 ? '#0e0c10' : '#ffffff';

  const bg = fileTheme.background
    ? fileTheme.background
    : isLight
      ? preset.background?.solid_light || '#f4f4f6'
      : preset.background?.solid || '#0c0a0e';

  const surface = fileTheme.surface
    ? fileTheme.surface
    : isLight
      ? 'rgba(255, 255, 255, 0.88)'
      : 'rgba(26, 22, 30, 0.78)';

  const menu = fileTheme.menu
    ? fileTheme.menu
    : isLight
      ? '#ffffff'
      : preset.app?.menu_color || '#26222a';

  const text = fileTheme.text
    ? fileTheme.text
    : isLight
      ? '#141218'
      : preset.app?.text_color || '#f3eff7';

  const textDim = fileTheme.textDim
    ? fileTheme.textDim
    : isLight
      ? '#524d5c'
      : preset.app?.text_dim || '#b2acba';

  const textFaint = fileTheme.textFaint
    ? fileTheme.textFaint
    : isLight
      ? '#837d8e'
      : '#7b7485';

  const border = isLight ? 'rgba(15, 15, 20, 0.08)' : 'rgba(255, 255, 255, 0.09)';

  const rawMode = preset.background?.mode;
  const bgMode: ResolvedThemeTokens['bgMode'] =
    rawMode === 'accent_gradient' ||
    rawMode === 'cover_fullbleed' ||
    rawMode === 'cover_static' ||
    rawMode === 'solid'
      ? rawMode
      : preset.background?.solid && !rawMode
        ? 'solid'
        : 'kawarp';

  const isSpinningVinyl =
    preset.id === 'spinning-record' || preset.cover?.spin === true || preset.cover?.shape === 'circle';
  const isSplitCover = preset.id === 'recover-theme';

  return {
    isLight,
    bg,
    surface,
    menu,
    text,
    textDim,
    textFaint,
    accent,
    onAccent,
    border,
    cardRadius: preset.app?.card_radius ?? 8,
    panelRadius: preset.app?.panel_radius ?? 14,
    barRadius: preset.chrome?.bar_radius ?? 18,
    searchRadius: preset.app?.search_radius ?? 21,
    coverRadius: isSpinningVinyl ? 9999 : preset.cover?.radius ?? 12,
    isSpinningVinyl,
    isSplitCover,
    bgMode,
    npTitleAlign: preset.now_playing?.title_align === 'center' ? 'center' : 'left',
  };
}
