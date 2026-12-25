pub mod autostart;
pub mod http;
pub mod models;
pub mod providers;
pub mod storage;
pub mod updater;

use models::{AppSettings, DashboardState, ProviderSecretConfig, ProviderSnapshot, SaveCredentialInput};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, PhysicalPosition, Rect, WindowEvent};

const TRAY_ICON_ID: &str = "main-tray";

struct TrayMenuState {
    preview_item: MenuItem<tauri::Wry>,
    show_item: MenuItem<tauri::Wry>,
    autostart_item: CheckMenuItem<tauri::Wry>,
    quit_item: MenuItem<tauri::Wry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TrayLabels {
    preview: &'static str,
    show: &'static str,
    autostart: &'static str,
    quit: &'static str,
    tooltip: &'static str,
}

fn tray_labels_for_lang(lang: &str) -> TrayLabels {
    if lang.eq_ignore_ascii_case("tr") {
        TrayLabels {
            preview: "Hızlı Önizleme",
            show: "QuotaDeck'i Aç",
            autostart: "PC Açılırken Otomatik Başla",
            quit: "Çıkış",
            tooltip: "QuotaDeck — AI Kota Takibi",
        }
    } else {
        TrayLabels {
            preview: "Quick Preview",
            show: "Open QuotaDeck",
            autostart: "Start Automatically With PC",
            quit: "Quit",
            tooltip: "QuotaDeck — AI Quota Monitor",
        }
    }
}

fn sync_tray_menu(app: &tauri::AppHandle, settings: &AppSettings) {
    let labels = tray_labels_for_lang(&settings.language);
    if let Some(state) = app.try_state::<TrayMenuState>() {
        let _ = state.preview_item.set_text(labels.preview);
        let _ = state.show_item.set_text(labels.show);
        let _ = state.autostart_item.set_text(labels.autostart);
        let _ = state.autostart_item.set_checked(settings.launch_at_startup);
        let _ = state.quit_item.set_text(labels.quit);
    }
    if let Some(tray) = app.tray_by_id(TRAY_ICON_ID) {
        let _ = tray.set_tooltip(Some(labels.tooltip));
    }
}

fn toggle_autostart_from_tray(app: &tauri::AppHandle) {
    let target = !autostart::is_enabled();
    let mut cfg = storage::load_config();
    match autostart::set_enabled(target) {
        Ok(()) => {
            cfg.settings.launch_at_startup = target;
            let _ = storage::save_config(&cfg);
            sync_tray_menu(app, &cfg.settings);
            let _ = app.emit("settings-updated", &cfg.settings);
        }
        Err(_) => {
            cfg.settings.launch_at_startup = autostart::is_enabled();
            sync_tray_menu(app, &cfg.settings);
        }
    }
}

#[tauri::command]
async fn refresh_all(app: tauri::AppHandle) -> Result<DashboardState, String> {
    let mut cfg = storage::load_config();
    let os_autostart = autostart::is_enabled();
    if cfg.settings.launch_at_startup != os_autostart {
        cfg.settings.launch_at_startup = os_autostart;
        let _ = storage::save_config(&cfg);
    }
    sync_tray_menu(&app, &cfg.settings);
    let providers = providers::fetch_all(&cfg).await?;
    // Re-read latest persisted settings so mid-refresh language/tray toggles are not overwritten.
    let mut latest_settings = storage::load_config().settings;
    latest_settings.launch_at_startup = autostart::is_enabled();
    sync_tray_menu(&app, &latest_settings);
    let state = DashboardState {
        providers,
        settings: latest_settings,
        refreshed_at: providers::helpers::now_iso(),
        config_path: storage::config_file_path().display().to_string(),
    };
    let _ = app.emit("dashboard-updated", &state);
    Ok(state)
}

#[tauri::command]
async fn refresh_provider(
    app: tauri::AppHandle,
    provider_id: String,
) -> Result<ProviderSnapshot, String> {
    let cfg = storage::load_config();
    let snap = providers::fetch_single(&cfg, &provider_id).await?;
    let _ = app.emit("provider-updated", &snap);
    Ok(snap)
}

#[tauri::command]
fn save_settings(app: tauri::AppHandle, mut settings: AppSettings) -> Result<AppSettings, String> {
    let mut cfg = storage::load_config();
    let prev_autostart = cfg.settings.launch_at_startup;
    let autostart_changed = settings.launch_at_startup != prev_autostart;
    if autostart_changed {
        autostart::set_enabled(settings.launch_at_startup)?;
    } else {
        settings.launch_at_startup = autostart::is_enabled();
    }
    cfg.settings = settings.clone();
    if let Err(err) = storage::save_config(&cfg) {
        if autostart_changed {
            let _ = autostart::set_enabled(prev_autostart);
        }
        return Err(err);
    }
    sync_tray_menu(&app, &settings);
    let _ = app.emit("settings-updated", &settings);
    Ok(settings)
}

#[tauri::command]
async fn save_provider_credentials(
    app: tauri::AppHandle,
    input: SaveCredentialInput,
) -> Result<ProviderSnapshot, String> {
    let mut cfg = storage::load_config();
    let entry = cfg
        .credentials
        .entry(input.provider_id.clone())
        .or_insert_with(ProviderSecretConfig::default);

    if let Some(key) = input.api_key {
        let trimmed = key.trim().to_string();
        if !trimmed.is_empty() {
            entry.api_key = Some(trimmed);
        }
    }
    if let Some(sec) = input.secondary_value {
        let trimmed = sec.trim().to_string();
        entry.secondary_value = if trimmed.is_empty() { None } else { Some(trimmed) };
    }
    if let Some(ep) = input.custom_endpoint {
        let trimmed = ep.trim().to_string();
        entry.custom_endpoint = if trimmed.is_empty() { None } else { Some(trimmed) };
    }

    cfg.settings
        .enabled_providers
        .insert(input.provider_id.clone(), true);
    storage::save_config(&cfg)?;
    let _ = app.emit("settings-updated", &cfg.settings);
    let snap = providers::fetch_single(&cfg, &input.provider_id).await?;
    let _ = app.emit("provider-updated", &snap);
    Ok(snap)
}

#[tauri::command]
async fn delete_provider_credentials(
    app: tauri::AppHandle,
    provider_id: String,
) -> Result<ProviderSnapshot, String> {
    let mut cfg = storage::load_config();
    cfg.credentials.remove(&provider_id);
    storage::save_config(&cfg)?;
    let snap = providers::fetch_single(&cfg, &provider_id).await?;
    let _ = app.emit("provider-updated", &snap);
    Ok(snap)
}

#[tauri::command]
async fn test_provider_credentials(input: SaveCredentialInput) -> Result<ProviderSnapshot, String> {
    let mut cfg = storage::load_config();
    let mut merged = cfg.credentials.get(&input.provider_id).cloned().unwrap_or_default();
    if let Some(key) = input.api_key {
        let trimmed = key.trim().to_string();
        if !trimmed.is_empty() {
            merged.api_key = Some(trimmed);
        }
    }
    if let Some(sec) = input.secondary_value {
        let trimmed = sec.trim().to_string();
        merged.secondary_value = if trimmed.is_empty() { None } else { Some(trimmed) };
    }
    if let Some(ep) = input.custom_endpoint {
        let trimmed = ep.trim().to_string();
        merged.custom_endpoint = if trimmed.is_empty() { None } else { Some(trimmed) };
    }
    cfg.credentials.insert(input.provider_id.clone(), merged);
    providers::fetch_single(&cfg, &input.provider_id).await
}

fn open_main(app: &tauri::AppHandle) {
    if let Some(pop) = app.get_webview_window("tray-popover") {
        let _ = pop.hide();
    }
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

#[tauri::command]
fn show_main_window(app: tauri::AppHandle) {
    open_main(&app);
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn get_app_version() -> String {
    updater::current_version().to_string()
}

#[tauri::command]
async fn check_for_updates() -> Result<updater::UpdateCheckResult, String> {
    let cfg = storage::load_config();
    updater::check_for_updates(cfg.settings.allow_insecure_tls).await
}

#[tauri::command]
async fn install_update(
    app: tauri::AppHandle,
    asset_url: String,
    asset_name: String,
) -> Result<String, String> {
    let cfg = storage::load_config();
    updater::download_and_install_update(&app, &asset_url, &asset_name, cfg.settings.allow_insecure_tls).await
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    updater::open_external_url(&url)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MonitorRect {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

fn compute_tray_popover_position(
    monitor: MonitorRect,
    work_area: MonitorRect,
    tray_center: Option<(i32, i32)>,
    pop_w: i32,
    pop_h: i32,
    margin: i32,
) -> (i32, i32) {
    let min_x = work_area.x + margin;
    let min_y = work_area.y + margin;
    let max_x = work_area.x + work_area.width - margin;
    let max_y = work_area.y + work_area.height - margin;

    let x_hi = (max_x - pop_w).max(min_x);
    let x = match tray_center {
        Some((icon_cx, _)) => (icon_cx - pop_w / 2).clamp(min_x, x_hi),
        None => x_hi,
    };

    let anchor_bottom = match tray_center {
        Some((_, icon_cy)) => icon_cy >= monitor.y + monitor.height / 2,
        None => {
            if cfg!(target_os = "macos") {
                false
            } else {
                let top_inset = (work_area.y - monitor.y).max(0);
                let bottom_inset =
                    ((monitor.y + monitor.height) - (work_area.y + work_area.height)).max(0);
                bottom_inset >= top_inset
            }
        }
    };

    let y_hi = (max_y - pop_h).max(min_y);
    let y = if anchor_bottom { y_hi } else { min_y };

    (x, y)
}

fn position_and_show_tray_popover(app: &tauri::AppHandle, tray_rect: Option<Rect>, toggle: bool) {
    let Some(pop) = app.get_webview_window("tray-popover") else {
        open_main(app);
        return;
    };

    if toggle && pop.is_visible().unwrap_or(false) {
        let _ = pop.hide();
        return;
    }

    let fallback_scale = pop.scale_factor().unwrap_or(1.0);
    let raw_center = tray_rect.map(|r| {
        let p = r.position.to_physical::<i32>(fallback_scale);
        let s = r.size.to_physical::<u32>(fallback_scale);
        (p.x + (s.width as i32) / 2, p.y + (s.height as i32) / 2)
    });

    let monitor = raw_center
        .and_then(|(cx, cy)| {
            pop.available_monitors().ok().and_then(|list| {
                list.into_iter().find(|m| {
                    let pos = m.position();
                    let sz = m.size();
                    cx >= pos.x
                        && cx < pos.x + sz.width as i32
                        && cy >= pos.y
                        && cy < pos.y + sz.height as i32
                })
            })
        })
        .or_else(|| pop.current_monitor().ok().flatten())
        .or_else(|| pop.primary_monitor().ok().flatten());

    let scale = monitor
        .as_ref()
        .map(|m| m.scale_factor())
        .unwrap_or(fallback_scale);

    let tray_center = tray_rect.map(|r| {
        let p = r.position.to_physical::<i32>(scale);
        let s = r.size.to_physical::<u32>(scale);
        (p.x + (s.width as i32) / 2, p.y + (s.height as i32) / 2)
    });

    let pop_size = pop
        .outer_size()
        .unwrap_or(tauri::PhysicalSize::new((360.0 * scale) as u32, (440.0 * scale) as u32));
    let margin = (10.0 * scale).round() as i32;

    let (mon_rect, wa_rect) = monitor
        .map(|m| {
            let mp = m.position();
            let ms = m.size();
            let wa = m.work_area();
            (
                MonitorRect {
                    x: mp.x,
                    y: mp.y,
                    width: ms.width as i32,
                    height: ms.height as i32,
                },
                MonitorRect {
                    x: wa.position.x,
                    y: wa.position.y,
                    width: wa.size.width as i32,
                    height: wa.size.height as i32,
                },
            )
        })
        .unwrap_or((
            MonitorRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            MonitorRect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1032,
            },
        ));

    let (x, y) = compute_tray_popover_position(
        mon_rect,
        wa_rect,
        tray_center,
        pop_size.width as i32,
        pop_size.height as i32,
        margin,
    );

    let _ = pop.set_position(PhysicalPosition::new(x, y));
    let _ = pop.show();
    let _ = pop.set_focus();
    let _ = pop.emit("tray-opened", ());
}

fn toggle_tray_popover(app: &tauri::AppHandle, tray_rect: Rect) {
    position_and_show_tray_popover(app, Some(tray_rect), true);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let mut cfg = storage::load_config();
            let os_autostart = autostart::is_enabled();
            if cfg.settings.launch_at_startup != os_autostart {
                cfg.settings.launch_at_startup = os_autostart;
                let _ = storage::save_config(&cfg);
            }
            let labels = tray_labels_for_lang(&cfg.settings.language);

            let preview_item =
                MenuItem::with_id(app, "preview", labels.preview, true, None::<&str>)?;
            let show_item = MenuItem::with_id(app, "show", labels.show, true, None::<&str>)?;
            let sep_top = PredefinedMenuItem::separator(app)?;
            let autostart_item = CheckMenuItem::with_id(
                app,
                "autostart",
                labels.autostart,
                true,
                cfg.settings.launch_at_startup,
                None::<&str>,
            )?;
            let sep_bottom = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", labels.quit, true, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[
                    &preview_item,
                    &show_item,
                    &sep_top,
                    &autostart_item,
                    &sep_bottom,
                    &quit_item,
                ],
            )?;

            app.manage(TrayMenuState {
                preview_item,
                show_item,
                autostart_item,
                quit_item,
            });

            let mut tray_builder = TrayIconBuilder::with_id(TRAY_ICON_ID)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .tooltip(labels.tooltip)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "preview" => position_and_show_tray_popover(app, None, false),
                    "show" => open_main(app),
                    "autostart" => toggle_autostart_from_tray(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| match event {
                    TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        rect,
                        ..
                    } => {
                        toggle_tray_popover(tray.app_handle(), rect);
                    }
                    TrayIconEvent::DoubleClick {
                        button: MouseButton::Left,
                        ..
                    } => {
                        open_main(tray.app_handle());
                    }
                    _ => {}
                });

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }
            let tray_ok = tray_builder.build(app).is_ok();
            if !tray_ok || !autostart::launched_from_autostart() {
                open_main(app.handle());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            let label = window.label();
            match event {
                WindowEvent::CloseRequested { api, .. } if label == "main" => {
                    let cfg = storage::load_config();
                    if cfg.settings.close_to_tray {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
                WindowEvent::Focused(false) if label == "tray-popover" => {
                    let _ = window.hide();
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            refresh_all,
            refresh_provider,
            save_settings,
            save_provider_credentials,
            delete_provider_credentials,
            test_provider_credentials,
            show_main_window,
            quit_app,
            get_app_version,
            check_for_updates,
            install_update,
            open_external_url,
        ])
        .build(tauri::generate_context!())
        .expect("error while building QuotaDeck")
        .run(|app_handle, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen {
                has_visible_windows,
                ..
            } = event
            {
                if !has_visible_windows {
                    open_main(app_handle);
                }
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app_handle, event);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_secret_hides_middle() {
        assert_eq!(models::mask_secret("sk-1234567890abcdef"), "sk-1••••cdef");
        assert_eq!(models::mask_secret("short"), "••••••••");
    }

    #[test]
    fn quota_window_clamps_bounds() {
        let w = models::QuotaWindow::from_used("p", "5h", 125.0, None, None, None, None, "", "");
        assert_eq!(w.used_percent, 100.0);
        assert_eq!(w.remaining_percent, 0.0);
        let w2 = models::QuotaWindow::from_remaining("p", "5h", 88.0, None, None, None, None, "", "");
        assert_eq!(w2.used_percent, 12.0);
        assert_eq!(w2.remaining_percent, 88.0);
    }

    #[test]
    fn antigravity_parses_real_tsv_output() {
        let tab = char::from(9u8);
        let sample = format!(
            "Gemini Models{t}Weekly Limit Remaining{t}85%{t}2026-06-15T12:00:00Z\nGemini Models{t}Five Hour Limit Remaining{t}78%{t}2026-06-10T18:00:00Z\nClaude and GPT models{t}Weekly Limit Remaining{t}100%{t}1970-01-01T00:00:00Z",
            t = tab
        );
        let windows = providers::antigravity::parse_usage_tsv(&sample);
        assert_eq!(windows.len(), 3);
        assert_eq!(windows[0].label, "Gemini · 5h");
        assert_eq!(windows[0].remaining_percent, 78.0);
        assert_eq!(windows[0].used_percent, 22.0);
        assert_eq!(windows[1].label, "Gemini · Weekly");
        assert_eq!(windows[1].remaining_percent, 85.0);
        assert!(windows[2].reset_at.is_none());
    }

    #[test]
    fn opencode_parses_live_usage_json() {
        let sample: serde_json::Value = serde_json::json!({
            "usage": {
                "rolling": { "status": "ok", "percent": 10, "resetsAt": "2026-06-10T15:00:00Z" },
                "weekly": { "status": "ok", "percent": 20, "resetsAt": "2026-06-15T00:00:00Z" },
                "monthly": { "status": "ok", "percent": 25, "resetsAt": "2026-07-01T00:00:00Z" }
            }
        });
        let windows = providers::opencode::parse_go_usage_json(&sample);
        assert_eq!(windows.len(), 3);
        assert_eq!(windows[0].used_percent, 10.0);
        assert_eq!(windows[0].remaining_percent, 90.0);
        assert_eq!(windows[0].detail.as_deref(), Some("~$1.20 / $12"));
        assert_eq!(windows[1].used_percent, 20.0);
        assert_eq!(windows[2].used_percent, 25.0);
        assert_eq!(windows[2].remaining_percent, 75.0);
        assert_eq!(windows[2].detail.as_deref(), Some("~$15.00 / $60"));
    }

    #[test]
    fn updater_semver_and_asset_matching() {
        assert!(updater::is_newer_version("0.1.0", "v0.1.1"));
        assert!(updater::is_newer_version("0.1.0", "0.2.0"));
        assert!(updater::is_newer_version("0.9.9", "1.0.0"));
        assert!(!updater::is_newer_version("0.1.0", "v0.1.0"));
        assert!(!updater::is_newer_version("0.2.0", "0.1.9"));

        assert!(updater::is_trusted_download_url(
            "https://github.com/canyrtcn/QuotaDeck/releases/download/v0.2.0/QuotaDeck_0.2.0_x64-setup.exe"
        ));
        assert!(updater::is_trusted_download_url(
            "https://objects.githubusercontent.com/github-production-release-asset/foo"
        ));
        assert!(!updater::is_trusted_download_url("http://github.com/a/b"));
        assert!(!updater::is_trusted_download_url("https://evil.example/payload.exe"));

        let assets = vec![
            updater::ReleaseAsset { name: "QuotaDeck_0.2.0_x64-setup.exe".into(), download_url: "https://github.com/a/win.exe".into(), size: 100 },
            updater::ReleaseAsset { name: "QuotaDeck_0.2.0_aarch64.dmg".into(), download_url: "https://github.com/a/mac-arm.dmg".into(), size: 100 },
            updater::ReleaseAsset { name: "QuotaDeck_0.2.0_x64.dmg".into(), download_url: "https://github.com/a/mac-x64.dmg".into(), size: 100 },
            updater::ReleaseAsset { name: "QuotaDeck_0.2.0_amd64.AppImage".into(), download_url: "https://github.com/a/linux.AppImage".into(), size: 100 },
            updater::ReleaseAsset { name: "QuotaDeck_0.2.0_amd64.deb".into(), download_url: "https://github.com/a/linux.deb".into(), size: 100 },
            updater::ReleaseAsset { name: "SHA256SUMS.txt".into(), download_url: "https://github.com/a/sums.txt".into(), size: 10 },
        ];
        assert_eq!(updater::select_release_asset(&assets, "windows", "x86_64").unwrap().name, "QuotaDeck_0.2.0_x64-setup.exe");
        assert_eq!(updater::select_release_asset(&assets, "macos", "aarch64").unwrap().name, "QuotaDeck_0.2.0_aarch64.dmg");
        assert_eq!(updater::select_release_asset(&assets, "macos", "x86_64").unwrap().name, "QuotaDeck_0.2.0_x64.dmg");
        assert_eq!(updater::select_release_asset(&assets, "linux", "x86_64").unwrap().name, "QuotaDeck_0.2.0_amd64.AppImage");
    }

    #[test]
    fn defaults_are_light_english_close_to_tray() {
        let d = models::AppSettings::default();
        assert_eq!(d.theme, "light");
        assert_eq!(d.language, "en");
        assert!(d.close_to_tray);
        assert!(d.hide_unconfigured);
    }

    #[test]
    fn tray_popover_anchors_to_taskbar_even_from_overflow_flyout() {
        // Windows 11 1080p with 48px bottom taskbar; icon clicked inside overflow popup at y=890
        let mon = MonitorRect { x: 0, y: 0, width: 1920, height: 1080 };
        let wa = MonitorRect { x: 0, y: 0, width: 1920, height: 1032 };
        let (x, y) = compute_tray_popover_position(mon, wa, Some((1760, 890)), 360, 440, 10);
        assert_eq!(x, 1920 - 10 - 360);
        assert_eq!(y, 1032 - 10 - 440);

        // Right-click menu preview (no tray rect) anchors bottom-right above taskbar on Windows
        let (mx, my) = compute_tray_popover_position(mon, wa, None, 360, 440, 10);
        assert_eq!(mx, 1920 - 10 - 360);
        if cfg!(target_os = "macos") {
            assert_eq!(my, 10);
        } else {
            assert_eq!(my, 1032 - 10 - 440);
        }

        // macOS top menu bar (28px top inset) + bottom dock (70px bottom inset)
        let mac_mon = MonitorRect { x: 0, y: 0, width: 1440, height: 900 };
        let mac_wa = MonitorRect { x: 0, y: 28, width: 1440, height: 802 };
        let (tx, ty) = compute_tray_popover_position(mac_mon, mac_wa, Some((1280, 14)), 360, 440, 10);
        assert_eq!(tx, 1440 - 10 - 360);
        assert_eq!(ty, 28 + 10);
    }

    #[test]
    fn status_thresholds_match_bounds() {
        let ok_w = vec![models::QuotaWindow::from_used("a", "5h", 40.0, None, None, None, None, "", "")];
        assert_eq!(models::ProviderSnapshot::compute_status_from_windows(&ok_w), models::ProviderStatus::Ok);
        let warn_w = vec![models::QuotaWindow::from_used("a", "5h", 82.0, None, None, None, None, "", "")];
        assert_eq!(models::ProviderSnapshot::compute_status_from_windows(&warn_w), models::ProviderStatus::Warning);
        let crit_w = vec![models::QuotaWindow::from_used("a", "5h", 96.0, None, None, None, None, "", "")];
        assert_eq!(models::ProviderSnapshot::compute_status_from_windows(&crit_w), models::ProviderStatus::Critical);
    }

    #[test]
    fn history_dedupes_and_caps_at_48() {
        let mut store = storage::HistoryStore::new();
        storage::record_history(&mut store, "codex", "2026-11-29T10:00:00Z", 25.0);
        storage::record_history(&mut store, "codex", "2026-11-29T10:01:00Z", 25.0);
        assert_eq!(store["codex"].len(), 1);
        for i in 0..60 {
            let ts = format!("2026-11-29T11:{:02}:00Z", i);
            storage::record_history(&mut store, "codex", &ts, (i as f64) + 1.0);
        }
        assert_eq!(store["codex"].len(), 48);
    }

    #[test]
    fn base_snapshot_preserves_custom_endpoint() {
        let saved = models::ProviderSecretConfig {
            api_key: None,
            secondary_value: None,
            custom_endpoint: Some(" /usr/local/bin/agy ".into()),
        };
        let snap = providers::helpers::base_snapshot(
            &providers::antigravity::META,
            true,
            Some(&saved),
            providers::antigravity::auth_fields(),
        );
        assert!(snap.has_saved_credentials);
        assert_eq!(snap.saved_custom_endpoint.as_deref(), Some("/usr/local/bin/agy"));
        assert!(snap.masked_key.is_none());
    }

    #[test]
    fn autostart_helpers_format_and_parse_correctly() {
        use std::path::Path;

        assert_eq!(
            autostart::format_windows_run_command(Path::new(r"C:\Program Files\QuotaDeck\quotadeck.exe")),
            r#""C:\Program Files\QuotaDeck\quotadeck.exe" --autostart"#
        );
        assert_eq!(
            autostart::format_windows_run_command(Path::new(r"\\?\C:\Users\Can\QuotaDeck.exe")),
            r#""C:\Users\Can\QuotaDeck.exe" --autostart"#
        );
        assert_eq!(
            autostart::format_windows_run_command(Path::new(r"\\?\UNC\server\share\QuotaDeck.exe")),
            r#""\\server\share\QuotaDeck.exe" --autostart"#
        );

        assert!(autostart::is_startup_approved_bytes(&[0x00, 0, 0, 0]));
        assert!(autostart::is_startup_approved_bytes(&[0x02, 0, 0, 0]));
        assert!(autostart::is_startup_approved_bytes(&[0x06, 0, 0, 0]));
        assert!(!autostart::is_startup_approved_bytes(&[0x03, 0, 0, 0]));
        assert!(!autostart::is_startup_approved_bytes(&[0x07, 0, 0, 0]));
        assert!(autostart::is_startup_approved_bytes(&[]));

        let plist = autostart::render_macos_plist(Path::new("/Applications/QuotaDeck & Co.app/Contents/MacOS/quotadeck"));
        assert!(plist.contains("<string>/Applications/QuotaDeck &amp; Co.app/Contents/MacOS/quotadeck</string>"));
        assert!(plist.contains("<string>--autostart</string>"));
        assert!(plist.contains("<key>RunAtLoad</key>"));

        let desktop = autostart::render_linux_desktop_entry(Path::new("/opt/QuotaDeck 100%/quotadeck"));
        assert!(desktop.contains(r#"Exec="/opt/QuotaDeck 100%%/quotadeck" --autostart"#));
        assert!(desktop.contains("X-GNOME-Autostart-enabled=true"));
    }

    #[test]
    fn tray_labels_switch_by_language() {
        let tr = tray_labels_for_lang("tr");
        assert_eq!(tr.preview, "Hızlı Önizleme");
        assert_eq!(tr.autostart, "PC Açılırken Otomatik Başla");
        assert_eq!(tr.quit, "Çıkış");

        let en = tray_labels_for_lang("en");
        assert_eq!(en.preview, "Quick Preview");
        assert_eq!(en.autostart, "Start Automatically With PC");
        assert_eq!(en.quit, "Quit");
    }

    #[test]
    fn legacy_settings_json_defaults_launch_at_startup_false() {
        let legacy = r#"{"language":"tr","theme":"dark"}"#;
        let parsed: models::AppSettings = serde_json::from_str(legacy).expect("parse legacy settings");
        assert_eq!(parsed.language, "tr");
        assert!(parsed.close_to_tray);
        assert!(!parsed.launch_at_startup);
    }

    #[tokio::test]
    #[ignore]
    async fn live_probe_local_providers() {
        let cfg = storage::load_config();
        let list = providers::fetch_all(&cfg).await.expect("fetch_all failed");
        for p in &list {
            let wins: Vec<String> = p.windows.iter().map(|w| format!("{}={:.0}%used/{:.0}%rem", w.label, w.used_percent, w.remaining_percent)).collect();
            println!("{:<14} configured={:<5} status={:?} source={} plan={:?} windows=[{}] err={:?}", p.id, p.configured, p.status, p.source, p.plan, wins.join(", "), p.error);
        }
        assert_eq!(list.len(), 14);
    }
}
