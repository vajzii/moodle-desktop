# Changelog

All notable changes to **Moodle Desktop (Unofficial)** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html)
and [Conventional Commits](https://www.conventionalcommits.org/).

## [1.3.0] - 2026-12-20

### Added
- **Notification Category Filter Chips & Per-Card Badges**: Filter Moodle alerts by category (`Assignments`, `Grades`, `Forums`, `Quizzes`, `Deadlines`, `Messages`, `Other`) with live counts and color-coded badges on each notification card.
- **Drag-and-Drop Assignment Uploads & Rich Inline Previews**: Drag and drop files directly onto assignment submission panels, inspect attached images in a full in-app lightbox viewer, and render rich HTML tables and syntax-styled code blocks inline.
- **Offline Demo Mode & Automated Screenshot Capture (`--demo`)**: Launch Moodle Desktop with realistic offline sample data and capture full UI showcase screenshots without signing into a live Moodle instance.

### Fixed
- **Windows System Tray & Toast Restore**: Restoring the hidden window from **"Open Moodle Desktop"**, tray icon clicks, or OS toast notifications now wakes and brings the window to the foreground immediately via native Win32 window activation.
- **Wrapped Checkbox Layout**: Fixed horizontal offset and label clipping on narrow panels by measuring and painting wrapped checkbox labels cleanly.
- **Moodle Mobile HTTP Headers**: Aligned the HTTP `User-Agent` and `Accept` / `Accept-Language` headers with the standard Moodle Mobile client.

## [1.2.0] - 2026-12-15

### Added
- **Silent In-App Self-Update & Auto-Relaunch**: Updating or switching between Official and Nightly tracks now downloads the SHA-256-verified binary/bundle, swaps it in-place, and restarts **Moodle** automatically — no external setup wizard.
- **Strict No-Downgrade Track Switching**: Removed manual version downgrading so users cleanly upgrade forward or switch between **Official (Stable)** and **Nightly (Every Commit)**.

### Fixed
- **Unified Input Surface Colors**: Matched the **Sync interval** box/slider and all dropdown/text input fills (`widgets.inactive`, `hovered`, `open`) to `bg_input` for 1:1 visual consistency with the Downloads folder input.
- **Settings Card Width Clamp**: Locked max width on Settings cards and the inner download status container so long filenames never overlap the adjacent column.

## [1.1.1] - 2026-12-15

### Added
- **What's New Release Highlights**: The in-app **Update available** card now displays actual changelog highlights instead of release boilerplate/disclaimers, and Official GitHub Releases automatically include the version's `What's New` notes from `CHANGELOG.md`.
- **macOS Gatekeeper Installation Guide**: Documented macOS Gatekeeper steps in `README.md` and release notes for unsigned community builds.

### Fixed
- **Settings Layout When Window Is Narrow or Downloading**: Wrapped long download progress strings, release-track controls, and update banners cleanly inside their cards and tuned the 2-column breakpoint (`920px`) so nothing overlaps into the adjacent column.

## [1.1.0] - 2026-12-15

### Added
- **App Identity & Dual Release Tracks (`src/core/identity.rs`, `src/core/updater.rs`)**:
  - Renamed user-facing application title, tray, notifications, and installers to **Moodle**, with Nightly builds clearly marked in the window title bar as `Moodle (nightly · <sha>)` via an encapsulated `AppIdentity` value object.
  - Added **Official (Stable)** vs. **Nightly (Every Commit)** release track selection, **Check Releases**, and an interactive **Install or Switch to a Specific Version** picker in **More & Settings → Software Updates**.
  - Automated rolling **Nightly** GitHub pre-releases after every commit to `main`, while Official releases publish only on explicit `v*` tags.
- **In-App Notification Activity Deep-Linking**: Clicking notifications, **Go to Activity**, or Moodle activity links inside expanded notifications now jumps directly to the matching Assignment, Forum/Discussion, Quiz, Attendance, Page, Grades, or Messages view inside the app (using `core_course_get_course_module` when needed) instead of opening the browser.

### Fixed
- **Scrolling While Selecting / Copying Text**: Enabled `always_scroll_the_only_direction` so **Shift + touchpad/wheel scroll** scrolls vertical views smoothly while extending selections, and added smooth edge auto-scrolling when drag-selecting text near the top or bottom of the window.
- **Submission & Quiz Status Formatting**: Formatted raw Moodle API status tokens (`notgraded` → `Not graded`, `inprogress` → `In progress`, `new` → `No submission`, etc.).
- **Settings Layout & Badge Alignment**: Replaced `Frame`-stretched pill badges with exact `20px` custom-painted pills, eliminated Profile card button/release overlap, and fixed Account card vertical centering.

## [1.0.0] - 2026-12-10

### Added
- **In-App Auto-Updater (`src/core/updater.rs`)**: Automatically checks GitHub Releases on startup (configurable in **More & Settings**), displays a dismissible update banner when a newer release is available, matches the right installer for the current OS & CPU architecture, verifies downloads against `SHA256SUMS.txt` using pure-Rust FIPS 180-4 SHA-256, and launches the installer.
- **Native Interactive Quiz-Taking & Review (`src/core/quiz_parser.rs`, `src/ui/quiz_view.rs`)**: Full Moodle `mod_quiz` Web Services integration (`get_quiz_access_information`, `get_user_attempts`, `start_attempt`, `get_attempt_data`, `process_attempt`, `get_attempt_review`) with live countdown timer, page navigation, Save Progress, Submit & Finish confirmation, support for single-choice, multi-select, true/false, short answer, numerical, essay, and matching dropdown questions, plus graded Attempt Review with question feedback.
- **Cross-Platform Autostart Manager (`src/core/autostart.rs`)**: In-app **Launch automatically on login (minimized to tray)** toggle wired to Windows Registry (`HKCU\...\Run`), macOS `~/Library/LaunchAgents/org.moodledesktop.app.plist`, and Linux `~/.config/autostart/moodle-desktop.desktop`.
- **Linux & macOS Notification Parity**: Added Linux D-Bus click-to-navigate notification actions + desktop icon path, and macOS bundle identifier (`org.moodledesktop.app`) registration.
- **Universal macOS & Linux ARM64 Release Matrix**: CI now produces a single Universal macOS binary (`arm64` + `x86_64` via `lipo`), Linux `x64` + `arm64` `.deb` and cross-distro installers, Windows `x64` setup + portable executables, `SHA256SUMS.txt` release checksums, automated headless smoke tests across all platforms, and turnkey optional Windows Authenticode + Apple Developer ID signing & notarization hooks (documented in `docs/SIGNING.md`).
- **CLI Flags**: Added `--version` / `-V` and `--help` / `-h`.

## [0.2.0] - 2026-12-10

### Added
- **Cross-Platform Native Installers**:
  - **Windows**: Inno Setup 6 installer (`moodle-desktop-windows-x64-setup.exe`) supporting All Users vs. Current User install mode, custom install directory, Start Menu AUMID shortcut, optional Desktop shortcut, optional Start with Windows (`--minimized`), and clean uninstaller; plus embedded multi-resolution `.ico` & VersionInfo in `moodle-desktop.exe`.
  - **macOS**: Native `Moodle Desktop.app` bundle with multi-resolution `AppIcon.icns`, distributed as both an Apple `.pkg` installer (All Users, Current User, or Custom Location) and a drag-and-drop `.dmg`.
  - **Linux**: Debian/Ubuntu `.deb` package with `.desktop` launcher & hicolor icon, plus a universal cross-distro `install.sh` tarball supporting All Users / Current User, custom `--prefix`, `--autostart`, and `--uninstall`.
- **`--minimized` / `-m` Launch Flag**: Allows OS auto-start entries to launch Moodle Desktop silently into the system tray.

## [0.1.0] - 2026-12-10

### Added
- **Multi-Environment Site Selector**: Auto-discovery via `tool_mobile_get_public_config`, Last Used history, saved multi-account switching, in-app credential login, and browser SSO / token sign-in.
- **Moodle Mobile-Inspired Pure-Rust UI**: Light and Dark Moodle 4.5+ theme with native OS typography (`Segoe UI` / system sans-serif) and 30+ crisp custom-painted vector icons.
- **Dashboard & Calendar**: Quick stat cards, recently accessed courses, filterable Timeline (`7 days`, `30 days`, `All`), Recent Alerts panel, and interactive monthly calendar.
- **Courses, Activities & Attendance**: Responsive multi-column courses grid, 2-column Course Detail with live Upcoming Deadlines / Grades Snapshot / Assignments side rail, inline Page & Quiz viewers, Attendance (`mod_attendance` `mobile_view_activity`), Forums with reply composer, and one-click file downloads.
- **Native Assignment File Uploads & Graded Feedback**: OS file picker (`rfd`), multipart draft uploads (`/webservice/upload.php`), submission saving (`mod_assign_save_submission`), finalization (`mod_assign_submit_for_grading`), and full graded feedback (comments, feedback files, annotated PDFs).
- **Clean Gradebook**: Full-width padded Grades table with complete HTML entity and `&nbsp;` decoding.
- **Desktop Notifications & System Tray**: Background polling for Moodle alerts, unread messages, and 24h/1h deadline reminders; Windows AUMID toast registration, click-to-course navigation, and minimize-to-tray support.
- **Offline Storage**: Pure-Rust `redb` ACID database for accounts, settings, alert deduplication, and offline caches.
- **Multi-Platform Release CI**: GitHub Actions workflow building Windows, macOS, and Linux binaries on `v*` tags.
