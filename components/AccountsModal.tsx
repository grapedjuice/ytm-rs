'use client';

import React, { useState } from 'react';
import { Check, KeyRound, Plus, Trash2, User, X } from 'lucide-react';
import { useApp } from '@/lib/store';

export function AccountsModal() {
  const {
    accountsOpen,
    setAccountsOpen,
    accounts,
    activeAccount,
    switchAccount,
    addLocalAccount,
    connectYtmAccount,
    removeAccount,
    tokens,
    t,
  } = useApp();

  const [tab, setTab] = useState<'switch' | 'local' | 'ytm'>('switch');
  const [localName, setLocalName] = useState('');
  const [ytmName, setYtmName] = useState('My YouTube Music');
  const [ytmCookie, setYtmCookie] = useState('');
  const [ytmPremium, setYtmPremium] = useState(false);

  if (!accountsOpen) return null;

  const handleAddLocal = (e: React.FormEvent) => {
    e.preventDefault();
    if (!localName.trim()) return;
    addLocalAccount(localName);
    setLocalName('');
    setTab('switch');
  };

  const handleConnectYtm = (e: React.FormEvent) => {
    e.preventDefault();
    if (!ytmCookie.trim()) return;
    connectYtmAccount(ytmName, ytmCookie, ytmPremium);
    setYtmCookie('');
    setTab('switch');
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-sm p-4"
      role="dialog"
      aria-modal="true"
      aria-label={t.accounts}
    >
      <div
        className="w-full max-w-lg rounded-2xl border p-6 shadow-2xl space-y-5"
        style={{ backgroundColor: tokens.menu, borderColor: tokens.border, color: tokens.text }}
      >
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-lg font-bold">{t.accounts}</h2>
            <p className="text-xs mt-0.5" style={{ color: tokens.textDim }}>
              Switch between local profiles or connect a YouTube Music session cookie (SAPISID).
            </p>
          </div>
          <button
            type="button"
            onClick={() => setAccountsOpen(false)}
            aria-label="Close accounts dialog"
            className="min-h-[40px] min-w-[40px] flex items-center justify-center rounded-lg hover:bg-white/10"
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        {/* Mode tabs */}
        <div className="flex gap-1.5 border-b pb-3" style={{ borderColor: tokens.border }}>
          {[
            { id: 'switch', label: 'Saved accounts' },
            { id: 'local', label: 'New local profile' },
            { id: 'ytm', label: 'Sign in with YouTube Music' },
          ].map((item) => (
            <button
              key={item.id}
              type="button"
              onClick={() => setTab(item.id as typeof tab)}
              className="rounded-lg px-3 py-1.5 text-xs font-medium transition"
              style={
                tab === item.id
                  ? { backgroundColor: tokens.accent, color: tokens.onAccent }
                  : { color: tokens.textDim }
              }
            >
              {item.label}
            </button>
          ))}
        </div>

        {tab === 'switch' && (
          <div className="space-y-2 max-h-72 overflow-y-auto">
            {accounts.map((acc) => {
              const isActive = acc.id === activeAccount.id;
              return (
                <div
                  key={acc.id}
                  className="flex items-center gap-3 rounded-xl border p-3"
                  style={{
                    borderColor: isActive ? tokens.accent : tokens.border,
                    backgroundColor: isActive ? 'rgba(255,255,255,0.06)' : 'transparent',
                  }}
                >
                  <button
                    type="button"
                    onClick={() => {
                      switchAccount(acc.id);
                      setAccountsOpen(false);
                    }}
                    className="flex items-center gap-3 min-w-0 flex-1 text-left"
                  >
                    <span
                      className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full text-sm font-bold text-white"
                      style={{ backgroundColor: acc.avatarColor }}
                    >
                      {acc.name.slice(0, 1).toUpperCase()}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-sm font-semibold">{acc.name}</div>
                      <div className="truncate text-xs" style={{ color: tokens.textDim }}>
                        {acc.handle} {acc.kind === 'ytm-cookie' ? '· Synced YTM Session' : '· Offline Profile'}
                      </div>
                    </div>
                    {isActive && <Check className="h-4 w-4 shrink-0" style={{ color: tokens.accent }} />}
                  </button>
                  {accounts.length > 1 && (
                    <button
                      type="button"
                      onClick={() => removeAccount(acc.id)}
                      aria-label={`Remove account ${acc.name}`}
                      className="min-h-[38px] min-w-[38px] flex items-center justify-center rounded-lg hover:bg-white/10 text-red-400"
                    >
                      <Trash2 className="h-4 w-4" />
                    </button>
                  )}
                </div>
              );
            })}
          </div>
        )}

        {tab === 'local' && (
          <form onSubmit={handleAddLocal} className="space-y-4">
            <div>
              <label htmlFor="local-acc-name" className="block text-xs mb-1.5" style={{ color: tokens.textDim }}>
                Profile name
              </label>
              <div className="flex items-center gap-2 rounded-lg border px-3 py-2" style={{ borderColor: tokens.border }}>
                <User className="h-4 w-4 opacity-60" />
                <input
                  id="local-acc-name"
                  type="text"
                  required
                  value={localName}
                  onChange={(e) => setLocalName(e.target.value)}
                  placeholder="e.g. Workout, Family, Chris"
                  className="w-full bg-transparent text-sm outline-none"
                />
              </div>
            </div>
            <button
              type="submit"
              className="flex items-center justify-center gap-2 w-full rounded-lg py-2.5 text-xs font-semibold"
              style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
            >
              <Plus className="h-4 w-4" />
              <span>Create local profile</span>
            </button>
          </form>
        )}

        {tab === 'ytm' && (
          <form onSubmit={handleConnectYtm} className="space-y-4">
            <p className="text-xs leading-relaxed" style={{ color: tokens.textDim }}>
              Just like ytm-rs on PC, YouTube Music sessions authenticate using your{' '}
              <code className="px-1 py-0.5 rounded bg-white/10">SAPISID</code> + session cookies so your personal Liked Songs, Playlists, and 256kbps Opus streams load directly.
            </p>
            <div>
              <label htmlFor="ytm-acc-name" className="block text-xs mb-1" style={{ color: tokens.textDim }}>
                Account label
              </label>
              <input
                id="ytm-acc-name"
                type="text"
                required
                value={ytmName}
                onChange={(e) => setYtmName(e.target.value)}
                className="w-full rounded-lg border bg-transparent px-3 py-2 text-sm outline-none"
                style={{ borderColor: tokens.border }}
              />
            </div>
            <div>
              <label htmlFor="ytm-cookie-input" className="block text-xs mb-1" style={{ color: tokens.textDim }}>
                YouTube Music Cookie header (contains SAPISID)
              </label>
              <textarea
                id="ytm-cookie-input"
                rows={3}
                required
                value={ytmCookie}
                onChange={(e) => setYtmCookie(e.target.value)}
                placeholder="SAPISID=...; __Secure-3PAPISID=...; SID=...;"
                className="w-full rounded-lg border bg-transparent px-3 py-2 text-xs font-mono outline-none"
                style={{ borderColor: tokens.border }}
              />
            </div>
            <label className="flex items-center gap-2 text-xs cursor-pointer">
              <input
                type="checkbox"
                checked={ytmPremium}
                onChange={(e) => setYtmPremium(e.target.checked)}
                className="h-4 w-4 accent-[var(--ytm-accent)]"
              />
              <span>YouTube Music Premium account (unlocks 256 kbps Opus preference)</span>
            </label>
            <button
              type="submit"
              className="flex items-center justify-center gap-2 w-full rounded-lg py-2.5 text-xs font-semibold"
              style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
            >
              <KeyRound className="h-4 w-4" />
              <span>Connect YouTube Music Account</span>
            </button>
          </form>
        )}
      </div>
    </div>
  );
}
