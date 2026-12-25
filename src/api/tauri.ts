import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type {
  AppSettings,
  DashboardState,
  ProviderSnapshot,
  SaveCredentialInput,
  UpdateCheckResult,
  UpdateProgressEvent,
} from '../types';

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

const FALLBACK_SETTINGS: AppSettings = {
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

function buildBrowserPreviewState(): DashboardState {
  const now = new Date();
  const iso = now.toISOString();
  const plus3h = new Date(now.getTime() + 9540 * 1000).toISOString();
  const plus5d = new Date(now.getTime() + 447000 * 1000).toISOString();
  const plus90m = new Date(now.getTime() + 5100 * 1000).toISOString();
  const params = typeof window !== 'undefined' ? new URLSearchParams(window.location.search) : null;
  const themeParam = params?.get('theme') === 'dark' ? 'dark' : 'light';
  const langParam = params?.get('lang') === 'tr' ? 'tr' : 'en';

  return {
    refreshed_at: iso,
    config_path: '~/.config/QuotaDeck/config.json',
    settings: { ...FALLBACK_SETTINGS, theme: themeParam, language: langParam },
    providers: [
      {
        id: 'codex',
        name: 'OpenAI Codex / ChatGPT',
        short_name: 'Codex',
        category: 'subscription',
        accent_color: '#10b981',
        status: 'ok',
        enabled: true,
        configured: true,
        has_saved_credentials: false,
        masked_key: null,
        saved_secondary: null,
        saved_custom_endpoint: null,
        source: 'auto',
        source_detail: '~/.codex/auth.json',
        plan: 'ChatGPT Plus',
        windows: [
          {
            id: 'primary',
            label: '5-Hour Session',
            used_percent: 30,
            remaining_percent: 70,
            reset_at: plus3h,
            reset_after_seconds: 9540,
            window_seconds: 18000,
            detail: null,
            tooltip_tr: 'Codex kısa dönem (5 saatlik) kullanım penceresi yüzdesi.',
            tooltip_en: 'Codex short-term (5-hour rolling) usage window percentage.',
          },
          {
            id: 'secondary',
            label: 'Weekly Limit',
            used_percent: 48,
            remaining_percent: 52,
            reset_at: plus5d,
            reset_after_seconds: 447000,
            window_seconds: 604800,
            detail: null,
            tooltip_tr: 'Codex haftalık toplam kota kullanım oranı.',
            tooltip_en: 'Codex 7-day rolling quota utilization.',
          },
        ],
        credits: null,
        history: [
          { ts: iso, primary_used: 12 },
          { ts: iso, primary_used: 18 },
          { ts: iso, primary_used: 24 },
          { ts: iso, primary_used: 30 },
        ],
        updated_at: iso,
        error: null,
        setup_hint_tr: 'Codex CLI ile giriş yapın.',
        setup_hint_en: 'Sign in with Codex CLI.',
        docs_url: 'https://chatgpt.com/codex/settings/usage',
        auth_fields: [],
      },
      {
        id: 'antigravity',
        name: 'Google Antigravity',
        short_name: 'Antigravity',
        category: 'subscription',
        accent_color: '#6366f1',
        status: 'ok',
        enabled: true,
        configured: true,
        has_saved_credentials: false,
        masked_key: null,
        saved_secondary: null,
        saved_custom_endpoint: null,
        source: 'auto',
        source_detail: 'agy CLI',
        plan: 'Antigravity',
        windows: [
          {
            id: 'agy_0',
            label: 'Gemini · 5h',
            used_percent: 22,
            remaining_percent: 78,
            reset_at: plus90m,
            reset_after_seconds: 5100,
            window_seconds: 18000,
            detail: null,
            tooltip_tr: 'Gemini modelleri 5 saatlik kalan kota.',
            tooltip_en: 'Gemini models 5-hour remaining quota.',
          },
          {
            id: 'agy_1',
            label: 'Gemini · Weekly',
            used_percent: 15,
            remaining_percent: 85,
            reset_at: plus5d,
            reset_after_seconds: 345000,
            window_seconds: 604800,
            detail: null,
            tooltip_tr: 'Gemini modelleri haftalık kalan kota.',
            tooltip_en: 'Gemini models weekly remaining quota.',
          },
          {
            id: 'agy_2',
            label: 'Claude & GPT · Weekly',
            used_percent: 0,
            remaining_percent: 100,
            reset_at: null,
            reset_after_seconds: null,
            window_seconds: 604800,
            detail: null,
            tooltip_tr: 'Claude ve GPT modelleri haftalık kalan kota.',
            tooltip_en: 'Claude and GPT models weekly remaining quota.',
          },
        ],
        credits: null,
        history: [],
        updated_at: iso,
        error: null,
        setup_hint_tr: 'agy CLI oturumu otomatik algılanır.',
        setup_hint_en: 'Auto-detects agy CLI.',
        docs_url: 'https://antigravity.google',
        auth_fields: [],
      },
      {
        id: 'opencode',
        name: 'OpenCode (Go / Zen)',
        short_name: 'OpenCode',
        category: 'coding_plan',
        accent_color: '#f43f5e',
        status: 'ok',
        enabled: true,
        configured: true,
        has_saved_credentials: true,
        masked_key: 'sk-d••••0000',
        saved_secondary: null,
        saved_custom_endpoint: null,
        source: 'manual',
        source_detail: 'Manual API Key',
        plan: 'OpenCode Go',
        windows: [
          {
            id: 'opencode_rolling',
            label: '5-Hour Rolling',
            used_percent: 20,
            remaining_percent: 80,
            reset_at: plus3h,
            reset_after_seconds: 9540,
            window_seconds: 18000,
            detail: '~$2.40 / $12',
            tooltip_tr: 'OpenCode Go 5 saatlik kayan kota ($12 limit).',
            tooltip_en: 'OpenCode Go 5-hour rolling quota ($12 allowance).',
          },
          {
            id: 'opencode_monthly',
            label: 'Monthly Limit',
            used_percent: 35,
            remaining_percent: 65,
            reset_at: plus5d,
            reset_after_seconds: 447000,
            window_seconds: 2592000,
            detail: '~$21.00 / $60',
            tooltip_tr: 'OpenCode Go aylık kayan kota ($60 limit).',
            tooltip_en: 'OpenCode Go monthly rolling quota ($60 allowance).',
          },
        ],
        credits: null,
        history: [],
        updated_at: iso,
        error: null,
        setup_hint_tr: 'OpenCode Go API anahtarınızı girin.',
        setup_hint_en: 'Enter your OpenCode Go API key.',
        docs_url: 'https://opencode.ai/zen',
        auth_fields: [],
      },
      {
        id: 'openrouter',
        name: 'OpenRouter',
        short_name: 'OpenRouter',
        category: 'api_credits',
        accent_color: '#0ea5e9',
        status: 'ok',
        enabled: true,
        configured: true,
        has_saved_credentials: false,
        masked_key: null,
        saved_secondary: null,
        saved_custom_endpoint: null,
        source: 'auto',
        source_detail: '~/.local/share/opencode/auth.json',
        plan: 'Pay-as-you-go',
        windows: [],
        credits: {
          currency: 'USD',
          balance: 18.4,
          used: 1.6,
          limit: 20.0,
          note: 'Today $0.24 · Month $1.60',
        },
        history: [],
        updated_at: iso,
        error: null,
        setup_hint_tr: 'OpenRouter API anahtarı girin.',
        setup_hint_en: 'Enter OpenRouter API key.',
        docs_url: 'https://openrouter.ai/settings/credits',
        auth_fields: [],
      },
      {
        id: 'cursor',
        name: 'Cursor',
        short_name: 'Cursor',
        category: 'subscription',
        accent_color: '#a855f7',
        status: 'needs_setup',
        enabled: true,
        configured: false,
        has_saved_credentials: false,
        masked_key: null,
        saved_secondary: null,
        saved_custom_endpoint: null,
        source: 'none',
        source_detail: null,
        plan: null,
        windows: [],
        credits: null,
        history: [],
        updated_at: iso,
        error: null,
        setup_hint_tr: 'Cursor oturum çerezinizi girin.',
        setup_hint_en: 'Paste your Cursor session cookie.',
        docs_url: 'https://cursor.com/dashboard?tab=usage',
        auth_fields: [],
      },
      {
        id: 'zai',
        name: 'Z.AI / GLM Coding Plan',
        short_name: 'GLM / Z.AI',
        category: 'coding_plan',
        accent_color: '#06b6d4',
        status: 'needs_setup',
        enabled: true,
        configured: false,
        has_saved_credentials: false,
        masked_key: null,
        saved_secondary: null,
        saved_custom_endpoint: null,
        source: 'none',
        source_detail: null,
        plan: null,
        windows: [],
        credits: null,
        history: [],
        updated_at: iso,
        error: null,
        setup_hint_tr: 'Z.AI Coding Plan API anahtarınızı girin.',
        setup_hint_en: 'Enter your Z.AI Coding Plan API key.',
        docs_url: 'https://z.ai/manage-apikey/subscription',
        auth_fields: [],
      },
      {
        id: 'deepseek',
        name: 'DeepSeek API',
        short_name: 'DeepSeek',
        category: 'api_credits',
        accent_color: '#3b82f6',
        status: 'needs_setup',
        enabled: true,
        configured: false,
        has_saved_credentials: false,
        masked_key: null,
        saved_secondary: null,
        saved_custom_endpoint: null,
        source: 'none',
        source_detail: null,
        plan: null,
        windows: [],
        credits: null,
        history: [],
        updated_at: iso,
        error: null,
        setup_hint_tr: 'DeepSeek API anahtarınızı girin.',
        setup_hint_en: 'Enter your DeepSeek API key.',
        docs_url: 'https://platform.deepseek.com/usage',
        auth_fields: [],
      },
    ],
  };
}

export async function refreshAll(): Promise<DashboardState> {
  if (!isTauriRuntime()) {
    return buildBrowserPreviewState();
  }
  return invoke<DashboardState>('refresh_all');
}

export async function refreshProvider(providerId: string): Promise<ProviderSnapshot> {
  if (!isTauriRuntime()) {
    const state = buildBrowserPreviewState();
    const found = state.providers.find((p) => p.id === providerId);
    if (!found) throw new Error('Provider not found');
    return found;
  }
  return invoke<ProviderSnapshot>('refresh_provider', { providerId });
}

export async function saveSettings(settings: AppSettings): Promise<AppSettings> {
  if (!isTauriRuntime()) {
    return settings;
  }
  return invoke<AppSettings>('save_settings', { settings });
}

export async function saveProviderCredentials(input: SaveCredentialInput): Promise<ProviderSnapshot> {
  if (!isTauriRuntime()) {
    throw new Error('Desktop runtime required to persist credentials');
  }
  return invoke<ProviderSnapshot>('save_provider_credentials', { input });
}

export async function deleteProviderCredentials(providerId: string): Promise<ProviderSnapshot> {
  if (!isTauriRuntime()) {
    throw new Error('Desktop runtime required');
  }
  return invoke<ProviderSnapshot>('delete_provider_credentials', { providerId });
}

export async function testProviderCredentials(input: SaveCredentialInput): Promise<ProviderSnapshot> {
  if (!isTauriRuntime()) {
    throw new Error('Desktop runtime required');
  }
  return invoke<ProviderSnapshot>('test_provider_credentials', { input });
}

export async function windowMinimize(): Promise<void> {
  if (!isTauriRuntime()) return;
  await getCurrentWindow().minimize();
}

export async function windowToggleMaximize(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  const win = getCurrentWindow();
  await win.toggleMaximize();
  return win.isMaximized();
}

export async function windowClose(): Promise<void> {
  if (!isTauriRuntime()) return;
  await getCurrentWindow().close();
}

export async function windowIsMaximized(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return getCurrentWindow().isMaximized();
}

export async function windowStartDragging(): Promise<void> {
  if (!isTauriRuntime()) return;
  await getCurrentWindow().startDragging();
}

export async function subscribeWindowResize(cb: (maximized: boolean) => void): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  const win = getCurrentWindow();
  const unlisten = await win.onResized(async () => {
    try {
      cb(await win.isMaximized());
    } catch {
      // ignore transient resize errors
    }
  });
  return unlisten;
}

export async function showMainWindow(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke('show_main_window');
}

export async function quitApp(): Promise<void> {
  if (!isTauriRuntime()) return;
  await invoke('quit_app');
}

export async function subscribeTrayOpened(cb: () => void): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  return listen('tray-opened', () => cb());
}

export async function subscribeSettingsUpdated(
  cb: (settings: AppSettings) => void,
): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  return listen<AppSettings>('settings-updated', (ev) => cb(ev.payload));
}

export async function subscribeDashboardUpdated(
  cb: (state: DashboardState) => void,
): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  return listen<DashboardState>('dashboard-updated', (ev) => cb(ev.payload));
}

export async function subscribeProviderUpdated(
  cb: (snapshot: ProviderSnapshot) => void,
): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  return listen<ProviderSnapshot>('provider-updated', (ev) => cb(ev.payload));
}

export async function getAppVersion(): Promise<string> {
  if (!isTauriRuntime()) return '0.1.2';
  return invoke<string>('get_app_version');
}

export async function checkForUpdates(): Promise<UpdateCheckResult> {
  if (!isTauriRuntime()) {
    return {
      current_version: '0.1.2',
      latest_version: '0.1.2',
      update_available: false,
      status: 'up_to_date',
      release_name: null,
      release_notes: null,
      release_url: 'https://github.com/canyrtcn/QuotaDeck/releases',
      published_at: null,
      asset: null,
    };
  }
  return invoke<UpdateCheckResult>('check_for_updates');
}

export async function installUpdate(assetUrl: string, assetName: string): Promise<string> {
  if (!isTauriRuntime()) {
    throw new Error('Desktop runtime required to install updates');
  }
  return invoke<string>('install_update', { assetUrl, assetName });
}

export async function openExternalUrl(url: string): Promise<void> {
  if (!isTauriRuntime()) {
    window.open(url, '_blank', 'noopener,noreferrer');
    return;
  }
  await invoke('open_external_url', { url });
}

export async function subscribeUpdateProgress(
  cb: (ev: UpdateProgressEvent) => void,
): Promise<() => void> {
  if (!isTauriRuntime()) return () => {};
  return listen<UpdateProgressEvent>('update-download-progress', (ev) => cb(ev.payload));
}
