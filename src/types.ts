export type ProviderCategory = 'subscription' | 'coding_plan' | 'api_credits';

export type ProviderStatus =
  | 'ok'
  | 'warning'
  | 'critical'
  | 'needs_setup'
  | 'auth_expired'
  | 'error';

export interface QuotaWindow {
  id: string;
  label: string;
  used_percent: number;
  remaining_percent: number;
  reset_at: string | null;
  reset_after_seconds: number | null;
  window_seconds: number | null;
  detail: string | null;
  tooltip_tr: string;
  tooltip_en: string;
}

export interface CreditInfo {
  currency: string;
  balance: number | null;
  used: number | null;
  limit: number | null;
  note: string | null;
}

export interface AuthFieldOption {
  value: string;
  label_tr: string;
  label_en: string;
}

export interface AuthFieldDef {
  key: string;
  label_tr: string;
  label_en: string;
  placeholder_tr: string;
  placeholder_en: string;
  secret: boolean;
  required: boolean;
  options: AuthFieldOption[];
}

export interface HistoryPoint {
  ts: string;
  primary_used: number;
}

export interface ProviderSnapshot {
  id: string;
  name: string;
  short_name: string;
  category: ProviderCategory;
  accent_color: string;
  status: ProviderStatus;
  enabled: boolean;
  configured: boolean;
  has_saved_credentials: boolean;
  masked_key: string | null;
  saved_secondary: string | null;
  saved_custom_endpoint: string | null;
  source: string;
  source_detail: string | null;
  plan: string | null;
  windows: QuotaWindow[];
  credits: CreditInfo | null;
  history: HistoryPoint[];
  updated_at: string;
  error: string | null;
  setup_hint_tr: string;
  setup_hint_en: string;
  docs_url: string;
  auth_fields: AuthFieldDef[];
}

export interface AppSettings {
  language: 'tr' | 'en';
  theme: 'dark' | 'light';
  refresh_interval_secs: number;
  display_mode: 'remaining' | 'used';
  hide_unconfigured: boolean;
  close_to_tray?: boolean;
  launch_at_startup?: boolean;
  auto_check_updates?: boolean;
  allow_insecure_tls: boolean;
  enabled_providers: Record<string, boolean>;
  pinned_providers: string[];
  provider_order?: string[];
}

export interface DashboardState {
  providers: ProviderSnapshot[];
  settings: AppSettings;
  refreshed_at: string;
  config_path: string;
}

export interface SaveCredentialInput {
  provider_id: string;
  api_key?: string | null;
  secondary_value?: string | null;
  custom_endpoint?: string | null;
}

export interface ReleaseAsset {
  name: string;
  download_url: string;
  size: number;
}

export interface UpdateCheckResult {
  current_version: string;
  latest_version: string | null;
  update_available: boolean;
  status: 'up_to_date' | 'update_available' | 'no_releases' | string;
  release_name: string | null;
  release_notes: string | null;
  release_url: string;
  published_at: string | null;
  asset: ReleaseAsset | null;
}

export interface UpdateProgressEvent {
  downloaded: number;
  total: number | null;
  percent: number | null;
}
