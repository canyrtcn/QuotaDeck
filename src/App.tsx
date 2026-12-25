import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent as ReactMouseEvent,
  type PointerEvent as ReactPointerEvent,
} from 'react';
import {
  Activity,
  ArrowUpCircle,
  Clock,
  Copy as RestoreIcon,
  Gauge,
  Minus,
  Moon,
  Plus,
  RefreshCw,
  Search,
  Settings,
  Square,
  Sun,
  Wallet,
  X,
} from 'lucide-react';
import {
  checkForUpdates,
  getAppVersion,
  installUpdate,
  isTauriRuntime,
  openExternalUrl,
  refreshAll,
  refreshProvider,
  saveSettings,
  subscribeSettingsUpdated,
  subscribeUpdateProgress,
  subscribeWindowResize,
  windowClose,
  windowIsMaximized,
  windowMinimize,
  windowStartDragging,
  windowToggleMaximize,
} from './api/tauri';
import { ConnectModal } from './components/ConnectModal';
import { ProviderCard } from './components/ProviderCard';
import { SettingsModal, type SettingsTab } from './components/SettingsModal';
import { Tooltip } from './components/Tooltip';
import { getCopy } from './i18n/copy';
import type {
  AppSettings,
  ProviderCategory,
  ProviderSnapshot,
  UpdateCheckResult,
  UpdateProgressEvent,
} from './types';
import {
  formatClockTime,
  formatCurrency,
  formatDuration,
  getRemainingSeconds,
  quotaTone,
} from './utils/format';

const DEFAULT_SETTINGS: AppSettings = {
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

type CategoryFilter = 'all' | ProviderCategory;

interface ToastState {
  message: string;
  actionLabel?: string;
  onAction?: () => void;
}

function statusRank(status: ProviderSnapshot['status']): number {
  switch (status) {
    case 'critical':
      return 0;
    case 'warning':
      return 1;
    case 'auth_expired':
      return 2;
    case 'error':
      return 3;
    case 'ok':
      return 4;
    default:
      return 5;
  }
}

function isProviderActive(p: ProviderSnapshot): boolean {
  return (
    p.configured ||
    p.has_saved_credentials ||
    p.status === 'error' ||
    p.status === 'auth_expired'
  );
}

export function App() {
  const [providers, setProviders] = useState<ProviderSnapshot[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [refreshedAt, setRefreshedAt] = useState<string>('');
  const [configPath, setConfigPath] = useState<string>('');
  const [loading, setLoading] = useState<boolean>(true);
  const [refreshingIds, setRefreshingIds] = useState<Record<string, boolean>>({});
  const [category, setCategory] = useState<CategoryFilter>('all');
  const [search, setSearch] = useState<string>('');
  const [nowMs, setNowMs] = useState<number>(() => Date.now());
  const [maximized, setMaximized] = useState<boolean>(false);
  const [modalProvider, setModalProvider] = useState<ProviderSnapshot | null>(null);
  const [settingsTab, setSettingsTab] = useState<SettingsTab | null>(() => {
    if (!isTauriRuntime() && typeof window !== 'undefined') {
      const sp = new URLSearchParams(window.location.search).get('settings');
      if (sp === 'providers') return 'providers';
      if (sp === 'general') return 'general';
    }
    return null;
  });
  const [toast, setToast] = useState<ToastState | null>(null);
  const toastTimer = useRef<number | null>(null);
  const [appVersion, setAppVersion] = useState<string>('0.1.2');
  const [updateInfo, setUpdateInfo] = useState<UpdateCheckResult | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState<boolean>(false);
  const [installingUpdate, setInstallingUpdate] = useState<boolean>(false);
  const [updateProgress, setUpdateProgress] = useState<UpdateProgressEvent | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const autoUpdateCheckedRef = useRef<boolean>(false);

  const [draggingId, setDraggingId] = useState<string | null>(null);
  const [dragOrder, setDragOrder] = useState<string[] | null>(null);
  const liveOrderRef = useRef<string[]>([]);
  const stackRef = useRef<HTMLDivElement | null>(null);
  const settingsRef = useRef<AppSettings>(settings);
  settingsRef.current = settings;
  const loadSeqRef = useRef<number>(0);
  const loadingRef = useRef<boolean>(false);
  const settingsVersionRef = useRef<number>(0);
  const initialSettingsLoadedRef = useRef<boolean>(false);

  const copy = useMemo(() => getCopy(settings.language), [settings.language]);
  const previewMode = !isTauriRuntime();

  const showToast = useCallback((next: string | ToastState, durationMs = 2600) => {
    const payload: ToastState = typeof next === 'string' ? { message: next } : next;
    setToast(payload);
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), durationMs);
  }, []);

  const loadAll = useCallback(async () => {
    const reqId = ++loadSeqRef.current;
    const settingsVerAtStart = settingsVersionRef.current;
    loadingRef.current = true;
    setLoading(true);
    try {
      const state = await refreshAll();
      if (reqId !== loadSeqRef.current) return;
      setProviders(state.providers);
      if (!initialSettingsLoadedRef.current || settingsVersionRef.current === settingsVerAtStart) {
        initialSettingsLoadedRef.current = true;
        setSettings({
          ...DEFAULT_SETTINGS,
          ...state.settings,
          provider_order: state.settings.provider_order ?? [],
        });
      }
      setRefreshedAt(state.refreshed_at);
      setConfigPath(state.config_path);
      setNowMs(Date.now());
    } catch (err) {
      if (reqId === loadSeqRef.current) {
        showToast(err instanceof Error ? err.message : String(err));
      }
    } finally {
      if (reqId === loadSeqRef.current) {
        loadingRef.current = false;
        setLoading(false);
      }
    }
  }, [showToast]);

  useEffect(() => {
    void loadAll();
    void getAppVersion().then((v) => {
      if (v) setAppVersion(v);
    });
  }, [loadAll]);

  const handleCheckForUpdates = useCallback(
    async (silent = false) => {
      setCheckingUpdate(true);
      setUpdateError(null);
      try {
        const res = await checkForUpdates();
        setUpdateInfo(res);
        if (!silent && !res.update_available) {
          const c = getCopy(settingsRef.current.language);
          showToast(
            res.status === 'no_releases' ? c.updateNoReleases : c.updateUpToDate,
          );
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        if (!silent) {
          setUpdateError(msg);
          showToast(msg);
        }
      } finally {
        setCheckingUpdate(false);
      }
    },
    [showToast],
  );

  const handleInstallUpdate = useCallback(async () => {
    if (!updateInfo) return;
    if (!updateInfo.asset) {
      await openExternalUrl(updateInfo.release_url);
      return;
    }
    setInstallingUpdate(true);
    setUpdateProgress({ downloaded: 0, total: updateInfo.asset.size || null, percent: 0 });
    setUpdateError(null);
    try {
      const note = await installUpdate(
        updateInfo.asset.download_url,
        updateInfo.asset.name,
      );
      showToast(note);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      setUpdateError(msg);
      showToast(msg);
    } finally {
      setInstallingUpdate(false);
    }
  }, [updateInfo, showToast]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    void subscribeUpdateProgress((ev) => {
      if (active) setUpdateProgress(ev);
    }).then((fn) => {
      if (active) unlisten = fn;
      else fn();
    });
    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    void subscribeSettingsUpdated((next) => {
      if (!active) return;
      settingsVersionRef.current += 1;
      initialSettingsLoadedRef.current = true;
      setSettings({
        ...DEFAULT_SETTINGS,
        ...next,
        provider_order: next.provider_order ?? [],
      });
    }).then((fn) => {
      if (active) unlisten = fn;
      else fn();
    });
    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    if (loading || autoUpdateCheckedRef.current) return;
    autoUpdateCheckedRef.current = true;
    if (isTauriRuntime() && settings.auto_check_updates !== false) {
      void handleCheckForUpdates(true);
    }
  }, [loading, settings.auto_check_updates, handleCheckForUpdates]);

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', settings.theme);
  }, [settings.theme]);

  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;
    void windowIsMaximized().then((m) => {
      if (active) setMaximized(m);
    });
    void subscribeWindowResize((m) => {
      if (active) setMaximized(m);
    }).then((fn) => {
      if (active) unlisten = fn;
      else fn();
    });
    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    const tick = window.setInterval(() => setNowMs(Date.now()), 15_000);
    return () => window.clearInterval(tick);
  }, []);

  useEffect(() => {
    if (!settings.refresh_interval_secs || settings.refresh_interval_secs <= 0) {
      return;
    }
    const timer = window.setInterval(() => {
      if (!loadingRef.current) {
        void loadAll();
      }
    }, settings.refresh_interval_secs * 1000);
    return () => window.clearInterval(timer);
  }, [settings.refresh_interval_secs, loadAll]);

  const updateSettings = useCallback(
    async (
      next: AppSettings,
      options?: { triggerReload?: boolean; notice?: string | null; recheckUpdates?: boolean },
    ) => {
      const prev = settingsRef.current;
      const reqVer = ++settingsVersionRef.current;
      setSettings(next);
      try {
        const saved = await saveSettings(next);
        if (settingsVersionRef.current === reqVer) {
          setSettings({
            ...DEFAULT_SETTINGS,
            ...saved,
            provider_order: saved.provider_order ?? [],
          });
        }
        if (options?.notice !== null) {
          showToast(options?.notice ?? getCopy(saved.language).settingsSavedNotice);
        }
        if (options?.triggerReload) {
          void loadAll();
        }
        if (options?.recheckUpdates && isTauriRuntime() && saved.auto_check_updates !== false) {
          void handleCheckForUpdates(true);
        }
      } catch (err) {
        if (settingsVersionRef.current === reqVer) {
          setSettings(prev);
        }
        showToast(err instanceof Error ? err.message : String(err));
      }
    },
    [loadAll, showToast, handleCheckForUpdates],
  );

  const handleRefreshOne = useCallback(
    async (id: string) => {
      setRefreshingIds((prev) => ({ ...prev, [id]: true }));
      try {
        const updated = await refreshProvider(id);
        setProviders((prev) => prev.map((p) => (p.id === id ? updated : p)));
        setRefreshedAt(updated.updated_at);
        setNowMs(Date.now());
      } catch (err) {
        showToast(err instanceof Error ? err.message : String(err));
      } finally {
        setRefreshingIds((prev) => ({ ...prev, [id]: false }));
      }
    },
    [showToast],
  );

  const handleTogglePin = useCallback(
    (id: string) => {
      const exists = settings.pinned_providers.includes(id);
      const pinned_providers = exists
        ? settings.pinned_providers.filter((x) => x !== id)
        : [id, ...settings.pinned_providers];
      const currentOrder = settings.provider_order ?? [];
      const provider_order = exists
        ? currentOrder.filter((x) => x !== id)
        : [id, ...currentOrder.filter((x) => x !== id)];
      void updateSettings({ ...settings, pinned_providers, provider_order });
    },
    [settings, updateSettings],
  );

  const handleDisableProvider = useCallback(
    (provider: ProviderSnapshot) => {
      const nextSettings: AppSettings = {
        ...settingsRef.current,
        enabled_providers: {
          ...settingsRef.current.enabled_providers,
          [provider.id]: false,
        },
      };
      void updateSettings(nextSettings, { notice: null });
      showToast(
        {
          message: `${provider.short_name} ${copy.providerHiddenSuffix}`,
          actionLabel: copy.undoBtn,
          onAction: () => {
            const restored: AppSettings = {
              ...settingsRef.current,
              enabled_providers: {
                ...settingsRef.current.enabled_providers,
                [provider.id]: true,
              },
            };
            void updateSettings(restored, { notice: null });
            setToast(null);
          },
        },
        5000,
      );
    },
    [copy, showToast, updateSettings],
  );

  const handleProviderUpdated = useCallback((snapshot: ProviderSnapshot) => {
    settingsVersionRef.current += 1;
    setProviders((prev) => prev.map((p) => (p.id === snapshot.id ? snapshot : p)));
    setSettings((prev) => ({
      ...prev,
      enabled_providers: {
        ...prev.enabled_providers,
        [snapshot.id]: true,
      },
    }));
    setRefreshedAt(snapshot.updated_at);
    setNowMs(Date.now());
  }, []);

  const activeVisible = useMemo(() => {
    return providers.filter(
      (p) => isProviderActive(p) && settings.enabled_providers[p.id] !== false,
    );
  }, [providers, settings.enabled_providers]);

  const availableCategories = useMemo(() => {
    const present = new Set<ProviderCategory>(activeVisible.map((p) => p.category));
    const ordered: [CategoryFilter, string][] = [
      ['subscription', copy.catSubscription],
      ['coding_plan', copy.catCodingPlan],
      ['api_credits', copy.catApiCredits],
    ];
    const matched = ordered.filter(([k]) => present.has(k as ProviderCategory));
    if (matched.length <= 1) return [];
    return [['all', copy.allCategories] as [CategoryFilter, string], ...matched];
  }, [activeVisible, copy]);

  useEffect(() => {
    if (
      category !== 'all' &&
      !availableCategories.some(([k]) => k === category)
    ) {
      setCategory('all');
    }
  }, [category, availableCategories]);

  const summary = useMemo(() => {
    let peakUsed = -1;
    let peakOwner = '';
    let soonestSec: number | null = null;
    let soonestOwner = '';
    const currencyTotals = new Map<string, number>();
    const creditNames: string[] = [];

    for (const p of activeVisible) {
      for (const w of p.windows) {
        if (w.used_percent > peakUsed) {
          peakUsed = w.used_percent;
          peakOwner = `${p.short_name} · ${w.label}`;
        }
        const rem = getRemainingSeconds(w, nowMs, p.updated_at);
        if (rem !== null && rem > 0 && (soonestSec === null || rem < soonestSec)) {
          soonestSec = rem;
          soonestOwner = `${p.short_name} · ${w.label}`;
        }
      }
      if (p.credits && p.credits.balance !== null) {
        creditNames.push(p.short_name);
        const cur = p.credits.currency || 'USD';
        currencyTotals.set(cur, (currencyTotals.get(cur) ?? 0) + p.credits.balance);
      }
    }

    const orderedCurrencies = Array.from(currencyTotals.entries()).sort(([a], [b]) => {
      if (a === 'USD') return -1;
      if (b === 'USD') return 1;
      return a.localeCompare(b);
    });
    const creditDisplay =
      orderedCurrencies.length > 0
        ? orderedCurrencies.map(([cur, total]) => formatCurrency(total, cur)).join(' + ')
        : '—';

    return {
      activeCount: activeVisible.length,
      peakUsed,
      peakOwner,
      soonestSec,
      soonestOwner,
      creditOwners: creditNames.join(' · '),
      creditDisplay,
    };
  }, [activeVisible, nowMs]);

  const displayedProviders = useMemo(() => {
    const q = search.trim().toLowerCase();
    const pinnedSet = new Set(settings.pinned_providers);
    const effectiveOrder = dragOrder ?? settings.provider_order ?? [];
    const orderIndex = new Map<string, number>();
    effectiveOrder.forEach((id, idx) => orderIndex.set(id, idx));

    return activeVisible
      .filter((p) => {
        if (category !== 'all' && p.category !== category) return false;
        if (!q) return true;
        return (
          p.name.toLowerCase().includes(q) ||
          p.short_name.toLowerCase().includes(q) ||
          p.id.toLowerCase().includes(q) ||
          (p.plan?.toLowerCase().includes(q) ?? false)
        );
      })
      .sort((a, b) => {
        const ai = orderIndex.get(a.id);
        const bi = orderIndex.get(b.id);
        if (ai !== undefined && bi !== undefined) return ai - bi;
        if (ai !== undefined) return -1;
        if (bi !== undefined) return 1;
        const ap = pinnedSet.has(a.id) ? 0 : 1;
        const bp = pinnedSet.has(b.id) ? 0 : 1;
        if (ap !== bp) return ap - bp;
        const ar = statusRank(a.status);
        const br = statusRank(b.status);
        if (ar !== br) return ar - br;
        return a.name.localeCompare(b.name);
      });
  }, [activeVisible, category, search, settings.pinned_providers, settings.provider_order, dragOrder]);

  const handleDragStart = useCallback(
    (id: string, e: ReactPointerEvent<HTMLButtonElement>) => {
      if (e.button !== 0) return;
      e.preventDefault();
      const startIds = displayedProviders.map((p) => p.id);
      if (startIds.length < 2) return;

      liveOrderRef.current = startIds;
      setDraggingId(id);
      setDragOrder(startIds);
      document.body.classList.add('is-reordering');

      const onMove = (ev: PointerEvent) => {
        const container = stackRef.current;
        if (!container) return;
        const cards = Array.from(
          container.querySelectorAll<HTMLElement>('[data-provider-id]'),
        );
        const order = [...liveOrderRef.current];
        const fromIdx = order.indexOf(id);
        if (fromIdx === -1) return;

        let targetIdx = fromIdx;
        for (let i = 0; i < cards.length; i++) {
          const el = cards[i];
          const elId = el.dataset.providerId;
          if (!elId || elId === id) continue;
          const rect = el.getBoundingClientRect();
          const midY = rect.top + rect.height / 2;
          const idxInOrder = order.indexOf(elId);
          if (idxInOrder === -1) continue;
          if (fromIdx < idxInOrder && ev.clientY > midY) {
            targetIdx = idxInOrder;
          } else if (fromIdx > idxInOrder && ev.clientY < midY) {
            targetIdx = Math.min(targetIdx, idxInOrder);
          }
        }

        if (targetIdx !== fromIdx) {
          order.splice(fromIdx, 1);
          order.splice(targetIdx, 0, id);
          liveOrderRef.current = order;
          setDragOrder([...order]);
        }
      };

      const onUp = () => {
        window.removeEventListener('pointermove', onMove);
        window.removeEventListener('pointerup', onUp);
        window.removeEventListener('pointercancel', onUp);
        document.body.classList.remove('is-reordering');

        const finalVisible = liveOrderRef.current;
        const changed = finalVisible.some((val, idx) => val !== startIds[idx]);
        setDraggingId(null);
        setDragOrder(null);

        if (changed) {
          const existing = settingsRef.current.provider_order ?? [];
          const visibleSet = new Set(finalVisible);
          const remaining = existing.filter((x) => !visibleSet.has(x));
          const merged = [...finalVisible, ...remaining];
          void updateSettings(
            { ...settingsRef.current, provider_order: merged },
            { notice: getCopy(settingsRef.current.language).orderSavedNotice },
          );
        }
      };

      window.addEventListener('pointermove', onMove);
      window.addEventListener('pointerup', onUp);
      window.addEventListener('pointercancel', onUp);
    },
    [displayedProviders, updateSettings],
  );

  const handleTitlebarMouseDown = useCallback((e: ReactMouseEvent<HTMLElement>) => {
    if (e.button !== 0 || e.detail === 2) return;
    const target = e.target as HTMLElement | null;
    if (target?.closest('button, input, select, a, [role="button"]')) return;
    void windowStartDragging();
  }, []);

  const handleTitlebarDoubleClick = useCallback((e: ReactMouseEvent<HTMLElement>) => {
    const target = e.target as HTMLElement | null;
    if (target?.closest('button, input, select, a, [role="button"]')) return;
    void windowToggleMaximize().then(setMaximized);
  }, []);

  const peakTone = summary.peakUsed >= 0 ? quotaTone(summary.peakUsed) : 'ok';
  const refreshText =
    settings.refresh_interval_secs > 0
      ? `${copy.autoRefreshLabel} ${Math.round(settings.refresh_interval_secs / 60)}${settings.language === 'tr' ? 'dk' : 'm'}`
      : copy.manualOnly;

  return (
    <div className={`desktop-frame ${maximized ? 'is-maximized' : ''}`}>
      <header
        className="titlebar"
        data-tauri-drag-region
        onMouseDown={handleTitlebarMouseDown}
        onDoubleClick={handleTitlebarDoubleClick}
      >
        <div className="brand-block" data-tauri-drag-region>
          <div className="brand-badge" aria-hidden="true">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none">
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
          <h1 className="brand-name">QuotaDeck</h1>
          {previewMode && <span className="env-tag">{copy.previewBadge}</span>}
          {refreshedAt && (
            <span className="topbar-live">
              <span className="live-pulse" aria-hidden="true" />
              {formatClockTime(refreshedAt, settings.language)}
            </span>
          )}
        </div>

        <div className="titlebar-spacer" data-tauri-drag-region />

        <div className="topbar-actions">
          {updateInfo?.update_available && updateInfo.latest_version && (
            <button
              type="button"
              className="btn btn-compact update-pill"
              onClick={() => setSettingsTab('general')}
            >
              <ArrowUpCircle size={13} />
              {copy.updatePillPrefix} v{updateInfo.latest_version}
            </button>
          )}
          <Tooltip text={copy.displayModeTooltip}>
            <div className="segmented">
              <button
                type="button"
                className={`seg-btn ${settings.display_mode === 'remaining' ? 'active' : ''}`}
                onClick={() =>
                  settings.display_mode !== 'remaining' &&
                  void updateSettings({ ...settings, display_mode: 'remaining' })
                }
              >
                {copy.displayRemaining}
              </button>
              <button
                type="button"
                className={`seg-btn ${settings.display_mode === 'used' ? 'active' : ''}`}
                onClick={() =>
                  settings.display_mode !== 'used' &&
                  void updateSettings({ ...settings, display_mode: 'used' })
                }
              >
                {copy.displayUsed}
              </button>
            </div>
          </Tooltip>

          <button
            type="button"
            className="btn btn-subtle btn-compact"
            onClick={() =>
              void updateSettings({
                ...settings,
                language: settings.language === 'tr' ? 'en' : 'tr',
              })
            }
            title={copy.settingsLanguage}
          >
            {settings.language.toUpperCase()}
          </button>

          <button
            type="button"
            className="btn btn-subtle btn-icon btn-compact"
            onClick={() =>
              void updateSettings({
                ...settings,
                theme: settings.theme === 'dark' ? 'light' : 'dark',
              })
            }
            title={settings.theme === 'dark' ? copy.themeLight : copy.themeDark}
            aria-label={settings.theme === 'dark' ? copy.themeLight : copy.themeDark}
          >
            {settings.theme === 'dark' ? <Sun size={13.5} /> : <Moon size={13.5} />}
          </button>

          <button
            type="button"
            className="btn btn-subtle btn-compact"
            onClick={() => setSettingsTab('general')}
          >
            <Settings size={13} />
            {copy.settings}
          </button>

          <button
            type="button"
            className="btn btn-primary btn-compact"
            onClick={() => void loadAll()}
            disabled={loading}
          >
            <RefreshCw size={12.5} className={loading ? 'spin' : ''} />
            {loading ? copy.refreshing : copy.refreshAll}
          </button>
        </div>

        <div className="window-controls" role="group" aria-label="Window Controls">
          <button
            type="button"
            className="win-btn"
            onClick={() => void windowMinimize()}
            title={copy.winMinimize}
            aria-label={copy.winMinimize}
          >
            <Minus size={14} strokeWidth={1.75} />
          </button>
          <button
            type="button"
            className="win-btn"
            onClick={() => void windowToggleMaximize().then(setMaximized)}
            title={maximized ? copy.winRestore : copy.winMaximize}
            aria-label={maximized ? copy.winRestore : copy.winMaximize}
          >
            {maximized ? (
              <RestoreIcon size={12} strokeWidth={1.75} />
            ) : (
              <Square size={11.5} strokeWidth={1.75} />
            )}
          </button>
          <button
            type="button"
            className="win-btn win-btn-close"
            onClick={() => void windowClose()}
            title={copy.winClose}
            aria-label={copy.winClose}
          >
            <X size={14} strokeWidth={1.75} />
          </button>
        </div>
      </header>

      <div className="app-shell">
        <section className="telemetry-strip" aria-label="Overview">
          <div className="telemetry-cell">
            <div className="telemetry-head">
              <span className="telemetry-label">
                <span className="telemetry-icon">
                  <Activity size={12} />
                </span>
                <span>{copy.statActive}</span>
              </span>
              <Tooltip text={copy.statActiveTip} iconSize={12} />
            </div>
            <div className="telemetry-value">{summary.activeCount}</div>
            <div className="telemetry-sub">{refreshText}</div>
          </div>

          <div className="telemetry-cell">
            <div className="telemetry-head">
              <span className="telemetry-label">
                <span className="telemetry-icon">
                  <Gauge size={12} />
                </span>
                <span>{copy.statPeakLoad}</span>
              </span>
              <Tooltip text={copy.statPeakLoadTip} iconSize={12} />
            </div>
            <div
              className={`telemetry-value ${
                summary.peakUsed >= 0 ? `tone-${peakTone}` : ''
              }`}
            >
              {summary.peakUsed >= 0 ? `${summary.peakUsed.toFixed(0)}%` : '—'}
            </div>
            <div className="telemetry-sub" title={summary.peakOwner}>
              {summary.peakOwner || '—'}
            </div>
          </div>

          <div className="telemetry-cell">
            <div className="telemetry-head">
              <span className="telemetry-label">
                <span className="telemetry-icon">
                  <Clock size={12} />
                </span>
                <span>{copy.statNextReset}</span>
              </span>
              <Tooltip text={copy.statNextResetTip} iconSize={12} />
            </div>
            <div className="telemetry-value">
              {summary.soonestSec !== null
                ? formatDuration(summary.soonestSec, settings.language)
                : '—'}
            </div>
            <div className="telemetry-sub" title={summary.soonestOwner}>
              {summary.soonestOwner || '—'}
            </div>
          </div>

          <div className="telemetry-cell">
            <div className="telemetry-head">
              <span className="telemetry-label">
                <span className="telemetry-icon">
                  <Wallet size={12} />
                </span>
                <span>{copy.statCredits}</span>
              </span>
              <Tooltip text={copy.statCreditsTip} iconSize={12} />
            </div>
            <div className="telemetry-value">{summary.creditDisplay}</div>
            <div className="telemetry-sub" title={summary.creditOwners}>
              {summary.creditOwners || copy.noCreditProviders}
            </div>
          </div>
        </section>

        {activeVisible.length > 0 && (
          <section className="workspace-bar">
            <div className="filter-tabs" role="tablist">
              {availableCategories.map(([key, label]) => (
                <button
                  key={key}
                  type="button"
                  role="tab"
                  aria-selected={category === key}
                  className={`filter-tab ${category === key ? 'active' : ''}`}
                  onClick={() => setCategory(key)}
                >
                  {label}
                </button>
              ))}
            </div>

            <div className="workspace-bar-right">
              {activeVisible.length >= 3 && (
                <div className="search-wrap">
                  <Search size={13} className="search-icon" />
                  <input
                    type="search"
                    className="search-input"
                    placeholder={copy.searchPlaceholder}
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                  />
                </div>
              )}
              <button
                type="button"
                className="btn btn-subtle"
                onClick={() => setSettingsTab('providers')}
              >
                <Plus size={13} />
                {copy.addProvider}
              </button>
            </div>
          </section>
        )}

        <main className="providers-section">
          {displayedProviders.length > 0 ? (
            <div className="providers-stack" ref={stackRef}>
              {displayedProviders.map((provider) => (
                <ProviderCard
                  key={provider.id}
                  provider={provider}
                  lang={settings.language}
                  copy={copy}
                  displayMode={settings.display_mode}
                  nowMs={nowMs}
                  pinned={settings.pinned_providers.includes(provider.id)}
                  refreshing={!!refreshingIds[provider.id]}
                  canDrag={displayedProviders.length > 1}
                  isDragging={draggingId === provider.id}
                  onDragStart={handleDragStart}
                  onTogglePin={handleTogglePin}
                  onRefresh={(id) => void handleRefreshOne(id)}
                  onConfigure={(p) => setModalProvider(p)}
                  onDisable={handleDisableProvider}
                />
              ))}
            </div>
          ) : (
            <div className="empty-state">
              <strong className="empty-title">
                {search.trim() ? copy.noMatchingProviders : copy.emptyConnectedTitle}
              </strong>
              {!search.trim() && (
                <>
                  <p className="empty-desc">{copy.emptyConnectedDesc}</p>
                  <button
                    type="button"
                    className="btn btn-primary"
                    onClick={() => setSettingsTab('providers')}
                  >
                    <Plus size={14} />
                    {copy.addProvider}
                  </button>
                </>
              )}
            </div>
          )}
        </main>

        <footer className="footer-bar">
          <span>
            {copy.lastUpdated}:{' '}
            {refreshedAt ? formatClockTime(refreshedAt, settings.language) : '—'}
          </span>
          <div className="footer-right">
            <button
              type="button"
              className="footer-github-link"
              onClick={() => void openExternalUrl('https://github.com/canyrtcn')}
              title={copy.githubProfileTooltip}
              aria-label={copy.githubProfileTooltip}
            >
              <svg
                width="13"
                height="13"
                viewBox="0 0 24 24"
                fill="currentColor"
                aria-hidden="true"
              >
                <path d="M12 0c6.63 0 12 5.276 12 11.79-.001 5.067-3.29 9.567-8.175 11.187-.6.118-.825-.25-.825-.56 0-.398.015-1.665.015-3.242 0-1.105-.375-1.813-.81-2.181 2.67-.295 5.475-1.297 5.475-5.822 0-1.297-.465-2.344-1.23-3.169.12-.295.54-1.503-.12-3.125 0 0-1.005-.324-3.3 1.209a11.32 11.32 0 00-3-.398c-1.02 0-2.04.133-3 .398-2.295-1.518-3.3-1.209-3.3-1.209-.66 1.622-.24 2.83-.12 3.125-.765.825-1.23 1.887-1.23 3.169 0 4.51 2.79 5.527 5.46 5.822-.345.294-.66.81-.765 1.577-.69.31-2.415.81-3.495-.973-.225-.354-.9-1.223-1.845-1.209-1.005.015-.405.56.015.781.51.28 1.095 1.327 1.23 1.666.24.663 1.02 1.93 4.035 1.385 0 .988.015 1.916.015 2.196 0 .31-.225.664-.825.56C3.303 21.374-.003 16.867 0 11.791 0 5.276 5.37 0 12 0z" />
              </svg>
              <span>@canyrtcn</span>
            </button>
            <span className="footer-sep" aria-hidden="true">
              ·
            </span>
            <span>QuotaDeck v{appVersion}</span>
          </div>
        </footer>
      </div>

      {settingsTab && (
        <SettingsModal
          settings={settings}
          providers={providers}
          initialTab={settingsTab}
          configPath={configPath}
          appVersion={appVersion}
          updateInfo={updateInfo}
          checkingUpdate={checkingUpdate}
          installingUpdate={installingUpdate}
          updateProgress={updateProgress}
          updateError={updateError}
          lang={settings.language}
          copy={copy}
          onCheckUpdates={() => void handleCheckForUpdates(false)}
          onInstallUpdate={() => void handleInstallUpdate()}
          onOpenReleasePage={(url) => void openExternalUrl(url)}
          onChange={(next) => {
            const tlsChanged = next.allow_insecure_tls !== settings.allow_insecure_tls;
            void updateSettings(next, {
              triggerReload: tlsChanged,
              recheckUpdates: tlsChanged,
            });
          }}
          onConfigureProvider={(p) => setModalProvider(p)}
          onClose={() => setSettingsTab(null)}
          escapeEnabled={!modalProvider}
        />
      )}

      {modalProvider && (
        <ConnectModal
          provider={modalProvider}
          lang={settings.language}
          copy={copy}
          onClose={() => setModalProvider(null)}
          onUpdated={handleProviderUpdated}
        />
      )}

      {toast && (
        <div className="toast">
          <span>{toast.message}</span>
          {toast.actionLabel && toast.onAction && (
            <button
              type="button"
              className="toast-action"
              onClick={toast.onAction}
            >
              {toast.actionLabel}
            </button>
          )}
        </div>
      )}
    </div>
  );
}

export default App;
