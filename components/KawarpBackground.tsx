'use client';

import React from 'react';
import { useApp } from '@/lib/store';

export function KawarpBackground({ fullScreen = false }: { fullScreen?: boolean }) {
  const { currentTrack, settings, tokens } = useApp();
  const coverUrl = currentTrack?.thumbnail;
  const animated = settings.animatedBg && tokens.bgMode === 'kawarp';

  if (tokens.bgMode === 'solid' || !settings.animatedBg) {
    return (
      <div
        aria-hidden="true"
        className="pointer-events-none fixed inset-0 -z-10 transition-colors duration-500"
        style={{ backgroundColor: tokens.bg }}
      />
    );
  }

  if (tokens.bgMode === 'accent_gradient') {
    return (
      <div
        aria-hidden="true"
        className="pointer-events-none fixed inset-0 -z-10 transition-colors duration-500"
        style={{
          backgroundColor: tokens.bg,
          backgroundImage: `radial-gradient(circle at 20% 20%, ${tokens.accent}33, transparent 55%), radial-gradient(circle at 80% 80%, ${tokens.accent}22, transparent 50%)`,
        }}
      />
    );
  }

  return (
    <div
      aria-hidden="true"
      className="pointer-events-none fixed inset-0 -z-10 overflow-hidden transition-colors duration-500"
      style={{ backgroundColor: tokens.bg }}
    >
      {coverUrl && (
        <>
          <div
            className={`absolute -top-24 -left-24 h-72 w-72 rounded-full bg-cover bg-center blur-2xl will-change-transform ${
              animated ? 'kawarp-blob-a' : ''
            }`}
            style={{
              backgroundImage: `url("${coverUrl}")`,
              transform: 'scale(2.1)',
              opacity: fullScreen ? (tokens.isLight ? 0.28 : 0.5) : tokens.isLight ? 0.16 : 0.24,
              ['--kawarp-duration' as string]: '26s',
            }}
          />
          <div
            className={`absolute -bottom-24 -right-24 h-72 w-72 rounded-full bg-cover bg-center blur-2xl will-change-transform ${
              animated ? 'kawarp-blob-b' : ''
            }`}
            style={{
              backgroundImage: `url("${coverUrl}")`,
              transform: 'scale(2.2)',
              opacity: fullScreen ? (tokens.isLight ? 0.18 : 0.34) : tokens.isLight ? 0.1 : 0.16,
              ['--kawarp-duration' as string]: '34s',
            }}
          />
        </>
      )}
      <div
        className="absolute inset-0"
        style={{
          background: tokens.isLight
            ? 'linear-gradient(180deg, rgba(244,244,246,0.68) 0%, rgba(244,244,246,0.9) 100%)'
            : fullScreen
              ? 'linear-gradient(180deg, rgba(12,10,14,0.38) 0%, rgba(12,10,14,0.72) 100%)'
              : 'linear-gradient(180deg, rgba(12,10,14,0.58) 0%, rgba(12,10,14,0.88) 100%)',
        }}
      />
    </div>
  );
}
