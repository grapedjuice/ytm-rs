import type { EqualizerState } from './types';

export const EQ_FREQUENCIES = [31, 62, 125, 250, 500, 1000, 2000, 4000, 8000, 16000] as const;

export const EQ_LABELS = ['31', '62', '125', '250', '500', '1k', '2k', '4k', '8k', '16k'] as const;

export const EQ_PRESETS: Record<string, number[]> = {
  Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  Rock: [4, 3, 2, 0.5, -1.5, -0.5, 2, 3.5, 4, 4.5],
  Pop: [-1, 1.5, 3, 4, 3, 0, -1, -1, 1.5, 2.5],
  'Bass Boost': [6, 5.5, 4.5, 2.5, 0.5, 0, 0, 0, 0, 0],
  Treble: [0, 0, 0, 0, 0, 1.5, 3, 4.5, 5.5, 6],
  Jazz: [3, 2, 0.5, 1.5, -1, -1, 0, 1.5, 2.5, 3.5],
  Classical: [4, 3, 2, 1, -1, -1, 0, 2, 3, 4],
  Electronic: [5, 4, 1.5, 0, -1.5, 1.5, 1, 2, 4, 5],
  Vocal: [-2, -1.5, -0.5, 2, 4.5, 4, 2.5, 1, 0, -1],
  Acoustic: [3.5, 3, 1.5, 0.5, 1.5, 1, 2, 2.5, 3, 2],
};

export const DEFAULT_EQ_STATE: EqualizerState = {
  enabled: true,
  preset: 'Flat',
  bands: [...EQ_PRESETS.Flat],
  preventClipping: true,
};

/**
 * Clamp each band gain to [-12, +12] dB.
 */
export function clampBandGain(db: number): number {
  if (!Number.isFinite(db)) return 0;
  return Math.max(-12, Math.min(12, Math.round(db * 10) / 10));
}

/**
 * When "Prevent clipping" is enabled (matching ytm-rs audio/limiter.rs),
 * turn everything down by as much as the highest boosted band so loud songs
 * do not distort or crackle.
 */
export function computePreampDb(bands: number[], preventClipping: boolean): number {
  if (!preventClipping || bands.length === 0) return 0;
  const maxBoost = Math.max(0, ...bands);
  return maxBoost > 0 ? -maxBoost : 0;
}

/**
 * Convert dB gain to linear multiplier for Web Audio GainNode.
 */
export function dbToLinearGain(db: number): number {
  return Math.pow(10, db / 20);
}

/**
 * Select a preset and return a clean EqualizerState copy.
 */
export function applyEqPreset(current: EqualizerState, presetName: string): EqualizerState {
  const bands = EQ_PRESETS[presetName];
  if (!bands) return current;
  return {
    ...current,
    preset: presetName,
    bands: [...bands],
  };
}
