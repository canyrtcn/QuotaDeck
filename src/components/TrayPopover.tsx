import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ArrowUpRight, Clock, Power, RefreshCw } from 'lucide-react';
import {
  isTauriRuntime,
  quitApp,
  refreshAll,
  showMainWindow,
  subscribeDashboardUpdated,
  subscribeProviderUpdated,
  subscribeSettingsUpdated,
  subscribeTrayOpened,
} from '../api/tauri';
import { getCopy } from '../i18n/copy';
import type { AppSettings, ProviderSnapshot } from '../types';
import {
  formatClockTime,
  formatCurrency,
  formatDuration,
  getRemainingSeconds,
  quotaTone,
} from '../utils/format';
import { ProviderLogo } from './ProviderLogo';

const DEFAULT_TRAY_SETTINGS: AppSettings = {
  language: 'en',
  theme: 'light',
  refresh_interval_secs: 120,
  display_mode: 'remaining',
  hide_unconfigured: true,
  close_to_tray: true,
  launch_at_startup: false,
  auto_check_updates: true,
  allow_insecure_tls: false,
  enabled_providers: {},
  pinned_providers: [],
  provider_order: [],
};

function isProviderActive(p: ProviderSnapshot): boolean {
  return (
    p.configured ||
    p.has_saved_credentials ||
    p.status === 'error' ||
    p.status === 'auth_expired'
  );
}

function statusDotOf(status: ProviderSnapshot['status']): 'ok' | 'warn' | 'crit' | 'muted' {
  switch (status) {
    case 'ok':
      return 'ok';
    case 'warning':
    case 'auth_expired':
      return 'warn';
    case 'critical':
    case 'error':
      return 'crit';
    default:
      return 'muted';
  }
}

export function TrayPopover() {
  const [providers, setProviders] = useState<ProviderSnapshot[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_TRAY_SETTINGS);
  const [refreshedAt, setRefreshedAt] = useState<string>('');
  const [loading, setLoading] = useState<boolean>(!isTauriRuntime());
  const [nowMs, setNowMs] = useState<number>(() => Date.now());
  const lastSyncedMsRef = useRef<number>(0);
  const loadingRef = useRef<boolean>(false);

  const copy = useMemo(() => getCopy(settings.language), [settings.language]);

  const applyDashboard = useCallback((state: { providers: ProviderSnapshot[]; settings: AppSettings; refreshed_at: string }) => {
    setProviders(state.providers);
    setSettings({
      ...DEFAULT_TRAY_SETTINGS,
      ...state.settings,
      provider_order: state.settings.provider_order ?? [],
    });
    setRefreshedAt(state.refreshed_at);
    const now = Date.now();
    setNowMs(now);
    lastSyncedMsRef.current = now;
  }, []);

  const loadAll = useCallback(async () => {
    if (loadingRef.current) return;
    loadingRef.current = true;
    setLoading(true);
    try {
      const state = await refreshAll();
      applyDashboard(state);
    } catch {
      // keep last known snapshot in tray view
    } finally {
      loadingRef.current = false;
      setLoading(false);
    }
  }, [applyDashboard]);

  useEffect(() => {
    // Only load immediately in standalone browser preview; in Tauri the hidden
    // tray window receives `dashboard-updated` from main and refreshes on open.
    if (!isTauriRuntime()) {
      void loadAll();
    }
  }, [loadAll]);

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', settings.theme);
  }, [settings.theme]);

  useEffect(() => {
    let active = true;
    let unTray: (() => void) | null = null;
    let unSet: (() => void) | null = null;
    let unDash: (() => void) | null = null;
    let unProv: (() => void) | null = null;
    void subscribeTrayOpened(() => {
      if (!active) return;
      setNowMs(Date.now());
      if (Date.now() - lastSyncedMsRef.current > 60_000) {
        void loadAll();
      }
    }).then((fn) => {
      if (active) unTray = fn;
      else fn();
    });
    void subscribeDashboardUpdated((state) => {
      if (active) applyDashboard(state);
    }).then((fn) => {
      if (active) unDash = fn;
      else fn();
    });
    void subscribeProviderUpdated((snap) => {
      if (!active) return;
      setProviders((prev) =>
        prev.some((p) => p.id === snap.id)
          ? prev.map((p) => (p.id === snap.id ? snap : p))
          : prev,
      );
      setRefreshedAt(snap.updated_at);
      setNowMs(Date.now());
    }).then((fn) => {
      if (active) unProv = fn;
      else fn();
    });
    void subscribeSettingsUpdated((next) => {
      if (active) {
        setSettings({
          ...DEFAULT_TRAY_SETTINGS,
          ...next,
          provider_order: next.provider_order ?? [],
        });
      }
    }).then((fn) => {
      if (active) unSet = fn;
      else fn();
    });
    return () => {
      active = false;
      if (unTray) unTray();
      if (unSet) unSet();
      if (unDash) unDash();
      if (unProv) unProv();
    };
  }, [loadAll, applyDashboard]);

  useEffect(() => {
    const tick = window.setInterval(() => setNowMs(Date.now()), 30_000);
    return () => window.clearInterval(tick);
  }, []);

  const visible = useMemo(() => {
    const order = settings.provider_order ?? [];
    const idxMap = new Map<string, number>();
    order.forEach((id, i) => idxMap.set(id, i));
    const pinnedSet = new Set(settings.pinned_providers);

    return providers
      .filter((p) => isProviderActive(p) && settings.enabled_providers[p.id] !== false)
      .sort((a, b) => {
        const ai = idxMap.get(a.id);
        const bi = idxMap.get(b.id);
        if (ai !== undefined && bi !== undefined) return ai - bi;
        if (ai !== undefined) return -1;
        if (bi !== undefined) return 1;
        const ap = pinnedSet.has(a.id) ? 0 : 1;
        const bp = pinnedSet.has(b.id) ? 0 : 1;
        if (ap !== bp) return ap - bp;
        return a.name.localeCompare(b.name);
      });
  }, [providers, settings.enabled_providers, settings.pinned_providers, settings.provider_order]);

  return (
    <div className="tray-shell">
      <header className="tray-header">
        <div className="tray-brand">
          <div className="brand-badge tray-badge" aria-hidden="true">
            <svg width="13" height="13" viewBox="0 0 24 24" fill="none">
              <path
                d="M5.5 16A6.5 6.5 0 1 1 18.5 16"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
                opacity="0.42"
              />
              <path
                d="M5.5 16A6.5 6.5 0 0 1 15.8 10.6"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
              />
              <path
                d="M12 16L15.4 10.8"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
              />
              <circle cx="12" cy="16" r="1.7" fill="currentColor" />
            </svg>
          </div>
          <span className="tray-title">QuotaDeck</span>
          {refreshedAt && (
            <span className="tray-time">
              <span className="live-pulse" aria-hidden="true" />
              {formatClockTime(refreshedAt, settings.language)}
            </span>
          )}
        </div>

        <div className="tray-header-actions">
          <button
            type="button"
            className="icon-btn"
            onClick={() => void loadAll()}
            disabled={loading}
            title={copy.refreshAll}
            aria-label={copy.refreshAll}
          >
            <RefreshCw size={13} className={loading ? 'spin' : ''} />
          </button>
          <button
            type="button"
            className="icon-btn"
            onClick={() => void showMainWindow()}
            title={copy.trayOpenDashboard}
            aria-label={copy.trayOpenDashboard}
          >
            <ArrowUpRight size={14} />
          </button>
        </div>
      </header>

      <main className="tray-body">
        {visible.length === 0 ? (
          <div className="tray-empty">{copy.trayEmpty}</div>
        ) : (
          visible.map((p) => (
            <div key={p.id} className="tray-card">
              <div className="tray-card-head">
                <ProviderLogo
                  id={p.id}
                  name={p.name}
                  size={15}
                  tileSize={28}
                  statusDot={statusDotOf(p.status)}
                />
                <div className="tray-card-titles">
                  <span className="tray-card-name">{p.short_name}</span>
                  {p.plan && <span className="tray-card-plan">{p.plan}</span>}
                </div>
                {p.credits && p.credits.balance !== null && (
                  <span className="tray-credit-val">
                    {formatCurrency(p.credits.balance, p.credits.currency)}
                  </span>
                )}
              </div>

              {p.windows.length > 0 && (
                <div className="tray-windows">
                  {p.windows.slice(0, 3).map((w) => {
                    const tone = quotaTone(w.used_percent);
                    const pct =
                      settings.display_mode === 'remaining'
                        ? w.remaining_percent
                        : w.used_percent;
                    const rem = getRemainingSeconds(w, nowMs, p.updated_at);
                    return (
                      <div key={w.id} className="tray-win">
                        <div className="tray-win-head">
                          <span className="tray-win-label">{w.label}</span>
                          <span className="tray-win-meta">
                            {rem !== null && rem > 0 && (
                              <span className="tray-reset">
                                <Clock size={9.5} />
                                {formatDuration(rem, settings.language)}
                              </span>
                            )}
                            <strong className={`tray-pct tone-${tone}`}>
                              {pct.toFixed(0)}%
                            </strong>
                          </span>
                        </div>
                        <div className="tray-track">
                          <div
                            className={`bar-fill fill-${tone}`}
                            style={{ width: `${pct <= 0 ? 0 : Math.max(2, Math.min(100, pct))}%` }}
                          />
                        </div>
                      </div>
                    );
                  })}
                </div>
              )}

              {p.error && <div className="tray-err">{p.error}</div>}
            </div>
          ))
        )}
      </main>

      <footer className="tray-footer">
        <button
          type="button"
          className="btn btn-primary btn-xs"
          onClick={() => void showMainWindow()}
        >
          <ArrowUpRight size={12} />
          {copy.trayOpenDashboard}
        </button>
        <button
          type="button"
          className="btn btn-subtle btn-xs"
          onClick={() => void quitApp()}
        >
          <Power size={12} />
          {copy.trayQuit}
        </button>
      </footer>
    </div>
  );
}
