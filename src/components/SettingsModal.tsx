import { useEffect, useMemo, useState } from 'react';
import {
  Download,
  ExternalLink,
  KeyRound,
  Moon,
  Plus,
  RefreshCw,
  Search,
  Sun,
  X,
} from 'lucide-react';
import type { Copy } from '../i18n/copy';
import type {
  AppSettings,
  ProviderSnapshot,
  UpdateCheckResult,
  UpdateProgressEvent,
} from '../types';
import { ProviderLogo } from './ProviderLogo';

export type SettingsTab = 'general' | 'providers';

interface SettingsModalProps {
  settings: AppSettings;
  providers: ProviderSnapshot[];
  initialTab: SettingsTab;
  configPath: string;
  appVersion: string;
  updateInfo: UpdateCheckResult | null;
  checkingUpdate: boolean;
  installingUpdate: boolean;
  updateProgress: UpdateProgressEvent | null;
  updateError: string | null;
  lang: 'tr' | 'en';
  copy: Copy;
  onCheckUpdates: () => void;
  onInstallUpdate: () => void;
  onOpenReleasePage: (url: string) => void;
  onChange: (next: AppSettings) => void;
  onConfigureProvider: (provider: ProviderSnapshot) => void;
  onClose: () => void;
  escapeEnabled?: boolean;
}

function isDetectedOrConnected(p: ProviderSnapshot): boolean {
  return (
    p.configured ||
    p.has_saved_credentials ||
    p.status === 'error' ||
    p.status === 'auth_expired'
  );
}

function categoryLabel(cat: ProviderSnapshot['category'], copy: Copy): string {
  if (cat === 'subscription') return copy.catSubscription;
  if (cat === 'coding_plan') return copy.catCodingPlan;
  return copy.catApiCredits;
}

function sourceLabel(source: string, copy: Copy): string | null {
  if (source === 'auto') return copy.sourceAuto;
  if (source === 'manual') return copy.sourceManual;
  if (source === 'env') return copy.sourceEnv;
  return null;
}

export function SettingsModal({
  settings,
  providers,
  initialTab,
  configPath,
  appVersion,
  updateInfo,
  checkingUpdate,
  installingUpdate,
  updateProgress,
  updateError,
  lang,
  copy,
  onCheckUpdates,
  onInstallUpdate,
  onOpenReleasePage,
  onChange,
  onConfigureProvider,
  onClose,
  escapeEnabled = true,
}: SettingsModalProps) {
  const [tab, setTab] = useState<SettingsTab>(initialTab);
  const [query, setQuery] = useState('');

  useEffect(() => {
    if (!escapeEnabled) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [escapeEnabled, onClose]);

  const patch = (partial: Partial<AppSettings>) => {
    onChange({ ...settings, ...partial });
  };

  const toggleProviderVisible = (id: string) => {
    const currentlyEnabled = settings.enabled_providers[id] !== false;
    patch({
      enabled_providers: {
        ...settings.enabled_providers,
        [id]: !currentlyEnabled,
      },
    });
  };

  const { detectedList, manualList } = useMemo(() => {
    const q = query.trim().toLowerCase();
    const filtered = providers.filter((p) => {
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.short_name.toLowerCase().includes(q) ||
        p.id.toLowerCase().includes(q)
      );
    });
    const detected: ProviderSnapshot[] = [];
    const manual: ProviderSnapshot[] = [];
    for (const p of filtered) {
      if (isDetectedOrConnected(p)) {
        detected.push(p);
      } else {
        manual.push(p);
      }
    }
    detected.sort((a, b) => a.name.localeCompare(b.name));
    manual.sort((a, b) => a.name.localeCompare(b.name));
    return { detectedList: detected, manualList: manual };
  }, [providers, query]);

  return (
    <div
      className="modal-backdrop"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        className="modal-panel modal-wide"
        role="dialog"
        aria-modal="true"
        aria-label={copy.settingsTitle}
      >
        <div className="modal-header">
          <div className="modal-header-left">
            <h2 className="modal-title">{copy.settingsTitle}</h2>
            <div className="segmented" role="tablist">
              <button
                type="button"
                role="tab"
                aria-selected={tab === 'general'}
                className={`seg-btn ${tab === 'general' ? 'active' : ''}`}
                onClick={() => setTab('general')}
              >
                {copy.settingsTabGeneral}
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={tab === 'providers'}
                className={`seg-btn ${tab === 'providers' ? 'active' : ''}`}
                onClick={() => setTab('providers')}
              >
                {copy.settingsTabProviders}
              </button>
            </div>
          </div>
          <button
            type="button"
            className="icon-btn"
            onClick={onClose}
            aria-label={copy.modalCancelBtn}
          >
            <X size={15} />
          </button>
        </div>

        {tab === 'general' ? (
          <div className="modal-body">
            <div className="setting-row">
              <div className="setting-meta">
                <span className="field-label">{copy.settingsLanguage}</span>
              </div>
              <div className="segmented">
                <button
                  type="button"
                  className={`seg-btn ${settings.language === 'tr' ? 'active' : ''}`}
                  onClick={() => patch({ language: 'tr' })}
                >
                  Türkçe
                </button>
                <button
                  type="button"
                  className={`seg-btn ${settings.language === 'en' ? 'active' : ''}`}
                  onClick={() => patch({ language: 'en' })}
                >
                  English
                </button>
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-meta">
                <span className="field-label">{copy.settingsTheme}</span>
              </div>
              <div className="segmented">
                <button
                  type="button"
                  className={`seg-btn ${settings.theme === 'dark' ? 'active' : ''}`}
                  onClick={() => patch({ theme: 'dark' })}
                >
                  <Moon size={12} />
                  {copy.themeDark}
                </button>
                <button
                  type="button"
                  className={`seg-btn ${settings.theme === 'light' ? 'active' : ''}`}
                  onClick={() => patch({ theme: 'light' })}
                >
                  <Sun size={12} />
                  {copy.themeLight}
                </button>
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-meta">
                <span className="field-label">{copy.settingsDisplayMode}</span>
              </div>
              <div className="segmented">
                <button
                  type="button"
                  className={`seg-btn ${settings.display_mode === 'remaining' ? 'active' : ''}`}
                  onClick={() => patch({ display_mode: 'remaining' })}
                >
                  {copy.displayRemaining}
                </button>
                <button
                  type="button"
                  className={`seg-btn ${settings.display_mode === 'used' ? 'active' : ''}`}
                  onClick={() => patch({ display_mode: 'used' })}
                >
                  {copy.displayUsed}
                </button>
              </div>
            </div>

            <div className="setting-row">
              <div className="setting-meta">
                <span className="field-label">{copy.settingsRefreshInterval}</span>
              </div>
              <select
                className="field-select compact-select"
                value={settings.refresh_interval_secs}
                onChange={(e) =>
                  patch({ refresh_interval_secs: Number(e.target.value) })
                }
              >
                <option value={60}>{copy.interval60}</option>
                <option value={120}>{copy.interval120}</option>
                <option value={300}>{copy.interval300}</option>
                <option value={600}>{copy.interval600}</option>
                <option value={0}>{copy.interval0}</option>
              </select>
            </div>

            <div className="setting-row">
              <div className="setting-meta">
                <span className="field-label">{copy.settingsCloseToTray}</span>
                <span className="setting-hint">{copy.settingsCloseToTrayHint}</span>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={settings.close_to_tray !== false}
                className={`switch ${settings.close_to_tray !== false ? 'on' : ''}`}
                onClick={() =>
                  patch({ close_to_tray: !(settings.close_to_tray !== false) })
                }
              >
                <span className="switch-thumb" />
              </button>
            </div>

            <div className="setting-row">
              <div className="setting-meta">
                <span className="field-label">{copy.settingsLaunchAtStartup}</span>
                <span className="setting-hint">{copy.settingsLaunchAtStartupHint}</span>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={Boolean(settings.launch_at_startup)}
                className={`switch ${settings.launch_at_startup ? 'on' : ''}`}
                onClick={() =>
                  patch({ launch_at_startup: !settings.launch_at_startup })
                }
              >
                <span className="switch-thumb" />
              </button>
            </div>

            <div className="setting-row">
              <div className="setting-meta">
                <span className="field-label">{copy.settingsAutoUpdates}</span>
                <span className="setting-hint">{copy.settingsAutoUpdatesHint}</span>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={settings.auto_check_updates !== false}
                className={`switch ${settings.auto_check_updates !== false ? 'on' : ''}`}
                onClick={() =>
                  patch({ auto_check_updates: !(settings.auto_check_updates !== false) })
                }
              >
                <span className="switch-thumb" />
              </button>
            </div>

            <div className="setting-row">
              <div className="setting-meta">
                <span className="field-label">{copy.settingsTlsLabel}</span>
                <span className="setting-hint">{copy.settingsTlsHint}</span>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={settings.allow_insecure_tls}
                className={`switch ${settings.allow_insecure_tls ? 'on' : ''}`}
                onClick={() =>
                  patch({ allow_insecure_tls: !settings.allow_insecure_tls })
                }
              >
                <span className="switch-thumb" />
              </button>
            </div>

            <div className="update-box">
              <div className="update-box-head">
                <div className="setting-meta">
                  <span className="field-label">
                    {copy.settingsUpdatesLabel} · v{appVersion}
                  </span>
                  <span className="setting-hint">
                    {updateError
                      ? updateError
                      : updateInfo?.update_available && updateInfo.latest_version
                        ? `${copy.updateAvailablePrefix}: v${updateInfo.latest_version}`
                        : updateInfo?.status === 'no_releases'
                          ? copy.updateNoReleases
                          : updateInfo
                            ? copy.updateUpToDate
                            : 'GitHub Releases'}
                  </span>
                </div>
                <button
                  type="button"
                  className="btn btn-xs"
                  onClick={onCheckUpdates}
                  disabled={checkingUpdate || installingUpdate}
                >
                  <RefreshCw size={12} className={checkingUpdate ? 'spin' : ''} />
                  {checkingUpdate ? copy.checkingUpdates : copy.checkUpdatesBtn}
                </button>
              </div>

              {updateInfo?.update_available && (
                <div className="update-available-panel">
                  {updateInfo.release_notes && (
                    <p className="update-notes">{updateInfo.release_notes}</p>
                  )}
                  {installingUpdate && updateProgress && (
                    <div className="update-progress-track">
                      <div
                        className="update-progress-fill"
                        style={{ width: `${updateProgress.percent ?? 20}%` }}
                      />
                    </div>
                  )}
                  <div className="update-actions">
                    {updateInfo.asset && (
                      <button
                        type="button"
                        className="btn btn-primary btn-xs"
                        onClick={onInstallUpdate}
                        disabled={installingUpdate}
                      >
                        <Download size={12} />
                        {installingUpdate
                          ? `${copy.updateDownloading} ${updateProgress?.percent ?? 0}%`
                          : copy.updateDownloadInstallBtn}
                      </button>
                    )}
                    <button
                      type="button"
                      className="btn btn-xs"
                      onClick={() => onOpenReleasePage(updateInfo.release_url)}
                    >
                      <ExternalLink size={12} />
                      {copy.updateViewRelease}
                    </button>
                  </div>
                </div>
              )}
            </div>

            <div className="config-path-box">
              <span className="config-path-label">{copy.settingsConfigPath}</span>
              <code className="config-path-code">{configPath}</code>
            </div>
          </div>
        ) : (
          <div className="modal-body providers-settings-body">
            <p className="settings-lead">{copy.settingsProvidersHint}</p>

            <div className="search-wrap full-search">
              <Search size={13} className="search-icon" />
              <input
                type="search"
                className="search-input"
                placeholder={copy.settingsProvidersSearch}
                value={query}
                onChange={(e) => setQuery(e.target.value)}
              />
            </div>

            <div className="provider-manage-scroll">
              {detectedList.length > 0 && (
                <div className="provider-manage-group">
                  <div className="group-heading">
                    <span>{copy.settingsDetectedGroup}</span>
                    <span className="group-count">{detectedList.length}</span>
                  </div>
                  <div className="manage-list">
                    {detectedList.map((p) => {
                      const visible = settings.enabled_providers[p.id] !== false;
                      const src = sourceLabel(p.source, copy);
                      const dot =
                        p.status === 'error' || p.status === 'critical'
                          ? 'crit'
                          : p.status === 'warning' || p.status === 'auth_expired'
                            ? 'warn'
                            : 'ok';
                      return (
                        <div key={p.id} className="manage-item">
                          <div className="manage-item-left">
                            <ProviderLogo
                              id={p.id}
                              name={p.name}
                              size={16}
                              tileSize={32}
                              statusDot={dot}
                            />
                            <div className="manage-item-info">
                              <div className="manage-item-title">{p.name}</div>
                              <div className="manage-item-sub">
                                <span>{categoryLabel(p.category, copy)}</span>
                                {src && (
                                  <>
                                    <span className="meta-sep">·</span>
                                    <span>{src}</span>
                                  </>
                                )}
                                {p.plan && (
                                  <>
                                    <span className="meta-sep">·</span>
                                    <span>{p.plan}</span>
                                  </>
                                )}
                              </div>
                            </div>
                          </div>

                          <div className="manage-item-actions">
                            <button
                              type="button"
                              className="btn btn-xs"
                              onClick={() => onConfigureProvider(p)}
                            >
                              <KeyRound size={12} />
                              {copy.configureBtn}
                            </button>
                            <button
                              type="button"
                              role="switch"
                              aria-checked={visible}
                              aria-label={`${copy.settingsShowOnHome}: ${p.name}`}
                              title={copy.settingsShowOnHome}
                              className={`switch ${visible ? 'on' : ''}`}
                              onClick={() => toggleProviderVisible(p.id)}
                            >
                              <span className="switch-thumb" />
                            </button>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </div>
              )}

              {manualList.length > 0 && (
                <div className="provider-manage-group">
                  <div className="group-heading">
                    <span>{copy.settingsManualGroup}</span>
                    <span className="group-count">{manualList.length}</span>
                  </div>
                  <div className="manage-list">
                    {manualList.map((p) => {
                      const hint = lang === 'en' ? p.setup_hint_en : p.setup_hint_tr;
                      return (
                        <div key={p.id} className="manage-item" title={hint}>
                          <div className="manage-item-left">
                            <ProviderLogo
                              id={p.id}
                              name={p.name}
                              size={16}
                              tileSize={32}
                            />
                            <div className="manage-item-info">
                              <div className="manage-item-title">{p.name}</div>
                              <div className="manage-item-sub">
                                <span>{categoryLabel(p.category, copy)}</span>
                              </div>
                            </div>
                          </div>
                          <div className="manage-item-actions">
                            <button
                              type="button"
                              className="btn btn-xs"
                              onClick={() => onConfigureProvider(p)}
                            >
                              <Plus size={12} />
                              {copy.connectBtn}
                            </button>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                </div>
              )}

              {detectedList.length === 0 && manualList.length === 0 && (
                <div className="empty-inline">{copy.noMatchingProviders}</div>
              )}
            </div>
          </div>
        )}

        <div className="modal-footer">
          <div className="modal-footer-right">
            <button type="button" className="btn btn-primary" onClick={onClose}>
              {copy.modalCancelBtn}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
