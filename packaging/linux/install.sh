#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${HOME}/.local/bin"
APP_DIR="${HOME}/.local/share/applications"
ICON_DIR="${HOME}/.local/share/icons/hicolor/256x256/apps"

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"

install -m 755 "${SCRIPT_DIR}/aizbik" "${BIN_DIR}/aizbik"
install -m 644 "${SCRIPT_DIR}/icon.png" "${ICON_DIR}/aizbik.png"
sed "s|^Exec=aizbik|Exec=${BIN_DIR}/aizbik|" "${SCRIPT_DIR}/aizbik.desktop" > "${APP_DIR}/aizbik.desktop"
chmod 644 "${APP_DIR}/aizbik.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "${HOME}/.local/share/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "AIzbik установлен в ${BIN_DIR}/aizbik"
echo "Ярлык добавлен в меню приложений (${APP_DIR}/aizbik.desktop)"
if [[ ":${PATH}:" != *":${BIN_DIR}:"* ]]; then
    echo "Совет: добавь ${BIN_DIR} в PATH, чтобы запускать командой 'aizbik'."
fi
