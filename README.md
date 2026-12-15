<div align="center">

<img src="assets/moodle-icon.png" alt="Moodle Desktop logo" width="112">

# Moodle Desktop

**A native Moodle desktop client, written in Rust. Runs on Windows, Linux and macOS. Just sign in.**

[![Rust](https://img.shields.io/badge/Rust-2024-dea584?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![egui](https://img.shields.io/badge/UI-egui-f98012)](https://github.com/emilk/egui)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-3b3b3b)](#platforms)
[![License: MIT](https://img.shields.io/badge/license-MIT-2ea043)](LICENSE)

[Install](#install) · [Features](#features) · [Platforms](#platforms) · [How it works](#how-it-works) · [Changelog](CHANGELOG.md)

<br>

<img src="assets/demo.gif" alt="Moodle Desktop preview showing Dashboard, Courses, Course Detail, Gradebook, Calendar, and Dark Mode Messages" width="900">

</div>

> [!NOTE]
> Unofficial, independent open-source project — not affiliated with or endorsed by Moodle Pty Ltd (Moodle HQ). "Moodle" is a registered trademark of Moodle Pty Ltd. Connects directly to your server using Moodle's public Mobile Web Services API.

## Install

Download the build for your platform from [Releases](https://github.com/vajzii/moodle-desktop/releases) and sign in with your Moodle server.

- Works with any Moodle site that has Moodle Mobile Web Services enabled — sign in directly or via browser SSO / security token.
- Starts immediately from a local `redb` cache (~7 MB native binary, zero Electron, zero WebView), then syncs directly with your Moodle server over HTTPS.
- Never saves your password. Only the Moodle Mobile Web Service token is stored locally, and no third-party relay server is ever used.

Nightly builds of `main` publish as a rolling pre-release tagged `nightly`. You can switch between **Official (Stable)** and **Nightly (Every Commit)** tracks anytime in **More & Settings → Software Updates**.

## Features

**Dashboard and calendar**

- Summary stats, recently accessed courses, and a live Recent Alerts panel
- Upcoming deadlines timeline with `7 days`, `30 days`, and `All` filters
- Interactive monthly calendar and upcoming event list

**Courses and activities**

- Searchable course grid with `All`, `In progress`, `Future`, `Past`, and `Starred` filters
- Two-column course view: sections and modules on the left; deadlines, grades snapshot, quick assignment links, and course info on the right
- Files and folders (one-click Download / Save & Open), Pages, Forums (read threads and post replies), Attendance (`mod_attendance`), and manual completion toggles

**Assignments and quizzes**

- Native assignment file uploads via your OS file picker (`rfd`), draft saving, and submit-for-grading without opening a browser
- Graded feedback cards with teacher comments, feedback files, and annotated PDFs
- Native interactive quiz runner with live countdown timer, pagination, Save Progress, Submit & Finish, and graded attempt review
- Supports single-choice, multi-select, true/false, short answer, numerical, essay, and matching questions — plus a one-click browser fallback for custom question types

**Grades, messages and notifications**

- Full-width Gradebook table with percentage, range, weight, teacher feedback, and clean HTML entity decoding
- Split-pane Moodle Messaging with thread history and reply composer
- In-app Notification Center with unread filter, mark-as-read, and direct click-to-activity deep-linking
- Background OS toast notifications for Moodle alerts, unread messages, and 24h / 1h deadline reminders

**App**

- Multi-environment site selector and multi-account switching
- Light and Dark themes with native OS fonts and offline `redb` caching
- System tray integration (`Open Moodle Desktop`, `Check Notifications Now`, `Quit`) and **Launch on Login** toggle
- In-app SHA-256-verified self-updater with silent binary replacement and auto-relaunch

## Platforms

| | Windows | Linux | macOS |
|---|---|---|---|
| Download | `.exe` setup & portable (x64) | `.deb`, `.tar.gz` (`install.sh`) (x64, ARM64) | `.pkg` installer, `.dmg` (Universal: Apple Silicon + Intel) |
| Install modes | All Users or Current User, custom folder | All Users or Current User, `--prefix` | `/Applications`, `~/Applications`, or custom folder |
| Tray & alerts | System tray, WinRT toasts with click-to-open | AppIndicator tray, D-Bus action toasts | Menu bar tray, native notifications |
| Autostart | Windows Registry (`HKCU\...\Run`) | XDG autostart (`~/.config/autostart`) | `LaunchAgents` plist |
| Updates | In-app SHA-256 verified self-update & relaunch | In-app SHA-256 verified self-update & relaunch | In-app SHA-256 verified self-update & relaunch |

<details>
<summary><b>macOS Gatekeeper notice</b></summary>

Community builds are not notarized with a paid Apple Developer ID certificate, so macOS Gatekeeper may show *"Apple could not verify `moodle-desktop-macos-universal-installer.pkg` is free of malware"* on first launch.

**Via System Settings (recommended):**

1. Double-click the `.pkg` installer and click **Done** on the warning dialog.
2. Open **System Settings → Privacy & Security**, scroll to **Security**, and click **Open Anyway**.
3. If prompted again when first launching `Moodle.app`, repeat step 2 once for the app.

**Via Terminal:**

```bash
xattr -d com.apple.quarantine ~/Downloads/moodle-desktop-macos-universal-installer.pkg
open ~/Downloads/moodle-desktop-macos-universal-installer.pkg
```

If you used the `.dmg` or are prompted when launching the app, clear quarantine on the installed bundle:

```bash
xattr -cr "/Applications/Moodle.app"
```

</details>

<details>
<summary><b>Linux & installer details</b></summary>

- **Debian / Ubuntu:** install `moodle-desktop-linux-{x64,arm64}.deb`, which bundles the desktop entry and 512px hicolor icon.
- **Other distros:** extract `moodle-desktop-linux-{x64,arm64}-installer.tar.gz` and run `./install.sh`. Supports All Users / Current User, custom `--prefix`, `--autostart`, and `--uninstall`.
- **Checksums & signing:** every release publishes `SHA256SUMS.txt` (verified automatically by the in-app updater). See [docs/SIGNING.md](docs/SIGNING.md) to configure Windows Authenticode signing and Apple Developer ID notarization in CI.

</details>

<details>
<summary><b>Command-line flags</b></summary>

| Flag | Description |
|---|---|
| `--minimized`, `-m` | Start hidden in the system tray (used automatically by Launch on Login) |
| `--demo` | Start with offline placeholder data and no account |
| `--version`, `-V` | Print the application version and exit |
| `--help`, `-h` | Print CLI usage information and exit |

</details>

## How it works

Moodle Desktop talks directly to your Moodle server over HTTPS using Moodle's official Mobile Web Services API, with no middleman server and no embedded browser engine.

```text
+-------------------------- Moodle Desktop (Rust) -------------------------+
|  ui     egui views: dashboard, courses, quizzes, calendar, messages      |
|  app    WorkspaceState, sidebar, async AppEvent message bus              |
|  core   redb cache, HTML/quiz parser, notifications, tray, updater       |
|  api    reqwest MoodleClient (REST RPC, multipart file uploads)          |
+------------------------------------|-------------------------------------+
                                     | HTTPS (native OS TLS + Web Service token)
+------------------------------------v-------------------------------------+
|                            Your Moodle Server                            |
|    tool_mobile_*  |  core_*  |  mod_assign & mod_quiz  |  upload.php     |
+--------------------------------------------------------------------------+
```

<details>
<summary><b>Authentication and privacy</b></summary>

- Site discovery runs `tool_mobile_get_public_config` to detect your server's login method.
- Supports both in-app credentials (`typeoflogin = 1`) and browser SSO / Moodle Mobile security tokens (`typeoflogin = 2 / 3`).
- Authentication uses Moodle's `moodle_mobile_app` Web Service token; your raw password is never written to disk.
- All traffic goes directly from your machine to your chosen Moodle server over HTTPS.
- Cached data, accounts, and settings stay in your local OS data directory:
  - **Windows:** `%LOCALAPPDATA%\MoodleDesktop`
  - **macOS:** `~/Library/Application Support/org.MoodleDesktop.MoodleDesktop`
  - **Linux:** `~/.local/share/moodledesktop`

</details>

<details>
<summary><b>Data flow</b></summary>

| Step | What happens |
|---|---|
| Start | The UI hydrates immediately from the embedded `redb` cache |
| Sync | `api` queries Moodle Mobile Web Services over HTTPS and updates `WorkspaceState` + cache |
| Background | Periodic polling checks alerts, unread messages, and 24h / 1h deadlines with deduplication |
| Write | File uploads go to `/webservice/upload.php`; submissions, quiz attempts, forum posts, and replies call Moodle RPC endpoints |
| Updates | `updater` checks GitHub Releases, verifies downloads against `SHA256SUMS.txt` in pure Rust, swaps the binary in-place, and relaunches |

</details>

<details>
<summary><b>Project layout</b></summary>

| Path | Responsibility |
|---|---|
| `src/main.rs` | Entry point, Tokio runtime, viewport and embedded icon bootstrap |
| `src/api/` | `MoodleClient` REST & multipart upload layer and typed Moodle Web Services DTOs |
| `src/core/` | `redb` storage, config, `AppIdentity`, HTML sanitizer, quiz parser, notifications, tray, autostart, auto-updater |
| `src/app/` | `MoodleDesktopApp` coordinator, `WorkspaceState`, async `AppEvent` bus, sidebar navigation |
| `src/ui/` | `egui` design system, vector icons, site selector, dashboard, courses, quiz runner, calendar, messages, notifications, settings |

</details>

## Build from source

Requires [Rust](https://rustup.rs/) 1.85+ (edition 2024):

```bash
cargo run --release
```

`cargo run -- --demo` starts with placeholder data and no Moodle account.

<details>
<summary><b>Platform prerequisites and commands</b></summary>

**Linux (Ubuntu / Debian):**

```bash
sudo apt-get update
sudo apt-get install -y libgtk-3-dev libayatana-appindicator3-dev libxdo-dev libssl-dev pkg-config
cargo build --release
./target/release/moodle-desktop
```

**Windows (without MSVC Build Tools):**

Uses Rust's bundled `stable-x86_64-pc-windows-gnu` / `x86_64-pc-windows-gnullvm` toolchain:

```powershell
.\run.ps1 -Release
```

| Task | Command |
|---|---|
| Run release build | `cargo run --release` |
| Run tests | `cargo test` |
| macOS release binary | `cargo build --release && ./target/release/moodle-desktop` |

</details>

## License

[MIT](LICENSE)

> **Third-party icon notice:** The embedded Moodle logo icon is used solely for identification of the Moodle platform. All Moodle trademarks belong to Moodle Pty Ltd.

## Star History

<a href="https://www.star-history.com/?repos=vajzii%2Fmoodle-desktop&type=date&legend=bottom-right">
 <picture>
   <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/chart?repos=vajzii/moodle-desktop&type=date&theme=dark&legend=bottom-right" />
   <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/chart?repos=vajzii/moodle-desktop&type=date&legend=bottom-right" />
   <img alt="Star History Chart" src="https://api.star-history.com/chart?repos=vajzii/moodle-desktop&type=date&legend=bottom-right" />
 </picture>
</a>
