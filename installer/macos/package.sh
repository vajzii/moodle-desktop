#!/usr/bin/env bash
# Packages Moodle Desktop on macOS into:
#   1. A native .app bundle with multi-resolution AppIcon.icns
#   2. A native Apple .pkg installer (All Users / Current User / Custom Location)
#   3. A drag-and-drop .dmg disk image

set -euo pipefail

VERSION="${1:-0.2.0}"
BINARY_PATH="${2:-target/aarch64-apple-darwin/release/moodle-desktop}"
OUT_DIR="${3:-dist}"
ARCH_LABEL="${4:-arm64}"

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

# Ad-hoc codesign so macOS Gatekeeper / notifications handle the bundle cleanly
codesign --force --deep --sign - "${APP_DIR}" || true

# 4. Build native .pkg installer supporting All Users / Current User / Custom Location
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

productbuild \
    --distribution "${STAGE_DIR}/distribution.xml" \
    --package-path "${STAGE_DIR}" \
    --resources "." \
    "${OUT_DIR}/moodle-desktop-macos-${ARCH_LABEL}-installer.pkg"

# 5. Build drag-and-drop .dmg image
DMG_SRC="${STAGE_DIR}/dmgroot"
mkdir -p "${DMG_SRC}"
cp -R "${APP_DIR}" "${DMG_SRC}/"
ln -s /Applications "${DMG_SRC}/Applications"

hdiutil create \
    -volname "${APP_NAME}" \
    -srcfolder "${DMG_SRC}" \
    -ov \
    -format UDZO \
    "${OUT_DIR}/moodle-desktop-macos-${ARCH_LABEL}.dmg"

echo "Built macOS .pkg and .dmg in ${OUT_DIR}"
