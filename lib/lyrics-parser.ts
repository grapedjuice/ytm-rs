import type { LyricLine, LyricWord } from './types';

const LINE_TIME_RE = /\[(\d{1,3}):(\d{2})(?:\.(\d{1,3}))?\]/g;
const WORD_TIME_RE = /<(\d{1,3}):(\d{2})(?:\.(\d{1,3}))?>/g;

function toMs(minStr: string, secStr: string, fracStr?: string): number {
  const min = parseInt(minStr, 10) || 0;
  const sec = parseInt(secStr, 10) || 0;
  let ms = 0;
  if (fracStr) {
    if (fracStr.length === 1) ms = parseInt(fracStr, 10) * 100;
    else if (fracStr.length === 2) ms = parseInt(fracStr, 10) * 10;
    else ms = parseInt(fracStr.slice(0, 3), 10);
  }
  return (min * 60 + sec) * 1000 + ms;
}

/**
 * Parses standard LRC and enhanced word-by-word LRC (<mm:ss.xx>word).
 */
export function parseLrc(lrcText: string, fallbackDurationMs = 240_000): LyricLine[] {
  if (!lrcText || !lrcText.trim()) return [];
  const rawLines = lrcText.split(/\r?\n/);
  const parsed: LyricLine[] = [];

  for (const raw of rawLines) {
    const trimmed = raw.trim();
    if (!trimmed) continue;

    // Collect all [mm:ss.xx] tags at start of line
    const tags: number[] = [];
    LINE_TIME_RE.lastIndex = 0;
    let match: RegExpExecArray | null;
    let lastTagEnd = 0;
    while ((match = LINE_TIME_RE.exec(trimmed)) !== null) {
      // Skip metadata tags like [ar:Artist]
      tags.push(toMs(match[1], match[2], match[3]));
      lastTagEnd = match.index + match[0].length;
    }
    if (tags.length === 0) continue;

    const content = trimmed.slice(lastTagEnd).trim();
    if (!content) continue;

    // Check for enhanced word-level timestamps <mm:ss.xx>
    WORD_TIME_RE.lastIndex = 0;
    const wordMatches = [...content.matchAll(WORD_TIME_RE)];

    for (const startMs of tags) {
      let cleanText = content;
      let words: LyricWord[] | undefined;

      if (wordMatches.length > 0) {
        words = [];
        for (let i = 0; i < wordMatches.length; i++) {
          const wm = wordMatches[i];
          const wStart = toMs(wm[1], wm[2], wm[3]);
          const nextIdx = i + 1 < wordMatches.length ? wordMatches[i + 1].index! : content.length;
          const seg = content.slice(wm.index! + wm[0].length, nextIdx);
          const wEnd =
            i + 1 < wordMatches.length
              ? toMs(wordMatches[i + 1][1], wordMatches[i + 1][2], wordMatches[i + 1][3])
              : wStart + 450;
          if (seg) {
            words.push({ text: seg, startMs: wStart, endMs: Math.max(wStart + 80, wEnd) });
          }
        }
        cleanText = content.replace(WORD_TIME_RE, '').replace(/\s+/g, ' ').trim();
      }

      parsed.push({
        startMs,
        endMs: startMs + 4000,
        text: cleanText,
        words: words && words.length > 0 ? words : undefined,
      });
    }
  }

  parsed.sort((a, b) => a.startMs - b.startMs);

  // Fill accurate endMs from next line's startMs
  for (let i = 0; i < parsed.length; i++) {
    const nextStart = i + 1 < parsed.length ? parsed[i + 1].startMs : Math.max(parsed[i].startMs + 5000, fallbackDurationMs);
    parsed[i].endMs = Math.max(parsed[i].startMs + 300, nextStart);
    if (parsed[i].words && parsed[i].words!.length > 0) {
      const lastWord = parsed[i].words![parsed[i].words!.length - 1];
      lastWord.endMs = Math.max(lastWord.startMs + 120, Math.min(parsed[i].endMs, lastWord.startMs + 1800));
    }
  }

  return parsed;
}

/**
 * Finds the active lyric line index using binary search + per-song timing offset.
 */
export function findActiveLyricIndex(lines: LyricLine[], positionMs: number, offsetMs = 0): number {
  if (!lines || lines.length === 0) return -1;
  const t = positionMs + offsetMs;
  if (t < lines[0].startMs) return -1;

  let lo = 0;
  let hi = lines.length - 1;
  let best = 0;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid].startMs <= t) {
      best = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return best;
}

export function formatTimeSec(sec: number): string {
  if (!Number.isFinite(sec) || sec < 0) return '0:00';
  const total = Math.floor(sec);
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${s.toString().padStart(2, '0')}`;
}

export function parseDurationText(text: string): number {
  if (!text) return 0;
  const parts = text.trim().split(':').map((n) => parseInt(n, 10));
  if (parts.some((p) => Number.isNaN(p))) return 0;
  if (parts.length === 2) return parts[0] * 60 + parts[1];
  if (parts.length === 3) return parts[0] * 3600 + parts[1] * 60 + parts[2];
  return 0;
}
