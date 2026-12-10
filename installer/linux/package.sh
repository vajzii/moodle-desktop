#!/usr/bin/env bash
# Builds:
#   1. moodle-desktop-linux-<arch>.deb (Debian/Ubuntu system-wide package)
#   2. moodle-desktop-linux-<arch>-installer.tar.gz (interactive cross-distro installer
#      supporting All Users / Current User, custom directory, autostart, and uninstall)

set -euo pipefail

VERSION="${1:-1.0.0}"
BINARY_PATH="${2:-target/x86_64-unknown-linux-gnu/release/moodle-desktop}"
OUT_DIR="${3:-dist}"
ARCH_LABEL="${4:-x64}"

case "${ARCH_LABEL}" in
    x64|amd64)
        ARCH_LABEL="x64"
        DEB_ARCH="amd64"
        ;;
    arm64|aarch64)
        ARCH_LABEL="arm64"
        DEB_ARCH="arm64"
        ;;
    *)
        echo "Unsupported Linux architecture label: ${ARCH_LABEL}" >&2
        exit 1
        ;;
esac

STAGE_DIR="$(mktemp -d)"
trap 'rm -rf "${STAGE_DIR}"' EXIT
mkdir -p "${OUT_DIR}"

# --- 1. Build .deb package ---
DEB_ROOT="${STAGE_DIR}/moodle-desktop_${VERSION}_${DEB_ARCH}"
mkdir -p \
    "${DEB_ROOT}/DEBIAN" \
    "${DEB_ROOT}/usr/bin" \
    "${DEB_ROOT}/usr/share/applications" \
    "${DEB_ROOT}/usr/share/icons/hicolor/512x512/apps"

cp "${BINARY_PATH}" "${DEB_ROOT}/usr/bin/moodle-desktop"
chmod 755 "${DEB_ROOT}/usr/bin/moodle-desktop"
cp assets/moodle-icon.png "${DEB_ROOT}/usr/share/icons/hicolor/512x512/apps/moodle-desktop.png"
sed 's|__EXEC_PATH__|/usr/bin/moodle-desktop|g' installer/linux/moodle-desktop.desktop \
    > "${DEB_ROOT}/usr/share/applications/moodle-desktop.desktop"

INSTALLED_KB=$(du -sk "${DEB_ROOT}/usr" | awk '{print $1}')

cat > "${DEB_ROOT}/DEBIAN/control" <<EOF
Package: moodle-desktop
Version: ${VERSION}
Section: education
Priority: optional
Architecture: ${DEB_ARCH}
Installed-Size: ${INSTALLED_KB}
Depends: libgtk-3-0, libayatana-appindicator3-1 | libappindicator3-1, libssl3 | libssl1.1
Maintainer: Moodle Desktop Contributors <https://github.com/vajzii/moodle-desktop>
Homepage: https://github.com/vajzii/moodle-desktop
Description: Unofficial pure-Rust desktop client for Moodle
 Lightweight native desktop client for Moodle modeled after the Moodle Mobile
 app, with native OS notifications, system tray, offline cache, gradebook,
 interactive quizzes, attendance viewing, auto-updater, and direct assignment
 file uploads. Not affiliated with Moodle Pty Ltd (Moodle HQ).
EOF

cat > "${DEB_ROOT}/DEBIAN/postinst" <<'EOF'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -f /usr/share/icons/hicolor || true
EOF
chmod 755 "${DEB_ROOT}/DEBIAN/postinst"

cat > "${DEB_ROOT}/DEBIAN/postrm" <<'EOF'
#!/bin/sh
set -e
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database -q || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q -f /usr/share/icons/hicolor || true
EOF
chmod 755 "${DEB_ROOT}/DEBIAN/postrm"

dpkg-deb --build --root-owner-group "${DEB_ROOT}" "${OUT_DIR}/moodle-desktop-linux-${ARCH_LABEL}.deb"

# --- 2. Build universal cross-distro installer tarball ---
TAR_ROOT="${STAGE_DIR}/moodle-desktop-linux-${ARCH_LABEL}-installer"
mkdir -p "${TAR_ROOT}"
cp "${BINARY_PATH}" "${TAR_ROOT}/moodle-desktop"
chmod 755 "${TAR_ROOT}/moodle-desktop"
cp assets/moodle-icon.png "${TAR_ROOT}/moodle-icon.png"
cp installer/linux/moodle-desktop.desktop "${TAR_ROOT}/moodle-desktop.desktop"
cp installer/linux/install.sh "${TAR_ROOT}/install.sh"
cp LICENSE "${TAR_ROOT}/LICENSE"
chmod 755 "${TAR_ROOT}/install.sh"

tar -czf "${OUT_DIR}/moodle-desktop-linux-${ARCH_LABEL}-installer.tar.gz" -C "${STAGE_DIR}" "moodle-desktop-linux-${ARCH_LABEL}-installer"

echo "Built Linux (${ARCH_LABEL}) .deb and cross-distro installer tarball in ${OUT_DIR}"
