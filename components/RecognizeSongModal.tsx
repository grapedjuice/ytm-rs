'use client';

import React, { useEffect, useRef, useState } from 'react';
import { Headphones, Mic, Search, X } from 'lucide-react';
import { useApp } from '@/lib/store';

export function RecognizeSongModal() {
  const { recognizeOpen, setRecognizeOpen, setSearchQuery, navigate, tokens } = useApp();
  const [listening, setListening] = useState(false);
  const [level, setLevel] = useState(0);
  const [phrase, setPhrase] = useState('');
  const [status, setStatus] = useState('Tap Listen to sample ambient audio or type a lyric line you hear.');
  const streamRef = useRef<MediaStream | null>(null);
  const rafRef = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (rafRef.current) cancelAnimationFrame(rafRef.current);
      streamRef.current?.getTracks().forEach((t) => t.stop());
    };
  }, []);

  if (!recognizeOpen) return null;

  const stopMic = () => {
    setListening(false);
    if (rafRef.current) cancelAnimationFrame(rafRef.current);
    streamRef.current?.getTracks().forEach((t) => t.stop());
    streamRef.current = null;
  };

  const startListening = async () => {
    try {
      const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
      streamRef.current = stream;
      setListening(true);
      setStatus('Listening to audio input...');
      const ctx = new AudioContext();
      const src = ctx.createMediaStreamSource(stream);
      const analyser = ctx.createAnalyser();
      analyser.fftSize = 64;
      src.connect(analyser);
      const buf = new Uint8Array(analyser.frequencyBinCount);

      const tick = () => {
        analyser.getByteFrequencyData(buf);
        const avg = buf.reduce((a, b) => a + b, 0) / buf.length;
        setLevel(Math.min(100, Math.round((avg / 140) * 100)));
        rafRef.current = requestAnimationFrame(tick);
      };
      tick();

      setTimeout(() => {
        stopMic();
        setStatus('Audio captured. Enter a lyric line or melody phrase below to jump straight to the track.');
      }, 4500);
    } catch {
      setStatus('Microphone permission unavailable in this preview — type any lyric or title below to find the song.');
    }
  };

  const handleFind = (e: React.FormEvent) => {
    e.preventDefault();
    if (!phrase.trim()) return;
    stopMic();
    setSearchQuery(phrase.trim());
    setRecognizeOpen(false);
    navigate('search');
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-sm p-4"
      role="dialog"
      aria-modal="true"
      aria-label="Recognize song"
    >
      <div
        className="w-full max-w-md rounded-2xl border p-6 shadow-2xl space-y-5 text-center"
        style={{ backgroundColor: tokens.menu, borderColor: tokens.border, color: tokens.text }}
      >
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2 text-sm font-bold">
            <Headphones className="h-4 w-4" style={{ color: tokens.accent }} />
            <span>Recognize song (Experimental)</span>
          </div>
          <button
            type="button"
            onClick={() => {
              stopMic();
              setRecognizeOpen(false);
            }}
            aria-label="Close recognize song"
            className="min-h-[40px] min-w-[40px] flex items-center justify-center rounded-lg hover:bg-white/10"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        <div className="py-4 flex flex-col items-center gap-4">
          <button
            type="button"
            onClick={listening ? stopMic : startListening}
            aria-label={listening ? 'Stop listening' : 'Listen with microphone'}
            className="relative flex h-24 w-24 items-center justify-center rounded-full transition-transform active:scale-95"
            style={{
              backgroundColor: tokens.accent,
              color: tokens.onAccent,
              transform: listening ? `scale(${1 + level * 0.0025})` : undefined,
            }}
          >
            <Mic className="h-9 w-9" />
          </button>
          <p className="text-xs max-w-xs" style={{ color: tokens.textDim }}>
            {status}
          </p>
        </div>

        <form onSubmit={handleFind} className="flex items-center gap-2">
          <input
            type="text"
            value={phrase}
            onChange={(e) => setPhrase(e.target.value)}
            placeholder="Heard lyric or song hint..."
            aria-label="Heard lyric or song hint"
            className="flex-1 rounded-lg border bg-black/20 px-3 py-2 text-xs outline-none min-h-[40px]"
            style={{ borderColor: tokens.border }}
          />
          <button
            type="submit"
            className="flex items-center gap-1.5 rounded-lg px-4 py-2 text-xs font-semibold min-h-[40px]"
            style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
          >
            <Search className="h-3.5 w-3.5" />
            <span>Find</span>
          </button>
        </form>
      </div>
    </div>
  );
}
