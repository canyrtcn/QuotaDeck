import type { QuotaWindow } from '../types';

export function getRemainingSeconds(
  w: QuotaWindow,
  nowMs: number,
  updatedAt?: string | null,
): number | null {
  if (w.reset_at) {
    const target = Date.parse(w.reset_at);
    if (!Number.isNaN(target) && target > 86_400_000) {
      return Math.max(0, Math.floor((target - nowMs) / 1000));
    }
  }
  if (typeof w.reset_after_seconds === 'number' && w.reset_after_seconds >= 0) {
    if (updatedAt) {
      const base = Date.parse(updatedAt);
      if (!Number.isNaN(base)) {
        const elapsed = Math.max(0, Math.floor((nowMs - base) / 1000));
        return Math.max(0, w.reset_after_seconds - elapsed);
      }
    }
    return w.reset_after_seconds;
  }
  return null;
}

export function formatDuration(totalSeconds: number, lang: 'tr' | 'en'): string {
  if (totalSeconds <= 0) {
    return lang === 'tr' ? 'Şimdi' : 'Now';
  }
  const days = Math.floor(totalSeconds / 86400);
  const hours = Math.floor((totalSeconds % 86400) / 3600);
  const mins = Math.floor((totalSeconds % 3600) / 60);

  if (lang === 'tr') {
    if (days > 0) return `${days}g ${hours}s`;
    if (hours > 0) return `${hours}s ${mins}dk`;
    return `${Math.max(1, mins)}dk`;
  }
  if (days > 0) return `${days}d ${hours}h`;
  if (hours > 0) return `${hours}h ${mins}m`;
  return `${Math.max(1, mins)}m`;
}

export function formatCurrency(amount: number, currency: string): string {
  const sym =
    currency === 'USD' ? '$' : currency === 'EUR' ? '€' : currency === 'CNY' ? '¥' : `${currency} `;
  const abs = Math.abs(amount);
  const decimals = abs > 0 && abs < 0.1 ? 4 : 2;
  return `${sym}${amount.toFixed(decimals)}`;
}

export function formatClockTime(iso: string, lang: 'tr' | 'en'): string {
  const dt = new Date(iso);
  if (Number.isNaN(dt.getTime())) return '—';
  return dt.toLocaleTimeString(lang === 'tr' ? 'tr-TR' : 'en-US', {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  });
}

export function formatResetAbsolute(iso: string | null, lang: 'tr' | 'en'): string {
  if (!iso) return '';
  const dt = new Date(iso);
  if (Number.isNaN(dt.getTime())) return '';
  return dt.toLocaleString(lang === 'tr' ? 'tr-TR' : 'en-US', {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function quotaTone(usedPercent: number): 'ok' | 'warn' | 'crit' {
  if (usedPercent >= 90) return 'crit';
  if (usedPercent >= 75) return 'warn';
  return 'ok';
}
