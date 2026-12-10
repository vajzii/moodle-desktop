# Code Signing & Notarization Setup

Moodle Desktop's release workflow (`.github/workflows/release.yml`) automatically signs and notarizes release binaries whenever the corresponding GitHub Actions repository secrets are configured. Without secrets, CI produces unsigned / ad-hoc-signed builds cleanly alongside `SHA256SUMS.txt` checksums.

## Windows Authenticode Signing

Add these secrets under **Repository Settings → Secrets and variables → Actions**:

| Secret | Description |
| --- | --- |
| `WINDOWS_CERT_PFX_BASE64` | Base64-encoded `.pfx` code-signing certificate (`[Convert]::ToBase64String([IO.File]::ReadAllBytes("cert.pfx"))`) |
| `WINDOWS_CERT_PASSWORD` | Password protecting the `.pfx` file |

When present, CI signs `moodle-desktop.exe`, `moodle-desktop-windows-x64-portable.exe`, and `moodle-desktop-windows-x64-setup.exe` with SHA-256 and a DigiCert RFC 3161 timestamp.

## macOS Developer ID Signing & Notarization

Add these secrets under **Repository Settings → Secrets and variables → Actions**:

| Secret | Description |
| --- | --- |
| `APPLE_CERTIFICATE_BASE64` | Base64-encoded `.p12` containing both **Developer ID Application** and **Developer ID Installer** certificates |
| `APPLE_CERTIFICATE_PASSWORD` | Export password for the `.p12` bundle |
| `APPLE_SIGNING_IDENTITY` | Exact identity string, e.g. `Developer ID Application: Your Name (TEAMID1234)` |
| `APPLE_INSTALLER_IDENTITY` | Exact installer identity string, e.g. `Developer ID Installer: Your Name (TEAMID1234)` |
| `APPLE_ID` | Apple Developer account email (for `notarytool`) |
| `APPLE_APP_PASSWORD` | App-specific password generated at appleid.apple.com |
| `APPLE_TEAM_ID` | 10-character Apple Developer Team ID |

When present, `installer/macos/package.sh` signs the Universal `.app` bundle with Hardened Runtime, signs the `.pkg` and `.dmg`, submits both to Apple's notarization service (`xcrun notarytool submit --wait`), and staples the tickets (`xcrun stapler staple`).
