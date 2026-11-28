'use client';

import React, { useEffect, useState } from 'react';
import { Check, Copy, Download, Smartphone, WifiOff, X } from 'lucide-react';
import { useApp } from '@/lib/store';

interface BeforeInstallPromptEvent extends Event {
  prompt: () => Promise<void>;
  userChoice: Promise<{ outcome: 'accepted' | 'dismissed'; platform: string }>;
}

export function usePWAInstall() {
  const [deferredPrompt, setDeferredPrompt] = useState<BeforeInstallPromptEvent | null>(null);
  const [isInstalled, setIsInstalled] = useState(false);
  const [isIOS, setIsIOS] = useState(false);
  const [inIframe, setInIframe] = useState(false);

  useEffect(() => {
    let nested = false;
    try {
      nested = window.self !== window.top;
    } catch {
      nested = true;
    }

    const timer = setTimeout(() => {
      setInIframe(nested);
      const isStandalone =
        window.matchMedia('(display-mode: standalone)').matches ||
        (window.navigator as unknown as { standalone?: boolean }).standalone === true;
      setIsInstalled(isStandalone);

      const ua = window.navigator.userAgent.toLowerCase();
      setIsIOS(/iphone|ipad|ipod/.test(ua));
    }, 0);

    const handleBeforeInstall = (e: Event) => {
      // Never intercept or prompt browser install while embedded in an iframe (e.g. AI Studio preview)
      if (nested) return;
      e.preventDefault();
      setDeferredPrompt(e as BeforeInstallPromptEvent);
    };

    const handleInstalled = () => {
      setIsInstalled(true);
      setDeferredPrompt(null);
    };

    window.addEventListener('beforeinstallprompt', handleBeforeInstall);
    window.addEventListener('appinstalled', handleInstalled);

    return () => {
      clearTimeout(timer);
      window.removeEventListener('beforeinstallprompt', handleBeforeInstall);
      window.removeEventListener('appinstalled', handleInstalled);
    };
  }, []);

  const install = async () => {
    if (!deferredPrompt || inIframe) return false;
    await deferredPrompt.prompt();
    const { outcome } = await deferredPrompt.userChoice;
    if (outcome === 'accepted') {
      setIsInstalled(true);
      setDeferredPrompt(null);
      return true;
    }
    return false;
  };

  return {
    isInstallable: Boolean(deferredPrompt) && !inIframe,
    isInstalled,
    isIOS,
    inIframe,
    install,
  };
}

export function PWAInstallButton({ compact = false }: { compact?: boolean }) {
  const { isInstallable, isInstalled, isIOS, inIframe, install } = usePWAInstall();
  const { t, tokens, showToast, settings } = useApp();
  const [showGuide, setShowGuide] = useState(false);
  const [serverUrl, setServerUrl] = useState('');
  const [copiedUrl, setCopiedUrl] = useState(false);

  useEffect(() => {
    if (!showGuide) return;
    let active = true;
    fetch('/api/app-info')
      .then((r) => r.json())
      .then((data) => {
        if (!active) return;
        const resolved =
          typeof data?.appUrl === 'string' && data.appUrl.startsWith('http')
            ? data.appUrl
            : window.location.origin;
        setServerUrl(resolved);
      })
      .catch(() => {
        if (active && typeof window !== 'undefined') {
          setServerUrl(window.location.origin);
        }
      });
    return () => {
      active = false;
    };
  }, [showGuide]);

  if (isInstalled) return null;

  const handleClick = async () => {
    if (isInstallable) {
      await install();
      return;
    }
    setShowGuide(true);
  };

  const isPt = settings.locale === 'pt-BR';

  const copyAppUrl = () => {
    const target = serverUrl || (typeof window !== 'undefined' ? window.location.origin : '');
    if (!target) return;
    navigator.clipboard?.writeText(target);
    setCopiedUrl(true);
    showToast(isPt ? 'Link direto copiado' : 'Direct app URL copied');
    setTimeout(() => setCopiedUrl(false), 2000);
  };

  return (
    <>
      <button
        type="button"
        onClick={handleClick}
        aria-label={t.installAndroid}
        className={`flex items-center justify-center gap-2 rounded-lg font-medium transition whitespace-nowrap shrink-0 min-h-[40px] ${
          compact ? 'px-2.5 py-1.5 text-xs' : 'px-3.5 py-2 text-xs'
        }`}
        style={{
          backgroundColor: isInstallable ? tokens.accent : 'rgba(255,255,255,0.08)',
          color: isInstallable ? tokens.onAccent : tokens.text,
          border: `1px solid ${tokens.border}`,
        }}
      >
        {isInstallable ? <Download className="h-3.5 w-3.5" /> : <Smartphone className="h-3.5 w-3.5" />}
        <span>{compact ? (isPt ? 'APK / App' : 'APK / App') : t.installAndroid}</span>
      </button>

      {showGuide && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 backdrop-blur-sm p-4"
          role="dialog"
          aria-modal="true"
          aria-label="Android APK & Mobile Install"
        >
          <div
            className="w-full max-w-lg rounded-2xl p-6 shadow-2xl border space-y-4"
            style={{ backgroundColor: tokens.menu, borderColor: tokens.border, color: tokens.text }}
          >
            <div className="flex items-center justify-between gap-4">
              <h3 className="text-lg font-semibold">
                {isPt ? 'Gerar APK Android & Instalar no Celular' : 'Build Android APK & Mobile Install'}
              </h3>
              <button
                type="button"
                onClick={() => setShowGuide(false)}
                aria-label="Close install instructions"
                className="min-h-[44px] min-w-[44px] flex items-center justify-center rounded-lg hover:bg-white/10"
              >
                <X className="h-5 w-5" />
              </button>
            </div>

            <div className="space-y-3 text-xs sm:text-sm" style={{ color: tokens.textDim }}>
              <div
                className="rounded-xl border p-3.5 space-y-1.5"
                style={{ borderColor: tokens.border, backgroundColor: 'rgba(255,255,255,0.04)' }}
              >
                <div className="font-semibold" style={{ color: tokens.text }}>
                  {isPt ? '1. APK nativo no GitHub (Android & iOS)' : '1. Native Android APK & iOS via GitHub'}
                </div>
                <p>
                  {isPt
                    ? 'Este projeto já inclui Capacitor + GitHub Actions (.github/workflows/build-android-apk.yml e build-ios-ipa.yml). Ao enviar para o seu repositório no GitHub, o Actions compila automaticamente o arquivo .apk conectado a esta mesma API.'
                    : 'This project includes Capacitor + GitHub Actions (.github/workflows/build-android-apk.yml and build-ios-ipa.yml). Push to your GitHub repo to compile a branded .apk connected to this exact backend API.'}
                </p>
              </div>

              <div
                className="rounded-xl border p-3.5 space-y-1.5"
                style={{ borderColor: tokens.border, backgroundColor: 'rgba(255,255,255,0.04)' }}
              >
                <div className="font-semibold" style={{ color: tokens.text }}>
                  {isIOS
                    ? isPt
                      ? '2. Testar direto no iPhone (Safari)'
                      : '2. Test directly on iPhone (Safari)'
                    : isPt
                      ? '2. Testar direto no Android sem abrir o Studio'
                      : '2. Test directly on Android outside Studio'}
                </div>
                <p>
                  {inIframe
                    ? isPt
                      ? 'Não instale a partir desta aba do AI Studio. Copie o link direto abaixo, cole no Chrome do celular (ou Safari no iPhone) e toque em Instalar aplicativo / Adicionar à tela inicial.'
                      : 'Do not install from inside the AI Studio preview frame. Copy the direct URL below, open it in mobile Chrome or Safari, and choose Install app / Add to Home Screen.'
                    : isPt
                      ? 'No Chrome do Android, abra o menu (⋮) e escolha Instalar aplicativo. No iPhone, use Compartilhar → Adicionar à Tela de Início.'
                      : 'In Android Chrome, open the menu (⋮) and choose Install app. On iPhone Safari, tap Share → Add to Home Screen.'}
                </p>
              </div>

              {serverUrl && (
                <div
                  className="flex items-center gap-2 rounded-xl border px-3 py-2"
                  style={{ borderColor: tokens.border, backgroundColor: 'rgba(0,0,0,0.25)' }}
                >
                  <code className="flex-1 truncate text-[11px] font-mono" style={{ color: tokens.text }}>
                    {serverUrl}
                  </code>
                  <button
                    type="button"
                    onClick={copyAppUrl}
                    className="flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-medium hover:bg-white/10 shrink-0"
                  >
                    {copiedUrl ? <Check className="h-3.5 w-3.5 text-emerald-400" /> : <Copy className="h-3.5 w-3.5" />}
                    <span>{isPt ? 'Copiar' : 'Copy'}</span>
                  </button>
                </div>
              )}
            </div>

            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={copyAppUrl}
                className="px-4 py-2 rounded-lg text-xs font-medium border hover:bg-white/5 min-h-[40px]"
                style={{ borderColor: tokens.border }}
              >
                {isPt ? 'Copiar URL do App' : 'Copy App URL'}
              </button>
              <button
                type="button"
                onClick={() => setShowGuide(false)}
                className="px-4 py-2 rounded-lg text-xs font-medium min-h-[40px]"
                style={{ backgroundColor: tokens.accent, color: tokens.onAccent }}
              >
                {isPt ? 'Fechar' : 'Done'}
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}

export function OfflineIndicator() {
  const [isOnline, setIsOnline] = useState(true);
  const { t } = useApp();

  useEffect(() => {
    const syncOnline = () => setIsOnline(navigator.onLine);
    const timer = setTimeout(syncOnline, 0);
    window.addEventListener('online', syncOnline);
    window.addEventListener('offline', syncOnline);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('online', syncOnline);
      window.removeEventListener('offline', syncOnline);
    };
  }, []);

  if (isOnline) return null;

  return (
    <div
      role="status"
      className="fixed top-16 right-4 z-50 flex items-center gap-2 rounded-lg bg-amber-500 px-3 py-1.5 text-xs font-medium text-black shadow-lg"
    >
      <WifiOff className="h-3.5 w-3.5" />
      <span>{t.offlineMode}</span>
    </div>
  );
}
