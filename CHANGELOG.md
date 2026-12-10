# Changelog

All notable changes to **Moodle Desktop (Unofficial)** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html)
and [Conventional Commits](https://www.conventionalcommits.org/).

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
