import { parseDurationText } from './lyrics-parser';
import type { BrowseCard, MoodChip, MusicShelf, Track } from './types';

function runsToText(obj: any): string {
  if (!obj) return '';
  if (typeof obj.simpleText === 'string') return obj.simpleText;
  if (Array.isArray(obj.runs)) return obj.runs.map((r: any) => r?.text || '').join('');
  return '';
}

function bestThumb(thumbnails: any[] | undefined, fallbackVideoId?: string): string {
  if (Array.isArray(thumbnails) && thumbnails.length > 0) {
    const sorted = [...thumbnails].sort((a, b) => (b.width || 0) - (a.width || 0));
    let url: string = sorted[0]?.url || '';
    if (url.startsWith('//')) url = 'https:' + url;
    // Upgrade small googleusercontent thumbs to crisp 544x544 square
    url = url.replace(/=w\d+-h\d+([^&]*)$/, '=w544-h544$1');
    return url;
  }
  if (fallbackVideoId) {
    return `https://i.ytimg.com/vi/${fallbackVideoId}/hqdefault.jpg`;
  }
  return '';
}

function hasExplicitBadge(renderer: any): boolean {
  const badges = renderer?.badges;
  if (!Array.isArray(badges)) return false;
  return badges.some(
    (b: any) =>
      b?.musicInlineBadgeRenderer?.icon?.iconType === 'MUSIC_EXPLICIT_BADGE' ||
      b?.musicInlineBadgeRenderer?.accessibilityData?.accessibilityData?.label === 'Explicit'
  );
}

export function parseResponsiveListItem(item: any): Track | null {
  const r = item?.musicResponsiveListItemRenderer;
  if (!r) return null;

  const videoId =
    r?.playlistItemData?.videoId ||
    r?.overlay?.musicItemThumbnailOverlayRenderer?.content?.musicPlayButtonRenderer?.playNavigationEndpoint?.watchEndpoint
      ?.videoId ||
    r?.navigationEndpoint?.watchEndpoint?.videoId;

  if (!videoId) return null;

  const cols = r.flexColumns || [];
  const title = runsToText(cols[0]?.musicResponsiveListItemFlexColumnRenderer?.text);
  const subRuns = cols[1]?.musicResponsiveListItemFlexColumnRenderer?.text?.runs || [];
  const subParts = subRuns
    .map((x: any) => x?.text || '')
    .join('')
    .split('•')
    .map((s: string) => s.trim())
    .filter(Boolean);

  // Filter out generic type labels like "Song" / "Video"
  const filteredParts = subParts.filter((p: string) => !['Song', 'Video', 'Música', 'Vídeo'].includes(p));
  const artist = filteredParts[0] || 'Unknown Artist';
  let durationText = '';
  let playsText = '';
  let album = '';

  const fixedCols = r.fixedColumns || [];
  for (const fc of fixedCols) {
    const t = runsToText(fc?.musicResponsiveListItemFixedColumnRenderer?.text);
    if (/^\d{1,2}:\d{2}/.test(t)) durationText = t;
  }

  for (const part of filteredParts.slice(1)) {
    if (/^\d{1,2}:\d{2}/.test(part)) durationText = part;
    else if (/plays|views|reprodu/i.test(part)) playsText = part;
    else if (!album) album = part;
  }

  const thumbs = r?.thumbnail?.musicThumbnailRenderer?.thumbnail?.thumbnails;
  const thumbnail = bestThumb(thumbs, videoId);

  return {
    id: videoId,
    title: title || 'Untitled Track',
    artist,
    album: album || undefined,
    durationSec: parseDurationText(durationText) || 210,
    durationText: durationText || '3:30',
    playsText: playsText || undefined,
    thumbnail,
    isExplicit: hasExplicitBadge(r),
  };
}

export function parseTwoRowItem(item: any): { card?: BrowseCard; track?: Track } {
  const r = item?.musicTwoRowItemRenderer;
  if (!r) return {};

  const title = runsToText(r.title);
  const subtitle = runsToText(r.subtitle);
  const thumbs = r?.thumbnailRenderer?.musicThumbnailRenderer?.thumbnail?.thumbnails;
  const watchVideoId = r?.navigationEndpoint?.watchEndpoint?.videoId;
  const browseId = r?.navigationEndpoint?.browseEndpoint?.browseId;
  const pageType =
    r?.navigationEndpoint?.browseEndpoint?.browseEndpointContextSupportedConfigs?.browseEndpointContextMusicConfig
      ?.pageType || '';

  const thumbnail = bestThumb(thumbs, watchVideoId);

  if (watchVideoId && !browseId) {
    const artist = subtitle.split('•')[0]?.trim() || subtitle || 'YouTube Music';
    return {
      track: {
        id: watchVideoId,
        title,
        artist,
        durationSec: 210,
        durationText: '3:30',
        thumbnail,
        isExplicit: hasExplicitBadge(r),
      },
    };
  }

  const kind: BrowseCard['kind'] = pageType.includes('ARTIST')
    ? 'artist'
    : pageType.includes('ALBUM')
      ? 'album'
      : 'playlist';

  return {
    card: {
      id: browseId || watchVideoId || title,
      title,
      subtitle,
      thumbnail,
      kind,
      videoId: watchVideoId,
    },
  };
}

export function parseBrowseResponse(data: any): { chips: MoodChip[]; shelves: MusicShelf[] } {
  const tabs = data?.contents?.singleColumnBrowseResultsRenderer?.tabs || [];
  const sectionList = tabs[0]?.tabRenderer?.content?.sectionListRenderer;
  const rawChips = sectionList?.header?.chipCloudRenderer?.chips || [];

  const chips: MoodChip[] = rawChips
    .map((c: any) => {
      const cr = c?.chipCloudChipRenderer;
      const title = runsToText(cr?.text);
      const nav = cr?.navigationEndpoint?.browseEndpoint;
      if (!title || !nav?.browseId) return null;
      return {
        title,
        browseId: nav.browseId,
        params: nav.params,
        selected: Boolean(cr.isSelected),
      };
    })
    .filter(Boolean);

  const rawSections = sectionList?.contents || [];
  const shelves: MusicShelf[] = [];

  for (let i = 0; i < rawSections.length; i++) {
    const sec = rawSections[i];
    const carousel = sec?.musicCarouselShelfRenderer;
    const shelf = sec?.musicShelfRenderer;
    const target = carousel || shelf;
    if (!target) continue;

    const header =
      target?.header?.musicCarouselShelfBasicHeaderRenderer || target?.header?.musicShelfBasicHeaderRenderer;
    const title = runsToText(header?.title) || runsToText(target?.title) || 'Recommended';
    const contents = target.contents || [];

    const tracks: Track[] = [];
    const cards: BrowseCard[] = [];

    for (const c of contents) {
      if (c?.musicResponsiveListItemRenderer) {
        const t = parseResponsiveListItem(c);
        if (t) tracks.push(t);
      } else if (c?.musicTwoRowItemRenderer) {
        const res = parseTwoRowItem(c);
        if (res.track) tracks.push(res.track);
        if (res.card) cards.push(res.card);
      }
    }

    if (tracks.length > 0 && cards.length === 0) {
      shelves.push({
        id: `shelf-${i}-${title.slice(0, 12)}`,
        title,
        kind: carousel ? 'grid_tracks' : 'list_tracks',
        tracks,
      });
    } else if (cards.length > 0) {
      shelves.push({
        id: `shelf-${i}-${title.slice(0, 12)}`,
        title,
        kind: 'carousel',
        cards,
      });
    }
  }

  return { chips, shelves };
}

export function parseSearchResponse(data: any): {
  topResult?: BrowseCard | Track;
  tracks: Track[];
  cards: BrowseCard[];
} {
  const tabs = data?.contents?.tabbedSearchResultsRenderer?.tabs || [];
  const contents = tabs[0]?.tabRenderer?.content?.sectionListRenderer?.contents || [];
  const tracks: Track[] = [];
  const cards: BrowseCard[] = [];
  let topResult: BrowseCard | Track | undefined;

  for (const sec of contents) {
    const cardShelf = sec?.musicCardShelfRenderer;
    if (cardShelf) {
      const title = runsToText(cardShelf.title);
      const subtitle = runsToText(cardShelf.subtitle);
      const videoId = cardShelf?.onTap?.watchEndpoint?.videoId;
      const browseId = cardShelf?.onTap?.browseEndpoint?.browseId;
      const thumbs = cardShelf?.thumbnail?.musicThumbnailRenderer?.thumbnail?.thumbnails;
      if (videoId) {
        topResult = {
          id: videoId,
          title,
          artist: subtitle.split('•')[1]?.trim() || subtitle.split('•')[0]?.trim() || 'YouTube Music',
          durationSec: 210,
          durationText: '3:30',
          thumbnail: bestThumb(thumbs, videoId),
        };
      } else if (browseId) {
        topResult = {
          id: browseId,
          title,
          subtitle,
          thumbnail: bestThumb(thumbs),
          kind: 'artist',
        };
      }
      if (Array.isArray(cardShelf.contents)) {
        for (const item of cardShelf.contents) {
          const t = parseResponsiveListItem(item);
          if (t) tracks.push(t);
        }
      }
    }

    const ms = sec?.musicShelfRenderer;
    if (ms && Array.isArray(ms.contents)) {
      for (const item of ms.contents) {
        const t = parseResponsiveListItem(item);
        if (t) {
          tracks.push(t);
        } else {
          // Artist / Album / Playlist row
          const r = item?.musicResponsiveListItemRenderer;
          const browseId = r?.navigationEndpoint?.browseEndpoint?.browseId;
          if (r && browseId) {
            const cols = r.flexColumns || [];
            const title = runsToText(cols[0]?.musicResponsiveListItemFlexColumnRenderer?.text);
            const subtitle = runsToText(cols[1]?.musicResponsiveListItemFlexColumnRenderer?.text);
            const thumbs = r?.thumbnail?.musicThumbnailRenderer?.thumbnail?.thumbnails;
            const kind: BrowseCard['kind'] = browseId.startsWith('UC')
              ? 'artist'
              : browseId.startsWith('MPRE')
                ? 'album'
                : 'playlist';
            cards.push({ id: browseId, title, subtitle, thumbnail: bestThumb(thumbs), kind });
          }
        }
      }
    }
  }

  return { topResult, tracks, cards };
}

export function parseNextQueueResponse(data: any): Track[] {
  const contents =
    data?.contents?.singleColumnMusicWatchNextResultsRenderer?.tabbedRenderer?.watchNextTabbedResultsRenderer?.tabs?.[0]
      ?.tabRenderer?.content?.musicQueueRenderer?.content?.playlistPanelRenderer?.contents || [];

  const tracks: Track[] = [];
  for (const item of contents) {
    const r = item?.playlistPanelVideoRenderer;
    if (!r?.videoId) continue;
    const title = runsToText(r.title);
    const artist = runsToText(r.shortBylineText) || runsToText(r.longBylineText) || 'YouTube Music';
    const durationText = runsToText(r.lengthText);
    const thumbs = r?.thumbnail?.thumbnails;
    tracks.push({
      id: r.videoId,
      title,
      artist: artist.split('•')[0]?.trim() || artist,
      durationSec: parseDurationText(durationText) || 210,
      durationText: durationText || '3:30',
      thumbnail: bestThumb(thumbs, r.videoId),
      isExplicit: hasExplicitBadge(r),
    });
  }
  return tracks;
}

export function parsePlaylistDetailResponse(data: any): {
  title: string;
  subtitle: string;
  thumbnail: string;
  tracks: Track[];
} {
  // Supports both twoColumnBrowseResultsRenderer and singleColumnBrowseResultsRenderer
  const twoCol = data?.contents?.twoColumnBrowseResultsRenderer;
  const headerRenderer =
    twoCol?.tabs?.[0]?.tabRenderer?.content?.sectionListRenderer?.contents?.[0]?.musicResponsiveHeaderRenderer ||
    data?.header?.musicDetailHeaderRenderer ||
    data?.header?.musicImmersiveHeaderRenderer;

  const title = runsToText(headerRenderer?.title) || 'Playlist';
  const subtitle = runsToText(headerRenderer?.subtitle) || runsToText(headerRenderer?.secondSubtitle) || '';
  const thumbs =
    headerRenderer?.thumbnail?.musicThumbnailRenderer?.thumbnail?.thumbnails ||
    headerRenderer?.thumbnail?.croppedSquareThumbnailRenderer?.thumbnail?.thumbnails;

  const secContents =
    twoCol?.secondaryContents?.sectionListRenderer?.contents ||
    data?.contents?.singleColumnBrowseResultsRenderer?.tabs?.[0]?.tabRenderer?.content?.sectionListRenderer?.contents ||
    [];

  const tracks: Track[] = [];
  for (const sec of secContents) {
    const shelf = sec?.musicShelfRenderer || sec?.musicPlaylistShelfRenderer;
    if (!shelf?.contents) continue;
    for (const item of shelf.contents) {
      const t = parseResponsiveListItem(item);
      if (t) tracks.push(t);
    }
  }

  return {
    title,
    subtitle,
    thumbnail: bestThumb(thumbs, tracks[0]?.id),
    tracks,
  };
}

/**
 * Curated fallback quick-picks when network/InnerTube is temporarily unreachable.
 */
export const FALLBACK_QUICK_PICKS: Track[] = [
  {
    id: 'kPa7bsKwL-c',
    title: 'Die With A Smile',
    artist: 'Lady Gaga & Bruno Mars',
    album: 'MAYHEM',
    durationSec: 252,
    durationText: '4:12',
    playsText: '1.8B plays',
    thumbnail: 'https://i.ytimg.com/vi/kPa7bsKwL-c/hqdefault.jpg',
  },
  {
    id: 'eVli-tstM5E',
    title: 'Espresso',
    artist: 'Sabrina Carpenter',
    album: "Short n' Sweet",
    durationSec: 175,
    durationText: '2:55',
    playsText: '1.4B plays',
    thumbnail: 'https://i.ytimg.com/vi/eVli-tstM5E/hqdefault.jpg',
    isExplicit: true,
  },
  {
    id: 'V9PVRfjEBTI',
    title: 'BIRDS OF A FEATHER',
    artist: 'Billie Eilish',
    album: 'HIT ME HARD AND SOFT',
    durationSec: 210,
    durationText: '3:30',
    playsText: '1.9B plays',
    thumbnail: 'https://i.ytimg.com/vi/V9PVRfjEBTI/hqdefault.jpg',
  },
  {
    id: 'KEG7b851Ric',
    title: 'Good Luck, Babe!',
    artist: 'Chappell Roan',
    album: 'Single',
    durationSec: 218,
    durationText: '3:38',
    playsText: '920M plays',
    thumbnail: 'https://i.ytimg.com/vi/KEG7b851Ric/hqdefault.jpg',
  },
  {
    id: 'ekr2nIex040',
    title: 'APT.',
    artist: 'ROSÉ & Bruno Mars',
    album: 'rosie',
    durationSec: 170,
    durationText: '2:50',
    playsText: '1.5B plays',
    thumbnail: 'https://i.ytimg.com/vi/ekr2nIex040/hqdefault.jpg',
  },
  {
    id: 'H5v3kku4y6Q',
    title: 'As It Was',
    artist: 'Harry Styles',
    album: "Harry's House",
    durationSec: 167,
    durationText: '2:47',
    playsText: '3.6B plays',
    thumbnail: 'https://i.ytimg.com/vi/H5v3kku4y6Q/hqdefault.jpg',
  },
  {
    id: '4NRXx6U8ABQ',
    title: 'Blinding Lights',
    artist: 'The Weeknd',
    album: 'After Hours',
    durationSec: 200,
    durationText: '3:20',
    playsText: '4.5B plays',
    thumbnail: 'https://i.ytimg.com/vi/4NRXx6U8ABQ/hqdefault.jpg',
  },
  {
    id: 'EkHTsc9PU2A',
    title: 'Abracadabra',
    artist: 'Lady Gaga',
    album: 'MAYHEM',
    durationSec: 223,
    durationText: '3:43',
    playsText: '410M plays',
    thumbnail: 'https://i.ytimg.com/vi/EkHTsc9PU2A/hqdefault.jpg',
  },
];
