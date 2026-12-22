#!/bin/sh
# Собирает dist/FlorentinPlanes-Linux.deb и .tar.gz. Нужны rustup и musl-tools; программа статическая, подходит любому дистрибутиву.
set -e
cd "$(dirname "$0")"
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rustup target add x86_64-unknown-linux-musl
cargo build --release --target x86_64-unknown-linux-musl
BIN=target/x86_64-unknown-linux-musl/release/FlorentinPlanes
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; mkdir -p dist

R="$T/deb"
install -D -m 755 "$BIN" "$R/usr/bin/florentin-planes"
install -D -m 644 linux/florentin-planes.desktop "$R/usr/share/applications/florentin-planes.desktop"
install -D -m 644 assets/icon.png "$R/usr/share/icons/hicolor/256x256/apps/florentin-planes.png"
install -D -m 644 ../LICENSE "$R/usr/share/doc/florentin-planes/copyright"
mkdir -p "$R/DEBIAN"
cat > "$R/DEBIAN/control" <<C
Package: florentin-planes
Version: $V
Architecture: amd64
Maintainer: Alex Goldenberg <algoldenberg@users.noreply.github.com>
Installed-Size: $(du -sk "$R/usr" | cut -f1)
Recommends: xdg-utils, pulseaudio-utils | pipewire-bin | alsa-utils
Section: utils
Priority: optional
Homepage: https://github.com/algoldenberg/AirPlaneTracker
Description: Tiny airport board for your desktop
 Slides out from the edge of the screen when a plane flies over
 Florentin, Tel Aviv, and shows who it is and where it came from.
C
# Работающую копию закрываем: и перед удалением, и перед обновлением. Ищем по командной строке, а не по имени:
# имя система обрезает до 15 букв, и под него попал бы сам этот скрипт
cat > "$R/DEBIAN/prerm" <<'P'
#!/bin/sh
pkill -f '^(/usr/bin/)?florentin-planes( |$)' || true
P
chmod 755 "$R/DEBIAN/prerm"
dpkg-deb --root-owner-group -Zxz --build "$R" dist/FlorentinPlanes-Linux.deb >/dev/null

D="$T/FlorentinPlanes"; mkdir "$D"
install -m 755 "$BIN" "$D/florentin-planes"; install -m 755 linux/install.sh "$D/install.sh"
cp linux/florentin-planes.desktop "$D/"; cp assets/icon.png "$D/florentin-planes.png"; cp ../LICENSE "$D/"
tar -C "$T" --owner=0 --group=0 -czf dist/FlorentinPlanes-Linux.tar.gz FlorentinPlanes
ls -l dist/FlorentinPlanes-Linux.*
