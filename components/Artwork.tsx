'use client';

import React, { useState } from 'react';
import { Disc3 } from 'lucide-react';

interface ArtworkProps {
  src?: string;
  alt: string;
  className?: string;
  radiusPx?: number;
  spin?: boolean;
  isPlaying?: boolean;
}

export function Artwork({
  src,
  alt,
  className = '',
  radiusPx,
  spin = false,
  isPlaying = false,
}: ArtworkProps) {
  const [failed, setFailed] = useState(false);

  const spinClass = spin ? (isPlaying ? 'animate-vinyl-spin' : 'animate-vinyl-paused') : '';

  if (!src || failed) {
    return (
      <div
        className={`relative flex items-center justify-center overflow-hidden bg-gradient-to-br from-zinc-800 via-zinc-900 to-black text-white/40 ${spinClass} ${className}`}
        style={radiusPx !== undefined ? { borderRadius: `${radiusPx}px` } : undefined}
        aria-label={alt}
      >
        <Disc3 className="w-1/2 h-1/2" />
      </div>
    );
  }

  return (
    <div
      className={`relative overflow-hidden bg-zinc-900/60 ${spinClass} ${className}`}
      style={radiusPx !== undefined ? { borderRadius: `${radiusPx}px` } : undefined}
    >
      <img
        src={src}
        alt={alt}
        referrerPolicy="no-referrer"
        onError={() => setFailed(true)}
        className="h-full w-full object-cover select-none"
        loading="lazy"
      />
      {spin && (
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 flex items-center justify-center"
        >
          <div className="h-[18%] w-[18%] rounded-full border-2 border-white/25 bg-black/85 shadow-inner" />
        </div>
      )}
    </div>
  );
}
