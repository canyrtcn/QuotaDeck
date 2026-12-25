# QuotaDeck

[![Version](https://img.shields.io/badge/version-0.1.2-111827?style=flat-square)](https://github.com/canyrtcn/QuotaDeck/releases)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux-2563eb?style=flat-square)](#installation)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://v2.tauri.app)
[![Rust](https://img.shields.io/badge/Rust-1.80%2B-dea584?style=flat-square&logo=rust&logoColor=black)](https://www.rust-lang.org)
[![React](https://img.shields.io/badge/React-19-61DAFB?style=flat-square&logo=react&logoColor=black)](https://react.dev)
[![License: MIT](https://img.shields.io/badge/license-MIT-10b981?style=flat-square)](./LICENSE)

**Unified AI Subscription & API Quota Monitor** — a lightweight, privacy-first, cross-platform desktop app for Windows, macOS, and Linux built with Tauri v2, Rust, and React.

Track rolling 5-hour and weekly subscription windows, coding plans, and pay-as-you-go API credit balances across 14 AI platforms from one native dashboard and system tray popover — without burning extra API quota.

---

## Screenshots

### Dashboard (Light & Dark)

![QuotaDeck Dashboard — Light Mode](docs/screenshots/dashboard-light.png)

![QuotaDeck Dashboard — Dark Mode](docs/screenshots/dashboard-dark.png)

### Minimized System Tray Popover

Click the system tray icon (or select **Quick Preview** from the tray menu on Linux) for a compact live view of active quotas and reset timers without opening the full window.

![QuotaDeck System Tray Popover](docs/screenshots/tray-popover.png)

---

## Key Features

- **Zero-Config Local Discovery:** Automatically reads existing local CLI sessions (`codex`, `claude`, `agy`, `gh`, `gemini`, `qwen`, `opencode`) and standard environment variables.
- **System Tray Quick Preview & Auto-Start:** Closing the window minimizes cleanly to the system tray (configurable in Settings) with a compact live popover, localized tray menu, and optional silent launch at PC startup.
- **In-App Release Updates:** Checks GitHub Releases automatically on startup (or manually in Settings), matches the right installer for your OS and architecture, and downloads/launches updates in-app.
- **Clear Quota Visibility:** Switch between **Remaining %** and **Used %**, inspect absolute reset timestamps on hover, pin or drag-reorder cards, and track recent trends via sparklines.
- **Bilingual & Dual Theme:** Instant **English / Turkish** language toggle and **Light / Dark** themes.
- **Privacy-First & Local-Only:** Zero telemetry. All credentials and 48-point usage history remain strictly on your device with masked keys in the UI and `0600` file permissions on macOS/Linux.
- **Corporate Proxy / Antivirus TLS Support:** Optional *Trust Custom / Proxy TLS Certificates* switch in Settings for environments with HTTPS inspection.

---

## Supported Platforms (14)

### AI Subscriptions

| Platform | Auto-Detection Source | Tracked Quotas |
| --- | --- | --- |
| **OpenAI Codex / ChatGPT** | `$CODEX_HOME/auth.json` · `~/.codex/auth.json` | 5-Hour Session, Weekly Limit, Code Review, Credits |
| **Claude Code** | `$CLAUDE_CONFIG_DIR/.credentials.json` · `~/.claude/.credentials.json` · macOS Keychain | 5-Hour Session, Weekly Limit, Sonnet/Opus, Extra Usage |
| **Google Antigravity** | `agy -p "/usage"` CLI | Gemini & Claude/GPT 5-Hour & Weekly Windows |
| **GitHub Copilot** | `gh auth token` CLI | Premium Requests, Chat Quota, Inline Completions |
| **Cursor** | Manual `WorkosCursorSessionToken` cookie | Monthly Plan Usage & On-Demand Spend |
| **Google Gemini CLI** | `~/.gemini/oauth_creds.json` | Daily Model Quota Buckets |

### Coding Plans

| Platform | Auth / Auto-Detection | Tracked Quotas |
| --- | --- | --- |
| **OpenCode (Go / Zen)** | `~/.local/share/opencode/auth.json` · `OPENCODE_GO_API_KEY` | 5-Hour Rolling, Weekly & Monthly Allowances |
| **Z.AI (GLM Coding Plan)** | `ZAI_API_KEY` / `ZHIPU_API_KEY` / OpenCode / Manual (Global & CN) | Short-Term & Weekly Tokens, Monthly MCP/Tools |
| **Kimi Code / Moonshot** | `~/.kimi-code/config.json` · `KIMI_API_KEY` / OpenCode / Manual | Weekly Limit, Rolling Windows & API Balance |
| **MiniMax Coding Plan** | `MINIMAX_API_KEY` / OpenCode / Manual (Global & CN) | 5-Hour & Weekly Prompt Quotas |
| **Command Code** | `~/.commandcode/config.json` · `COMMAND_CODE_API_KEY` / Manual | Plan Usage & Credit Balance |
| **Qwen Code / Alibaba** | `~/.qwen/oauth_creds.json` · `DASHSCOPE_API_KEY` / Manual | OAuth Session Health & Daily Tier |

### API Credits

| Platform | Auth / Auto-Detection | Tracked Quotas |
| --- | --- | --- |
| **OpenRouter** | `OPENROUTER_API_KEY` / OpenCode / Manual | Remaining Balance, Daily/Monthly Spend, Key Cap |
| **DeepSeek API** | `DEEPSEEK_API_KEY` / OpenCode / Manual | Total, Topped-Up & Granted Balance (USD / CNY) |

---

## Installation

### Option 1: Pre-built Installers (GitHub Releases)

Download the latest package for your platform from the [Releases](https://github.com/canyrtcn/QuotaDeck/releases) page:

| OS | Package | Notes |
| --- | --- | --- |
| **Windows** | `QuotaDeck_*_x64-setup.exe` or `.msi` | Run the installer; no admin rights required for per-user NSIS install. |
| **macOS** | `QuotaDeck_*_aarch64.dmg` (Apple Silicon) or `_x64.dmg` (Intel) | Open the `.dmg` and drag **QuotaDeck** into `Applications`. |
| **Linux** | `.AppImage`, `.deb`, or `.rpm` | For AppImage: `chmod +x QuotaDeck_*.AppImage && ./QuotaDeck_*.AppImage`. |

### Option 2: Build from Source

#### Prerequisites

- **Node.js** 20+
- **Rust** 1.80+ (`rustup`)
- **Platform WebView & System Dependencies:**
  - **Windows:** WebView2 (pre-installed on Windows 10/11) and MSVC Build Tools
  - **macOS:** Xcode Command Line Tools (`xcode-select --install`)
  - **Linux (Ubuntu / Debian):**
    ```bash
    sudo apt-get update
    sudo apt-get install -y libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libxdo-dev
    ```

#### Clone & Run

```bash
git clone https://github.com/canyrtcn/QuotaDeck.git
cd QuotaDeck
npm install
npm run tauri dev
```

#### Build Production Bundle

```bash
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build
```

Compiled installers are written to `src-tauri/target/release/bundle/`.

---

## Release Updates

QuotaDeck tracks updates directly via GitHub Releases:

1. Open **Settings → General → Application Updates** (or click the top-bar update pill when a new version is available).
2. Click **Download & Install** to stream the matching release asset over HTTPS (restricted to trusted GitHub release hosts):
   - **Windows:** Downloads and launches the `.exe` or `.msi` installer.
   - **macOS:** Downloads and mounts the `.dmg` package.
   - **Linux:** Replaces the active `.AppImage` atomically and restarts (or downloads `.deb`/`.rpm` and opens it).
3. Publishing a new Git tag (`vX.Y.Z`) automatically triggers `.github/workflows/release.yml` to build Windows, macOS (`aarch64` + `x86_64`), and Linux bundles as a draft release.

Forks can point the updater to another repository via the `QUOTADECK_UPDATE_REPO=owner/repo` environment variable.

---

## Privacy & Local Data

- **Local Config Path:**
  - **Windows:** `%APPDATA%\QuotaDeck\config.json`
  - **macOS:** `~/Library/Application Support/QuotaDeck/config.json`
  - **Linux:** `~/.config/QuotaDeck/config.json`
- **Permissions:** On macOS and Linux, the config directory is created with `0700` permissions and `config.json` / `history.json` are written atomically with `0600` permissions.
- **Network Activity:** Requests are sent exclusively to the provider endpoints you have active (and to `api.github.com` when checking for updates). No analytics, tracking, or third-party servers are used.

---

## License

[MIT](./LICENSE)
