use std::path::Path;

pub const AUTOSTART_ARG: &str = "--autostart";

#[cfg(target_os = "windows")]
const WINDOWS_RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const WINDOWS_STARTUP_APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
#[cfg(target_os = "windows")]
const WINDOWS_VALUE_NAME: &str = "QuotaDeck";

#[cfg(target_os = "macos")]
const MACOS_PLIST_LABEL: &str = "dev.quotadeck.desktop";

#[cfg(all(unix, not(target_os = "macos")))]
const LINUX_DESKTOP_FILENAME: &str = "dev.quotadeck.desktop.desktop";

pub fn launched_from_autostart() -> bool {
    std::env::args().skip(1).any(|arg| arg == AUTOSTART_ARG)
}

pub fn format_windows_run_command(exe_path: &Path) -> String {
    let raw = exe_path.to_string_lossy();
    let clean = if let Some(unc_rest) = raw.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc_rest}")
    } else if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        stripped.to_string()
    } else {
        raw.into_owned()
    };
    format!("\"{}\" {}", clean, AUTOSTART_ARG)
}

pub fn is_startup_approved_bytes(bytes: &[u8]) -> bool {
    match bytes.first().copied() {
        Some(0x00) | Some(0x02) | Some(0x06) => true,
        Some(_) => false,
        None => true,
    }
}

#[allow(dead_code)]
pub fn escape_xml(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
}

#[allow(dead_code)]
pub fn render_macos_plist(exe_path: &Path) -> String {
    let escaped = escape_xml(&exe_path.to_string_lossy());
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>dev.quotadeck.desktop</string>
    <key>ProgramArguments</key>
    <array>
        <string>{escaped}</string>
        <string>{arg}</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <false/>
</dict>
</plist>
"#,
        escaped = escaped,
        arg = AUTOSTART_ARG
    )
}

#[allow(dead_code)]
pub fn render_linux_desktop_entry(exe_path: &Path) -> String {
    let raw = exe_path.to_string_lossy();
    let escaped = raw
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`")
        .replace('%', "%%");
    format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName=QuotaDeck\nComment=AI Subscription & API Quota Monitor\nExec=\"{escaped}\" {arg}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        escaped = escaped,
        arg = AUTOSTART_ARG
    )
}

#[cfg(target_os = "windows")]
pub fn is_enabled() -> bool {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(run_key) = hkcu.open_subkey(WINDOWS_RUN_KEY) else {
        return false;
    };
    let Ok(cmd) = run_key.get_value::<String, _>(WINDOWS_VALUE_NAME) else {
        return false;
    };
    if cmd.trim().is_empty() {
        return false;
    }

    if let Ok(approved_key) = hkcu.open_subkey(WINDOWS_STARTUP_APPROVED_KEY) {
        if let Ok(raw_val) = approved_key.get_raw_value(WINDOWS_VALUE_NAME) {
            if !is_startup_approved_bytes(&raw_val.bytes) {
                return false;
            }
        }
    }

    true
}

#[cfg(target_os = "windows")]
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    use std::io::ErrorKind;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Failed to resolve executable path: {e}"))?;
        let cmd = format_windows_run_command(&exe);
        let (run_key, _) = hkcu
            .create_subkey(WINDOWS_RUN_KEY)
            .map_err(|e| format!("Failed to open Windows startup registry key: {e}"))?;
        run_key
            .set_value(WINDOWS_VALUE_NAME, &cmd)
            .map_err(|e| format!("Failed to register startup entry: {e}"))?;

        // Clear any Task Manager disabled override so Windows actually launches it.
        match hkcu.open_subkey_with_flags(WINDOWS_STARTUP_APPROVED_KEY, KEY_SET_VALUE) {
            Ok(approved_key) => match approved_key.delete_value(WINDOWS_VALUE_NAME) {
                Ok(()) => {}
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => {
                    return Err(format!(
                        "Failed to clear Windows Task Manager startup disable flag: {e}"
                    ));
                }
            },
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => {
                return Err(format!(
                    "Failed to open Windows StartupApproved registry key: {e}"
                ));
            }
        }
        Ok(())
    } else {
        match hkcu.open_subkey_with_flags(WINDOWS_RUN_KEY, KEY_SET_VALUE) {
            Ok(run_key) => match run_key.delete_value(WINDOWS_VALUE_NAME) {
                Ok(()) => {}
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(format!("Failed to remove startup entry: {e}")),
            },
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(format!("Failed to open Windows startup registry key: {e}")),
        }
        if let Ok(approved_key) =
            hkcu.open_subkey_with_flags(WINDOWS_STARTUP_APPROVED_KEY, KEY_SET_VALUE)
        {
            let _ = approved_key.delete_value(WINDOWS_VALUE_NAME);
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn macos_plist_path() -> Result<std::path::PathBuf, String> {
    let home = dirs::home_dir().ok_or_else(|| "Failed to locate home directory".to_string())?;
    Ok(home
        .join("Library")
        .join("LaunchAgents")
        .join(format!("{MACOS_PLIST_LABEL}.plist")))
}

#[cfg(target_os = "macos")]
pub fn is_enabled() -> bool {
    macos_plist_path().map(|p| p.is_file()).unwrap_or(false)
}

#[cfg(target_os = "macos")]
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    use std::io::ErrorKind;

    let path = macos_plist_path()?;
    if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| format!("Failed to resolve executable path: {e}"))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create LaunchAgents directory: {e}"))?;
        }
        let plist = render_macos_plist(&exe);
        std::fs::write(&path, plist)
            .map_err(|e| format!("Failed to write LaunchAgent plist: {e}"))?;
        Ok(())
    } else {
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Failed to remove LaunchAgent plist: {e}")),
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn linux_desktop_path() -> Result<std::path::PathBuf, String> {
    let base = dirs::config_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".config")))
        .ok_or_else(|| "Failed to locate config directory".to_string())?;
    Ok(base.join("autostart").join(LINUX_DESKTOP_FILENAME))
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn is_enabled() -> bool {
    let Ok(path) = linux_desktop_path() else {
        return false;
    };
    let Ok(content) = std::fs::read_to_string(&path) else {
        return false;
    };
    for line in content.lines() {
        if let Some((k, v)) = line.split_once('=') {
            let key = k.trim();
            let val = v.trim();
            if (key.eq_ignore_ascii_case("Hidden") && val.eq_ignore_ascii_case("true"))
                || (key.eq_ignore_ascii_case("X-GNOME-Autostart-enabled")
                    && val.eq_ignore_ascii_case("false"))
            {
                return false;
            }
        }
    }
    true
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn set_enabled(enabled: bool) -> Result<(), String> {
    use std::io::ErrorKind;

    let path = linux_desktop_path()?;
    if enabled {
        let exe = std::env::var_os("APPIMAGE")
            .filter(|v| !v.is_empty())
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::env::current_exe().unwrap_or_else(|_| std::path::PathBuf::from("quotadeck"))
            });
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create autostart directory: {e}"))?;
        }
        let entry = render_linux_desktop_entry(&exe);
        std::fs::write(&path, entry)
            .map_err(|e| format!("Failed to write autostart desktop entry: {e}"))?;
        Ok(())
    } else {
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Failed to remove autostart desktop entry: {e}")),
        }
    }
}

#[cfg(not(any(target_os = "windows", unix)))]
pub fn is_enabled() -> bool {
    false
}

#[cfg(not(any(target_os = "windows", unix)))]
pub fn set_enabled(_enabled: bool) -> Result<(), String> {
    Err("Auto-start is not supported on this platform".to_string())
}
