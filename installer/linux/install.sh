#!/usr/bin/env bash
# Interactive & scriptable cross-distro installer for Moodle Desktop (Unofficial).
#
# Usage:
#   ./install.sh                           # Interactive wizard (All Users / Current User + Custom Dir)
#   ./install.sh --user                    # Current user (~/.local)
#   ./install.sh --all-users               # System-wide (/usr/local, requires sudo)
#   ./install.sh --prefix /opt/moodle      # Custom installation directory
#   ./install.sh --autostart               # Launch minimized on login
#   ./install.sh --uninstall               # Remove installed files

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MODE=""
PREFIX=""
AUTOSTART="no"
UNINSTALL="no"

while [[ $# -gt 0 ]]; do
    case "$1" in
        --all-users) MODE="all"; shift ;;
        --user) MODE="user"; shift ;;
        --prefix) PREFIX="$2"; shift 2 ;;
        --autostart) AUTOSTART="yes"; shift ;;
        --uninstall) UNINSTALL="yes"; shift ;;
        -h|--help)
            sed -n '2,10p' "$0"
            exit 0
            ;;
        *)
            echo "Unknown option: $1" >&2
            exit 1
            ;;
    esac
done

echo "=============================================="
echo "  Moodle Desktop (Unofficial) — Linux Setup"
echo "=============================================="

# Interactive prompts when flags are omitted
if [[ -z "${MODE}" ]]; then
    echo "Select install scope:"
    echo "  1) Current user only (no sudo required)"
    echo "  2) All users (system-wide, requires sudo)"
    read -rp "Choice [1/2] (default: 1): " choice
    if [[ "${choice}" == "2" ]]; then
        MODE="all"
    else
        MODE="user"
    fi
fi

if [[ "${MODE}" == "all" ]]; then
    DEFAULT_PREFIX="/usr/local"
    APPS_DIR="/usr/share/applications"
    ICON_DIR="/usr/share/icons/hicolor/512x512/apps"
    AUTOSTART_DIR="/etc/xdg/autostart"
    SUDO="sudo"
    if [[ "${EUID}" -eq 0 ]]; then SUDO=""; fi
else
    DEFAULT_PREFIX="${HOME}/.local"
    APPS_DIR="${HOME}/.local/share/applications"
    ICON_DIR="${HOME}/.local/share/icons/hicolor/512x512/apps"
    AUTOSTART_DIR="${HOME}/.config/autostart"
    SUDO=""
fi

if [[ -z "${PREFIX}" ]]; then
    read -rp "Install directory [${DEFAULT_PREFIX}]: " custom_prefix
    PREFIX="${custom_prefix:-${DEFAULT_PREFIX}}"
fi

BIN_DIR="${PREFIX}/bin"
BIN_PATH="${BIN_DIR}/moodle-desktop"
DESKTOP_FILE="${APPS_DIR}/moodle-desktop.desktop"
ICON_FILE="${ICON_DIR}/moodle-desktop.png"
AUTOSTART_FILE="${AUTOSTART_DIR}/moodle-desktop.desktop"

if [[ "${UNINSTALL}" == "yes" ]]; then
    echo "Removing Moodle Desktop from ${PREFIX}..."
    ${SUDO} rm -f "${BIN_PATH}" "${DESKTOP_FILE}" "${ICON_FILE}" "${AUTOSTART_FILE}"
    command -v update-desktop-database >/dev/null 2>&1 && ${SUDO} update-desktop-database -q "${APPS_DIR}" || true
    echo "Uninstalled cleanly."
    exit 0
fi

if [[ "${AUTOSTART}" == "no" && -t 0 ]]; then
    read -rp "Start Moodle Desktop automatically on login (minimized to tray)? [y/N]: " ans
    if [[ "${ans,,}" == "y" || "${ans,,}" == "yes" ]]; then
        AUTOSTART="yes"
    fi
fi

echo "Installing to ${BIN_PATH}..."
${SUDO} mkdir -p "${BIN_DIR}" "${APPS_DIR}" "${ICON_DIR}"
${SUDO} install -m 755 "${SCRIPT_DIR}/moodle-desktop" "${BIN_PATH}"
${SUDO} install -m 644 "${SCRIPT_DIR}/moodle-icon.png" "${ICON_FILE}"

TMP_DESKTOP="$(mktemp)"
sed "s|__EXEC_PATH__|${BIN_PATH}|g" "${SCRIPT_DIR}/moodle-desktop.desktop" > "${TMP_DESKTOP}"
${SUDO} install -m 644 "${TMP_DESKTOP}" "${DESKTOP_FILE}"

if [[ "${AUTOSTART}" == "yes" ]]; then
    ${SUDO} mkdir -p "${AUTOSTART_DIR}"
    sed "s|Exec=${BIN_PATH}|Exec=${BIN_PATH} --minimized|g" "${TMP_DESKTOP}" > "${TMP_DESKTOP}.auto"
    ${SUDO} install -m 644 "${TMP_DESKTOP}.auto" "${AUTOSTART_FILE}"
    rm -f "${TMP_DESKTOP}.auto"
fi
rm -f "${TMP_DESKTOP}"

command -v update-desktop-database >/dev/null 2>&1 && ${SUDO} update-desktop-database -q "${APPS_DIR}" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && ${SUDO} gtk-update-icon-cache -q -f "$(dirname "$(dirname "${ICON_DIR}")")" || true

echo ""
echo "Installation complete!"
echo "  Binary:   ${BIN_PATH}"
echo "  Launcher: ${DESKTOP_FILE}"
echo "  Icon:     ${ICON_FILE}"
if [[ "${AUTOSTART}" == "yes" ]]; then
    echo "  Autostart enabled (${AUTOSTART_FILE})"
fi
echo ""
echo "To uninstall later, run: ./install.sh --uninstall --$( [[ "${MODE}" == "all" ]] && echo "all-users" || echo "user" ) --prefix \"${PREFIX}\""
