#!/usr/bin/env bash
set -euo pipefail

rm -f "${HOME}/.local/bin/aizbik"
rm -f "${HOME}/.local/share/applications/aizbik.desktop"
rm -f "${HOME}/.local/share/icons/hicolor/256x256/apps/aizbik.png"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "${HOME}/.local/share/applications" || true
fi

echo "AIzbik удалён."
