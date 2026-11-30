import type { PointerEvent as ReactPointerEvent } from 'react';
import {
  AlertTriangle,
  Clock,
  EyeOff,
  GripVertical,
  KeyRound,
  Pin,
  RefreshCw,
  SlidersHorizontal,
} from 'lucide-react';
import type { Copy } from '../i18n/copy';
import type { ProviderSnapshot } from '../types';
import {
  formatCurrency,
  formatDuration,
  formatResetAbsolute,
  getRemainingSeconds,
  quotaTone,
} from '../utils/format';
import { ProviderLogo } from './ProviderLogo';
import { Sparkline } from './Sparkline';
import { Tooltip } from './Tooltip';

interface ProviderCardProps {
  provider: ProviderSnapshot;
  lang: 'tr' | 'en';
  copy: Copy;
  displayMode: 'remaining' | 'used';
  nowMs: number;
  pinned: boolean;
  refreshing: boolean;
  canDrag: boolean;
  isDragging: boolean;
  onDragStart: (id: string, e: ReactPointerEvent<HTMLButtonElement>) => void;
  onTogglePin: (id: string) => void;
  onRefresh: (id: string) => void;
  onConfigure: (provider: ProviderSnapshot) => void;
  onDisable: (provider: ProviderSnapshot) => void;
}

function statusMeta(status: ProviderSnapshot['status'], copy: Copy) {
  switch (status) {
    case 'ok':
      return { label: copy.statusOk, dot: 'ok' as const };
    case 'warning':
      return { label: copy.statusWarning, dot: 'warn' as const };
    case 'critical':
      return { label: copy.statusCritical, dot: 'crit' as const };
    case 'auth_expired':
      return { label: copy.statusAuthExpired, dot: 'warn' as const };
    case 'error':
      return { label: copy.statusError, dot: 'crit' as const };
    default:
      return { label: copy.statusNeedsSetup, dot: 'muted' as const };
  }
}

function sourceLabel(source: string, copy: Copy): string | null {
  if (source === 'auto') return copy.sourceAuto;
  if (source === 'manual') return copy.sourceManual;
  if (source === 'env') return copy.sourceEnv;
  return null;
}

export function ProviderCard({
  provider,
  lang,
  copy,
  displayMode,
  nowMs,
  pinned,
  refreshing,
  canDrag,
  isDragging,
  onDragStart,
  onTogglePin,
  onRefresh,
  onConfigure,
  onDisable,
}: ProviderCardProps) {
  const st = statusMeta(provider.status, copy);
  const src = sourceLabel(provider.source, copy);
  const primaryTone =
    provider.windows.length > 0 ? quotaTone(provider.windows[0].used_percent) : 'ok';

  const creditRatio =
    provider.credits &&
    provider.credits.balance !== null &&
    provider.credits.limit !== null &&
    provider.credits.limit > 0
      ? Math.max(
          0,
          Math.min(100, (provider.credits.balance / provider.credits.limit) * 100),
        )
      : null;
  const creditTone =
    creditRatio !== null ? quotaTone(100 - creditRatio) : ('ok' as const);

  return (
    <article
      data-provider-id={provider.id}
      className={`provider-card ${pinned ? 'is-pinned-card' : ''} ${
        isDragging ? 'is-dragging' : ''
      }`}
    >
      {canDrag && (
        <button
          type="button"
          className="drag-handle"
          onPointerDown={(e) => onDragStart(provider.id, e)}
          title={copy.dragReorderTooltip}
          aria-label={copy.dragReorderTooltip}
        >
          <GripVertical size={14} />
        </button>
      )}

      <div className="provider-col-info">
        <div className="provider-identity-block">
          <ProviderLogo
            id={provider.id}
            name={provider.name}
            size={20}
            tileSize={40}
            statusDot={st.dot}
            statusLabel={st.label}
          />
          <div className="provider-identity-text">
            <h3 className="provider-name" title={provider.name}>
              {provider.name}
            </h3>
            <div className="provider-tags">
              {provider.plan && <span className="meta-chip">{provider.plan}</span>}
              {src && (
                <Tooltip text={provider.source_detail || src}>
                  <span className="meta-source-chip">{src}</span>
                </Tooltip>
              )}
              {(provider.status === 'warning' ||
                provider.status === 'critical' ||
                provider.status === 'auth_expired' ||
                provider.status === 'error') && (
                <span className={`meta-status-chip chip-${st.dot}`}>{st.label}</span>
              )}
            </div>
          </div>
        </div>

        {provider.history.length >= 2 && (
          <div className="provider-trend">
            <span className="trend-caption">
              <span>{copy.trendLabel}</span>
              <Tooltip text={copy.trendTooltip} iconSize={11} />
            </span>
            <Sparkline
              points={provider.history}
              displayMode={displayMode}
              tone={primaryTone}
            />
          </div>
        )}
      </div>

      <div className="provider-col-metrics">
        {provider.windows.length > 0 && (
          <div className="windows-stack">
            {provider.windows.map((win) => {
              const tone = quotaTone(win.used_percent);
              const pct =
                displayMode === 'remaining' ? win.remaining_percent : win.used_percent;
              const modeTag =
                displayMode === 'remaining' ? copy.remainingShort : copy.usedShort;
              const remSecs = getRemainingSeconds(win, nowMs);
              const absReset = formatResetAbsolute(win.reset_at, lang);
              const tip = lang === 'en' ? win.tooltip_en : win.tooltip_tr;

              return (
                <div key={win.id} className="quota-row">
                  <div className="quota-head">
                    <span className="quota-label">
                      <span>{win.label}</span>
                      {tip && <Tooltip text={tip} iconSize={12} />}
                      {win.detail && <span className="quota-detail">{win.detail}</span>}
                    </span>

                    <div className="quota-numbers">
                      {remSecs !== null && (
                        <Tooltip text={absReset || copy.resetsIn}>
                          <span className="reset-pill">
                            <Clock size={10.5} />
                            {remSecs <= 0
                              ? copy.resetsNow
                              : formatDuration(remSecs, lang)}
                          </span>
                        </Tooltip>
                      )}
                      <span className={`quota-pct tone-${tone}`}>
                        {pct.toFixed(pct % 1 === 0 ? 0 : 1)}%
                        <span className="quota-pct-tag"> {modeTag}</span>
                      </span>
                    </div>
                  </div>

                  <div
                    className="bar-track"
                    role="progressbar"
                    aria-valuenow={Math.round(pct)}
                    aria-valuemin={0}
                    aria-valuemax={100}
                  >
                    <div
                      className={`bar-fill fill-${tone}`}
                      style={{ width: `${Math.max(1.5, Math.min(100, pct))}%` }}
                    />
                    <span className="bar-tick" style={{ left: '25%' }} aria-hidden="true" />
                    <span className="bar-tick" style={{ left: '50%' }} aria-hidden="true" />
                    <span className="bar-tick" style={{ left: '75%' }} aria-hidden="true" />
                  </div>
                </div>
              );
            })}
          </div>
        )}

        {provider.credits && (
          <div className="credit-panel">
            <div className="credit-head">
              <div className="credit-primary">
                <span className="credit-label">
                  <span>
                    {provider.credits.balance !== null
                      ? copy.balanceLabel
                      : copy.spentLabel}
                  </span>
                  <Tooltip
                    text={
                      provider.credits.note ||
                      (lang === 'tr'
                        ? 'Sağlayıcı API kredi bakiyesi ve harcama özeti.'
                        : 'Provider API credit balance and spend summary.')
                    }
                    iconSize={12}
                  />
                </span>
                <span className="credit-amount">
                  {provider.credits.balance !== null
                    ? formatCurrency(provider.credits.balance, provider.credits.currency)
                    : provider.credits.used !== null
                      ? formatCurrency(provider.credits.used, provider.credits.currency)
                      : '—'}
                </span>
              </div>

              {creditRatio !== null && (
                <span className={`quota-pct tone-${creditTone}`}>
                  {creditRatio.toFixed(creditRatio >= 99.5 ? 0 : 1)}%
                  <span className="quota-pct-tag"> {copy.remainingShort}</span>
                </span>
              )}
            </div>

            {creditRatio !== null && (
              <div
                className="bar-track"
                role="progressbar"
                aria-valuenow={Math.round(creditRatio)}
                aria-valuemin={0}
                aria-valuemax={100}
              >
                <div
                  className={`bar-fill fill-${creditTone}`}
                  style={{ width: `${Math.max(1.5, Math.min(100, creditRatio))}%` }}
                />
                <span className="bar-tick" style={{ left: '25%' }} aria-hidden="true" />
                <span className="bar-tick" style={{ left: '50%' }} aria-hidden="true" />
                <span className="bar-tick" style={{ left: '75%' }} aria-hidden="true" />
              </div>
            )}

            <div className="credit-chips">
              {provider.credits.balance !== null && provider.credits.used !== null && (
                <span className="credit-stat-chip">
                  {copy.spentLabel}:{' '}
                  <strong>
                    {formatCurrency(provider.credits.used, provider.credits.currency)}
                  </strong>
                </span>
              )}
              {provider.credits.limit !== null && (
                <span className="credit-stat-chip">
                  {copy.limitLabel}:{' '}
                  <strong>
                    {formatCurrency(provider.credits.limit, provider.credits.currency)}
                  </strong>
                </span>
              )}
              {provider.credits.note && (
                <span className="credit-note-inline">{provider.credits.note}</span>
              )}
            </div>
          </div>
        )}

        {provider.error && (
          <div
            className={`inline-alert ${
              provider.status === 'auth_expired' ? 'alert-warn' : 'alert-crit'
            }`}
          >
            <AlertTriangle size={14} style={{ flexShrink: 0, marginTop: 1 }} />
            <span className="alert-text">{provider.error}</span>
            <button
              type="button"
              className="btn btn-xs"
              onClick={() => onConfigure(provider)}
            >
              <KeyRound size={12} />
              {copy.configureBtn}
            </button>
          </div>
        )}
      </div>

      <div className="provider-col-actions">
        <div className="action-group">
          <button
            type="button"
            className={`icon-btn ${pinned ? 'is-pinned' : ''}`}
            onClick={() => onTogglePin(provider.id)}
            title={pinned ? copy.unpinTooltip : copy.pinTooltip}
            aria-label={pinned ? copy.unpinTooltip : copy.pinTooltip}
          >
            <Pin size={13} />
          </button>
          <button
            type="button"
            className="icon-btn"
            onClick={() => onRefresh(provider.id)}
            disabled={refreshing}
            title={copy.refreshOneTooltip}
            aria-label={copy.refreshOneTooltip}
          >
            <RefreshCw size={13} className={refreshing ? 'spin' : ''} />
          </button>
          <button
            type="button"
            className="icon-btn"
            onClick={() => onConfigure(provider)}
            title={copy.configureBtn}
            aria-label={copy.configureBtn}
          >
            <SlidersHorizontal size={13} />
          </button>
          <button
            type="button"
            className="icon-btn icon-btn-muted-danger"
            onClick={() => onDisable(provider)}
            title={copy.hideProviderTooltip}
            aria-label={copy.hideProviderTooltip}
          >
            <EyeOff size={13} />
          </button>
        </div>
      </div>
    </article>
  );
}
