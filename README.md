# Moodle (Unofficial Pure-Rust Desktop Client)

> **Disclaimer:** This is an **unofficial, independent, community-built open-source project**. It is **not affiliated with, endorsed by, or maintained by Moodle Pty Ltd (Moodle HQ)**. "Moodle" is a registered trademark of Moodle Pty Ltd. Moodle HQ officially discontinued its legacy Electron desktop app in May 2021 — this project is a lightweight, native pure-Rust desktop client built to fill that gap using Moodle's public Mobile Web Services API.

A fast, lightweight (~7 MB release binary), 100% pure-Rust desktop client for Moodle modeled after the Moodle Mobile app — built with `eframe`/`egui` (GPU-rendered, zero WebView, zero Electron), `tokio`, `reqwest` (native OS TLS), `redb` embedded offline storage, native OS notifications, and a system tray.

---

## Features

- **Multi-Environment Site Selector**: Connect to any Moodle server that has Moodle Mobile Web Services enabled (`tool_mobile_get_public_config`), remember recently used environments, and switch between multiple accounts/institutions seamlessly.
- **Flexible Authentication**: Supports both direct in-app credentials (`typeoflogin = 1`) and browser SSO / Moodle Mobile security tokens (`typeoflogin = 2 / 3`). Tokens are stored locally; raw passwords are never saved.
- **Dashboard & Timeline**: Quick summary stats, recently accessed courses, filterable upcoming deadlines (`7 days`, `30 days`, `All`), and a live Recent Alerts panel.
- **Courses & Activities**:
  - Search & filter (`All`, `In progress`, `Future`, `Past`, `Starred`) in a responsive multi-column card grid with upcoming deadline cues.
  - Course Detail with a 2-column layout (sections & modules on the left; Upcoming Deadlines, Grades Snapshot, quick Assignments jump list, and Course Info on the right).
  - View **Files & Folders** (one-click Download / Save & Open), **Pages**, **Forums** (read threads & post replies), **Attendance** (`mod_attendance` via `mobile_view_activity` & sessions), and toggle manual activity completion.
  - **Native Interactive Quiz-Taking & Review**: View quiz rules and attempt history, start or resume timed attempts directly in-app (single-choice, multi-select, true/false, short answer, numerical, essay, and matching dropdowns with live countdown timer, pagination, Save Progress, and Submit & Finish), and review graded attempts with question feedback — plus a one-click browser fallback for custom canvas question types.
- **Native Assignment File Uploads & Graded Feedback**:
  - Pick one or more local files with your OS native file picker (`rfd`), upload directly via `/webservice/upload.php`, save submissions (`mod_assign_save_submission`), and finalize for grading (`mod_assign_submit_for_grading`) without opening a browser.
  - View graded submission **Feedback & Grade** cards including teacher comments, feedback files, and annotated PDFs.
- **Clean Gradebook**: Full-width formatted Grades table with HTML entity / `&nbsp;` decoding, percentage, range, weight, and teacher feedback.
- **Calendar, Notifications & Messages**:
  - Interactive monthly calendar + event list.
  - In-app Notification Center with unread filter, mark-as-read, and direct click-to-course navigation.
  - Split-pane Moodle Messaging with live thread history and reply composer.
- **Background OS Notifications, Autostart & System Tray**:
  - Minimizes cleanly to the system tray on close (`Open Moodle Desktop`, `Check Notifications Now`, `Quit`).
  - Built-in **Launch on Login** toggle in Settings (Windows Registry, macOS `LaunchAgents`, Linux XDG autostart).
  - Background polling for Moodle popup notifications, unread messages, and 24h/1h assignment deadline reminders with deduplication.
  - Clicking an OS toast brings the app forward and opens the relevant course, assignment tab, or chat thread (Windows WinRT + Linux D-Bus actions).
- **Seamless In-App Auto-Updater & Dual Release Tracks**:
  - Switch cleanly between **Official (Stable)** releases (tagged manually on demand) and **Nightly (Every Commit)** builds (automatically rebuilt after every commit to `main`) — with strict no-downgrade enforcement.
  - View the current version, release track, and commit SHA in the window title (`Moodle (nightly · <sha>)` for Nightly), sidebar, `--version`, Windows executable VersionInfo, and **More & Settings → Software Updates**.
  - Downloads and verifies updates against `SHA256SUMS.txt` via pure-Rust SHA-256, replaces the binary in-place without spawning an external installer wizard, and relaunches automatically.
- **Light & Dark Theme + Offline Cache**: Instant Light/Dark switching and local `redb` caching so courses and schedules load immediately even offline.

---

## Platform Support & Installers

Every GitHub Release ships native installers with the Moodle app icon, custom installation directory selection, and All Users / Current User install modes:

| Platform | Recommended Setup | Alternative | Capabilities |
| --- | --- | --- | --- |
| **Windows 10 / 11 (x64)** | `moodle-desktop-windows-x64-setup.exe` (Inno Setup) | `moodle-desktop-windows-x64-portable.exe` | All Users (`Program Files`) or Current User (`%LOCALAPPDATA%\Programs`), custom folder, Start Menu AUMID shortcut, optional **Start with Windows (minimized)**, clean uninstaller |
| **macOS (Universal — Apple Silicon + Intel)** | `moodle-desktop-macos-universal-installer.pkg` | `moodle-desktop-macos-universal.dmg` | Universal `arm64 + x86_64` `.app` bundle with retina `AppIcon.icns`; All Users (`/Applications`), Current User (`~/Applications`), or custom location |
| **Linux (x64 & ARM64)** | `moodle-desktop-linux-{x64,arm64}.deb` | `moodle-desktop-linux-{x64,arm64}-installer.tar.gz` (`./install.sh`) | Desktop entry + 512px hicolor icon; interactive `install.sh` supports All Users / Current User, custom `--prefix`, `--autostart`, and `--uninstall` |

Every release publishes `SHA256SUMS.txt` checksums (verified automatically by the in-app updater). See [`docs/SIGNING.md`](docs/SIGNING.md) to enable automated Windows Authenticode signing and Apple Developer ID notarization via GitHub Actions secrets.

### macOS Gatekeeper Notice ("Apple could not verify…")

Because this is an independent open-source build without a paid Apple Developer ID notarization certificate, macOS Gatekeeper may display *"Apple could not verify `moodle-desktop-macos-universal-installer.pkg` is free of malware"* on first launch. To open it safely:

- **Via System Settings (recommended):**
  1. Double-click the downloaded `.pkg` installer and click **Done** on the warning dialog.
  2. Open **System Settings → Privacy & Security**, scroll down to **Security**, and click **Open Anyway**.
  3. *(If prompted again when first opening `Moodle.app`, repeat step 2 once for the app.)*
- **Via Terminal:**
  ```bash
  xattr -d com.apple.quarantine ~/Downloads/moodle-desktop-macos-universal-installer.pkg
  open ~/Downloads/moodle-desktop-macos-universal-installer.pkg
  ```
  If you used the `.dmg` or are prompted when launching the app, clear quarantine on the installed bundle:
  ```bash
  xattr -cr "/Applications/Moodle.app"
  ```

### Command-Line Flags
- `--minimized` / `-m`: Starts hidden directly in the system tray (used automatically by Start-on-Login).
- `--version` / `-V`: Prints the application version and exits.
- `--help` / `-h`: Prints CLI usage information and exits.

---

## Architecture

The project is organized into clean, encapsulated packages:

```text
src/
├── main.rs                 # Entry point, Tokio runtime, viewport & embedded icon bootstrap
├── api/                    # Moodle Mobile Web Services REST & multipart upload layer
│   ├── client.rs           # Encapsulated MoodleClient (auth, REST RPC, uploads/downloads)
│   └── models.rs           # Strongly-typed Moodle Web Services DTOs
├── core/                   # Domain entities & OS services
│   ├── autostart.rs        # Cross-platform Launch-on-Login (Windows/macOS/Linux)
│   ├── config.rs           # SavedAccount, RecentSite, ReleaseChannel, AppSettings
│   ├── html.rs             # HTML sanitizer, &nbsp; decoder, status formatter & template parser
│   ├── identity.rs         # Encapsulated AppIdentity value object (name, channel, title, SHA)
│   ├── notifications.rs    # NotificationService (Windows/macOS/Linux toasts & activity deep-linking)
│   ├── quiz_parser.rs      # Pure-Rust Moodle Quiz HTML question & feedback parser
│   ├── storage.rs          # StorageRepository (ACID redb persistence & offline cache)
│   ├── tray.rs             # SystemTrayController & embedded brand icon decoder
│   └── updater.rs          # GitHub Releases auto-updater + pure-Rust SHA-256 verification
├── app/                    # Application state & orchestration
│   ├── mod.rs              # MoodleDesktopApp coordinator (eframe::App)
│   ├── events.rs           # Typed async AppEvent message bus
│   ├── state.rs            # WorkspaceState & cache hydration
│   └── sidebar.rs          # Left navigation rail view
└── ui/                     # Pure-Rust egui design system & views
    ├── icons.rs            # Resolution-independent vector icons painted via egui::Painter
    ├── theme.rs            # MoodlePalette, native font loader, reusable styled widgets
    ├── site_selector.rs    # Launch environment picker & login screen
    ├── home.rs             # Dashboard, stats, recent courses, timeline & alerts
    ├── courses.rs          # Courses grid, detail rail, assignments uploader, attendance, grades
    ├── quiz_view.rs        # Native interactive Quiz Runner & Attempt Review views
    ├── calendar.rs         # Interactive monthly calendar & upcoming events
    ├── notifications_view.rs
    ├── messages_view.rs
    └── more_view.rs        # 2-column profile, accounts, updates, notifications & settings
```

---

## Building from Source

### Prerequisites
- [Rust](https://rustup.rs/) (edition 2024 / Rust 1.85+)

### Windows
With Visual Studio C++ Build Tools installed:
```powershell
cargo run --release
```

Or without MSVC installed (using Rust's bundled `stable-x86_64-pc-windows-gnu` + `x86_64-pc-windows-gnullvm` self-contained LLVM linker):
```powershell
.\run.ps1 -Release
```

### macOS
```bash
cargo build --release
./target/release/moodle-desktop
```

### Linux (Ubuntu / Debian)
```bash
sudo apt-get update
sudo apt-get install -y libgtk-3-dev libayatana-appindicator3-dev libxdo-dev libssl-dev pkg-config
cargo build --release
./target/release/moodle-desktop
```

---

## Privacy & Security

- All Moodle communication happens **directly between your machine and your chosen Moodle server over HTTPS**. No third-party relay server is used.
- Authentication uses Moodle's official `moodle_mobile_app` Web Service token; your raw password is never stored on disk.
- All cached data, accounts, and settings live exclusively in your local OS application data directory (`%LOCALAPPDATA%\MoodleDesktop` on Windows, `~/Library/Application Support/org.MoodleDesktop.MoodleDesktop` on macOS, `~/.local/share/moodledesktop` on Linux).

---

## License

Licensed under the [MIT License](LICENSE).

> **Third-party icon notice:** The embedded Moodle logo icon is used solely for identification of the Moodle platform. All Moodle trademarks belong to Moodle Pty Ltd.
