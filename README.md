# Moodle Desktop (Unofficial Pure-Rust Client)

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
  - View **Files & Folders** (one-click Download / Save & Open), **Pages**, **Quizzes**, **Forums** (read threads & post replies), **Attendance** (`mod_attendance` via `mobile_view_activity` & sessions), and toggle manual activity completion.
- **Native Assignment File Uploads & Graded Feedback**:
  - Pick one or more local files with your OS native file picker (`rfd`), upload directly via `/webservice/upload.php`, save submissions (`mod_assign_save_submission`), and finalize for grading (`mod_assign_submit_for_grading`) without opening a browser.
  - View graded submission **Feedback & Grade** cards including teacher comments, feedback files, and annotated PDFs.
- **Clean Gradebook**: Full-width formatted Grades table with HTML entity / `&nbsp;` decoding, percentage, range, weight, and teacher feedback.
- **Calendar, Notifications & Messages**:
  - Interactive monthly calendar + event list.
  - In-app Notification Center with unread filter, mark-as-read, and direct click-to-course navigation.
  - Split-pane Moodle Messaging with live thread history and reply composer.
- **Background OS Notifications & System Tray**:
  - Minimizes cleanly to the system tray on close (`Open Moodle Desktop`, `Check Notifications Now`, `Quit`).
  - Background polling for Moodle popup notifications, unread messages, and 24h/1h assignment deadline reminders with deduplication.
  - Clicking an OS toast brings the app forward and opens the relevant course, assignment tab, or chat thread.
- **Light & Dark Theme + Offline Cache**: Instant Light/Dark switching and local `redb` caching so courses and schedules load immediately even offline.

---

## Platform Support

| Platform | Codebase Support | Tested Status | Notes |
| --- | --- | --- | --- |
| **Windows 10 / 11 (x64)** | Supported | Verified & Tested | Native WinRT toasts (per-user AUMID), Schannel TLS, system tray, ~7.4 MB standalone `.exe` |
| **macOS (Apple Silicon / Intel)** | Cross-platform | CI Built | Uses `Security.framework` TLS, native macOS notifications, `NSOpenPanel`, and menu bar tray |
| **Linux (x64)** | Cross-platform | CI Built | Requires GTK3, AppIndicator3, and OpenSSL dev libraries (see Build section) |

> **Note:** Local development and runtime verification were performed on **Windows 11**. macOS and Linux builds are cross-platform by design and compiled via GitHub Actions in [`.github/workflows/release.yml`](.github/workflows/release.yml) — feedback or PRs from macOS/Linux users are welcome!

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
│   ├── config.rs           # SavedAccount, RecentSite, AppSettings
│   ├── storage.rs          # StorageRepository (ACID redb persistence & offline cache)
│   ├── html.rs             # HTML sanitizer, &nbsp; decoder & Moodle Mobile template parser
│   ├── notifications.rs    # NotificationService (OS toasts, AUMID registration, click routing)
│   └── tray.rs             # SystemTrayController & embedded brand icon decoder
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
    ├── calendar.rs         # Interactive monthly calendar & upcoming events
    ├── notifications_view.rs
    ├── messages_view.rs
    └── more_view.rs        # 2-column profile, accounts, notifications & appearance settings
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
