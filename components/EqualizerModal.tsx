'use client';

import React from 'react';
import { X } from 'lucide-react';
import { clampBandGain, EQ_LABELS, EQ_PRESETS } from '@/lib/eq';
import { useApp } from '@/lib/store';

export function EqualizerModal() {
  const { eqOpen, setEqOpen, eq, updateEq, setEqPreset, tokens, t } = useApp();

  if (!eqOpen) return null;

  // Compute SVG polyline points across the 10 bands for the ytm-rs curve preview
  const width = 400;
  const height = 90;
  const points = eq.bands
    .map((db, idx) => {
      const x = 20 + (idx / 9) * (width - 40);
      const y = height / 2 - (db / 12) * (height / 2 - 10);
      return `${x},${y}`;
    })
    .join(' ');

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-sm p-4"
      role="dialog"
      aria-modal="true"
      aria-label={t.equalizer}
    >
      <div
        className="w-full max-w-lg rounded-2xl border p-6 shadow-2xl space-y-5"
        style={{ backgroundColor: tokens.menu, borderColor: tokens.border, color: tokens.text }}
      >
        <div className="flex items-start justify-between gap-4">
          <div>
            <h2 className="text-lg font-bold">{t.equalizer}</h2>
            <p className="text-xs mt-0.5" style={{ color: tokens.textDim }}>
              Shape the sound from deep bass to treble. Only what you hear changes.
            </p>
          </div>
          <div className="flex items-center gap-3">
            <label className="flex items-center gap-2 cursor-pointer text-xs">
              <input
                type="checkbox"
                checked={eq.enabled}
                onChange={(e) => updateEq({ enabled: e.target.checked })}
                aria-label="Enable equalizer"
                className="h-4 w-4 accent-[var(--ytm-accent)]"
              />
              <span>On</span>
            </label>
            <button
              type="button"
              onClick={() => setEqOpen(false)}
              aria-label="Close equalizer"
              className="min-h-[40px] min-w-[40px] flex items-center justify-center rounded-lg hover:bg-white/10"
            >
              <X className="h-5 w-5" />
            </button>
          </div>
        </div>

        {/* Preset dropdown */}
        <div className="flex items-center justify-between gap-4">
          <label htmlFor="eq-preset-select" className="text-sm font-medium">
            Preset
          </label>
          <select
            id="eq-preset-select"
            value={eq.preset}
            onChange={(e) => setEqPreset(e.target.value)}
            className="rounded-lg border px-3 py-2 text-xs font-medium outline-none min-w-[160px]"
            style={{
              backgroundColor: tokens.isLight ? '#f4f4f6' : '#18151d',
              borderColor: tokens.border,
              color: tokens.text,
            }}
          >
            {Object.keys(EQ_PRESETS).map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
            {eq.preset === 'Custom' && <option value="Custom">Custom</option>}
          </select>
        </div>

        {/* Visual EQ Curve */}
        <div
          className="rounded-xl border p-3 overflow-hidden"
          style={{ borderColor: tokens.border, backgroundColor: 'rgba(0,0,0,0.22)' }}
        >
          <svg viewBox={`0 0 ${width} ${height}`} className="w-full h-24" aria-hidden="true">
            <line x1="16" y1={height / 2} x2={width - 16} y2={height / 2} stroke="rgba(255,255,255,0.12)" strokeDasharray="3 3" />
            <polyline
              fill="none"
              stroke={eq.enabled ? tokens.accent : 'rgba(255,255,255,0.3)'}
              strokeWidth="2.5"
              strokeLinejoin="round"
              strokeLinecap="round"
              points={points}
            />
            {eq.bands.map((db, idx) => {
              const x = 20 + (idx / 9) * (width - 40);
              const y = height / 2 - (db / 12) * (height / 2 - 10);
              return (
                <circle
                  key={idx}
                  cx={x}
                  cy={y}
                  r="4"
                  fill={eq.enabled ? '#ffffff' : 'rgba(255,255,255,0.4)'}
                  stroke={tokens.accent}
                  strokeWidth="1.5"
                />
              );
            })}
          </svg>
        </div>

        {/* 10 Band Sliders */}
        <div className="grid grid-cols-10 gap-1.5 pt-1">
          {EQ_LABELS.map((label, idx) => {
            const db = eq.bands[idx] ?? 0;
            return (
              <div key={label} className="flex flex-col items-center gap-1.5">
                <span className="text-[10px] font-mono tabular-nums" style={{ color: tokens.textDim }}>
                  {db > 0 ? `+${db}` : db}
                </span>
                <input
                  type="range"
                  min={-12}
                  max={12}
                  step={0.5}
                  value={db}
                  disabled={!eq.enabled}
                  onChange={(e) => {
                    const next = [...eq.bands];
                    next[idx] = clampBandGain(Number(e.target.value));
                    updateEq({ preset: 'Custom', bands: next });
                  }}
                  aria-label={`${label} Hz band`}
                  className="h-24 w-4 cursor-pointer accent-[var(--ytm-accent)] [writing-mode:vertical-lr] [direction:rtl]"
                />
                <span className="text-[11px] font-mono tabular-nums" style={{ color: tokens.textFaint }}>
                  {label}
                </span>
              </div>
            );
          })}
        </div>

        {/* Prevent clipping toggle */}
        <label
          className="flex items-center justify-between gap-4 rounded-xl border p-3.5 cursor-pointer"
          style={{ borderColor: tokens.border }}
        >
          <div>
            <div className="text-sm font-medium">{t.preventClipping}</div>
            <div className="text-xs" style={{ color: tokens.textDim }}>
              Turn everything down by as much as the bands boost, so loud songs are less likely to crackle.
            </div>
          </div>
          <input
            type="checkbox"
            checked={eq.preventClipping}
            onChange={(e) => updateEq({ preventClipping: e.target.checked })}
            className="h-4 w-4 shrink-0 accent-[var(--ytm-accent)]"
          />
        </label>
      </div>
    </div>
  );
}
