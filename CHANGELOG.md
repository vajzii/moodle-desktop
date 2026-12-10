# Changelog

All notable changes to **Moodle Desktop (Unofficial)** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html)
and [Conventional Commits](https://www.conventionalcommits.org/).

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
