#!/usr/bin/env sh
# Installs Oxytone for the current user (no root needed):
#   ~/.local/bin/oxytone, a menu entry and the icon.
set -e
HERE="$(cd "$(dirname "$0")" && pwd)"
BIN="${HOME}/.local/bin"
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICONS="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/256x256/apps"

mkdir -p "$BIN" "$APPS" "$ICONS"
install -m 755 "$HERE/oxytone" "$BIN/oxytone"
install -m 644 "$HERE/oxytone.png" "$ICONS/oxytone.png"
sed "s|^Exec=oxytone|Exec=$BIN/oxytone|" "$HERE/oxytone.desktop" > "$APPS/oxytone.desktop"
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPS" || true
command -v gtk-update-icon-cache >/dev/null 2>&1 && gtk-update-icon-cache -q "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor" || true

echo "Oxytone installed. Start it from your app menu or run: $BIN/oxytone"
echo "Optional: put Soloist (the 'soloist' binary) into: ${XDG_CACHE_HOME:-$HOME/.cache}/oxytone/soloist/"
