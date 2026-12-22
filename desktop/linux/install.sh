#!/bin/sh
# Ставит Florentin Planes в домашнюю папку, без прав администратора. Удалить: ./install.sh --remove
set -e
cd "$(dirname "$0")"
BIN="$HOME/.local/bin"; DATA="${XDG_DATA_HOME:-$HOME/.local/share}"
[ -x "$BIN/florentin-planes" ] && "$BIN/florentin-planes" --quit >/dev/null 2>&1 || true
if [ "$1" = "--remove" ]; then
  rm -f "$BIN/florentin-planes" "$DATA/applications/florentin-planes.desktop" \
    "$DATA/icons/hicolor/256x256/apps/florentin-planes.png" "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/florentin-planes.desktop"
  echo "Florentin Planes is removed."
  exit 0
fi
mkdir -p "$BIN" "$DATA/applications" "$DATA/icons/hicolor/256x256/apps"
sleep 1
install -m 755 florentin-planes "$BIN/florentin-planes"
install -m 644 florentin-planes.png "$DATA/icons/hicolor/256x256/apps/florentin-planes.png"
sed "s|^Exec=florentin-planes|Exec=\"$BIN/florentin-planes\"|" florentin-planes.desktop > "$DATA/applications/florentin-planes.desktop"
update-desktop-database "$DATA/applications" >/dev/null 2>&1 || true
nohup "$BIN/florentin-planes" >/dev/null 2>&1 &
echo "Florentin Planes is installed and running. Find it in the applications menu."
