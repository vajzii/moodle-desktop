#!/usr/bin/env bash
# Packages Moodle Desktop on macOS into:
#   1. A native .app bundle with multi-resolution AppIcon.icns
#   2. A native Apple .pkg installer (All Users / Current User / Custom Location)
#   3. A drag-and-drop .dmg disk image
#
# Optional signing & notarization environment variables:
#   APPLE_SIGNING_IDENTITY    - "Developer ID Application: Name (TEAMID)"
#   APPLE_INSTALLER_IDENTITY  - "Developer ID Installer: Name (TEAMID)"
#   APPLE_ID                  - Apple ID email for notarytool
#   APPLE_APP_PASSWORD        - App-specific password for notarytool
#   APPLE_TEAM_ID             - 10-character Apple Developer Team ID

set -euo pipefail

VERSION="${1:-1.0.0}"
BINARY_PATH="${2:-target/release/moodle-desktop}"
OUT_DIR="${3:-dist}"
ARCH_LABEL="${4:-universal}"

APP_NAME="Moodle Desktop"
BUNDLE_ID="org.moodledesktop.app"
STAGE_DIR="$(mktemp -d)"
APP_DIR="${STAGE_DIR}/${APP_NAME}.app"

trap 'rm -rf "${STAGE_DIR}"' EXIT

mkdir -p "${OUT_DIR}"
mkdir -p "${APP_DIR}/Contents/MacOS" "${APP_DIR}/Contents/Resources"

# 1. Copy compiled binary
cp "${BINARY_PATH}" "${APP_DIR}/Contents/MacOS/moodle-desktop"
chmod +x "${APP_DIR}/Contents/MacOS/moodle-desktop"

# 2. Generate multi-resolution AppIcon.icns from assets/moodle-icon.png
ICONSET="${STAGE_DIR}/AppIcon.iconset"
mkdir -p "${ICONSET}"
for sz in 16 32 128 256 512; do
    sips -z "${sz}" "${sz}" assets/moodle-icon.png --out "${ICONSET}/icon_${sz}x${sz}.png" >/dev/null
    sz2=$((sz * 2))
    if [ "${sz2}" -le 512 ]; then
        sips -z "${sz2}" "${sz2}" assets/moodle-icon.png --out "${ICONSET}/icon_${sz}x${sz}@2x.png" >/dev/null
    fi
done
iconutil -c icns "${ICONSET}" -o "${APP_DIR}/Contents/Resources/AppIcon.icns"

# 3. Create Info.plist
cat > "${APP_DIR}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>${APP_NAME}</string>
    <key>CFBundleExecutable</key>
    <string>moodle-desktop</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>${APP_NAME}</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${VERSION}</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.education</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
EOF

# 4. Sign .app bundle (Developer ID when configured, ad-hoc fallback otherwise)
if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
    echo "Signing ${APP_NAME}.app with Developer ID Application..."
    codesign --force --deep --options runtime --timestamp \
        --sign "${APPLE_SIGNING_IDENTITY}" "${APP_DIR}"
    codesign --verify --deep --strict --verbose=2 "${APP_DIR}"
else
    echo "APPLE_SIGNING_IDENTITY not set — applying ad-hoc signature."
    codesign --force --deep --sign - "${APP_DIR}" || true
fi

# 5. Build native .pkg installer supporting All Users / Current User / Custom Location
PKG_ROOT="${STAGE_DIR}/pkgroot"
mkdir -p "${PKG_ROOT}/Applications"
cp -R "${APP_DIR}" "${PKG_ROOT}/Applications/"

pkgbuild \
    --root "${PKG_ROOT}" \
    --identifier "${BUNDLE_ID}" \
    --version "${VERSION}" \
    --install-location "/" \
    "${STAGE_DIR}/MoodleDesktopComponent.pkg"

sed "s/__VERSION__/${VERSION}/g" installer/macos/distribution.xml > "${STAGE_DIR}/distribution.xml"

PKG_OUT="${OUT_DIR}/moodle-desktop-macos-${ARCH_LABEL}-installer.pkg"
if [ -n "${APPLE_INSTALLER_IDENTITY:-}" ]; then
    echo "Building & signing installer .pkg..."
    productbuild \
        --distribution "${STAGE_DIR}/distribution.xml" \
        --package-path "${STAGE_DIR}" \
        --resources "." \
        --sign "${APPLE_INSTALLER_IDENTITY}" \
        "${PKG_OUT}"
else
    productbuild \
        --distribution "${STAGE_DIR}/distribution.xml" \
        --package-path "${STAGE_DIR}" \
        --resources "." \
        "${PKG_OUT}"
fi

# 6. Build drag-and-drop .dmg image
DMG_SRC="${STAGE_DIR}/dmgroot"
mkdir -p "${DMG_SRC}"
cp -R "${APP_DIR}" "${DMG_SRC}/"
ln -s /Applications "${DMG_SRC}/Applications"

DMG_OUT="${OUT_DIR}/moodle-desktop-macos-${ARCH_LABEL}.dmg"
hdiutil create \
    -volname "${APP_NAME}" \
    -srcfolder "${DMG_SRC}" \
    -ov \
    -format UDZO \
    "${DMG_OUT}"

if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
    codesign --force --timestamp --sign "${APPLE_SIGNING_IDENTITY}" "${DMG_OUT}"
fi

# 7. Optional Apple Notarization + Stapling when Apple credentials are provided
if [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_APP_PASSWORD:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ]; then
    echo "Submitting .pkg and .dmg for Apple notarization..."
    for artifact in "${PKG_OUT}" "${DMG_OUT}"; do
        xcrun notarytool submit "${artifact}" \
            --apple-id "${APPLE_ID}" \
            --password "${APPLE_APP_PASSWORD}" \
            --team-id "${APPLE_TEAM_ID}" \
            --wait
        xcrun stapler staple "${artifact}"
    done
    echo "Notarization and stapling complete."
fi

echo "Built macOS .pkg and .dmg in ${OUT_DIR}"
