// Covers, and the page's colors from them.

const SIZE = 32;
const BUCKETS = 24;

/** The cover's address, `px` wide where its host can resize it. */
export function cover(track, px) {
  const best = track.thumbs.reduce((a, b) => ((b.width || 0) > (a?.width || 0) ? b : a), null);
  if (!best) return `https://i.ytimg.com/vi/${track.id}/${px > 320 ? 'hqdefault' : 'mqdefault'}.jpg`;
  // A video's larger stills have black bars above and below.
  if (px <= 320 && /^https:\/\/i\d*\.ytimg\.com\/vi/.test(best.url)) return `https://i.ytimg.com/vi/${track.id}/mqdefault.jpg`;
  return best.url.replace(/=w\d+-h\d+/, `=w${px}-h${px}`);
}

function toHsl(r, g, b) {
  const max = Math.max(r, g, b) / 255;
  const min = Math.min(r, g, b) / 255;
  const l = (max + min) / 2;
  const d = max - min;
  if (!d) return [0, 0, l];
  const s = d / (1 - Math.abs(2 * l - 1));
  const [R, G, B] = [r / 255, g / 255, b / 255];
  const h = max === R ? ((G - B) / d + 6) % 6 : max === G ? (B - R) / d + 2 : (R - G) / d + 4;
  return [h * 60, s, l];
}

/**
 * The cover's two main hues from its RGBA pixels, each with how colorful it is (0 to 1),
 * strongest first. Empty for a grey one.
 */
export function hues(pixels) {
  const buckets = Array.from({ length: BUCKETS }, () => ({ x: 0, y: 0, s: 0, weight: 0 }));
  for (let i = 0; i < pixels.length; i += 4) {
    const [h, s, l] = toHsl(pixels[i], pixels[i + 1], pixels[i + 2]);
    // Near black or white, a hue is noise.
    const weight = s * (1 - Math.abs(2 * l - 1));
    if (weight < 0.08) continue;
    const b = buckets[Math.floor(h / (360 / BUCKETS)) % BUCKETS];
    const rad = (h * Math.PI) / 180;
    b.x += Math.cos(rad) * weight;
    b.y += Math.sin(rad) * weight;
    b.s += s * weight;
    b.weight += weight;
  }
  const hue = (b) => ((Math.atan2(b.y, b.x) * 180) / Math.PI + 360) % 360;
  const apart = (a, b) => Math.abs(((hue(a) - hue(b) + 540) % 360) - 180);
  const enough = (pixels.length / 4) * 0.01;
  const [first, ...rest] = buckets.filter((b) => b.weight > enough).sort((a, b) => b.weight - a.weight);
  if (!first) return [];
  const second = rest.find((b) => apart(first, b) > 35 && b.weight > first.weight * 0.15);
  return [first, second].filter(Boolean).map((b) => ({ hue: Math.round(hue(b)), sat: Math.min(1, b.s / b.weight) }));
}

function toRgb(h, s, l) {
  const a = s * Math.min(l, 1 - l);
  return [0, 8, 4].map((n) => {
    const k = (n + h / 30) % 12;
    return Math.round(255 * (l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1))));
  });
}

/** How light a color looks (WCAG's relative luminance, 0 to 1). */
export function luminance(rgb) {
  const [r, g, b] = rgb.map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** A hue at the first lightness that `fits`: at one HSL lightness, yellow looks far lighter than blue. */
function shade(hue, sat, from, step, fits) {
  let l = from;
  while (!fits(luminance(toRgb(hue, sat, l))) && l > 0 && l < 1) l += step;
  return `rgb(${toRgb(hue, sat, l).join(' ')})`;
}

/** Text stays readable (4.5:1) on backdrops this dark, and an accent this light on them. */
const BACKDROP_MAX = 0.032;
const ACCENT_MIN = 0.45;

/** The page's colors for a cover: two for the backdrop and an accent, or null for a grey one. */
export function palette(pixels) {
  const [a, b = a] = hues(pixels);
  if (!a) return null;
  const dark = (v) => v <= BACKDROP_MAX;
  return {
    one: shade(a.hue, Math.min(a.sat, 0.5), 0.24, -0.01, dark),
    two: shade(b.hue, Math.min(b.sat, 0.55), 0.19, -0.01, dark),
    accent: shade(a.hue, Math.min(Math.max(a.sat, 0.5), 0.9), 0.72, 0.01, (v) => v >= ACCENT_MIN),
  };
}

/** Reads the colors of the cover at `src`: null when it can't be read. */
export async function colorsOf(src) {
  const img = new Image();
  img.crossOrigin = 'anonymous';
  img.src = src;
  try {
    await img.decode();
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = SIZE;
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    ctx.drawImage(img, 0, 0, SIZE, SIZE);
    return palette(ctx.getImageData(0, 0, SIZE, SIZE).data);
  } catch {
    return null;
  }
}
