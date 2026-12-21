#!/bin/sh
# Собирает универсальный (Intel + Apple Silicon) Florentin Planes.app в dist/. Запускать на Mac.
set -e
cd "$(dirname "$0")"
export MACOSX_DEPLOYMENT_TARGET=11.0
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
APP="dist/Florentin Planes.app"
rm -rf "$APP"; mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create -output "$APP/Contents/MacOS/FlorentinPlanes" \
  target/x86_64-apple-darwin/release/FlorentinPlanes target/aarch64-apple-darwin/release/FlorentinPlanes
cp assets/Info.plist "$APP/Contents/"; cp assets/app.icns "$APP/Contents/Resources/"
codesign --force --sign - "$APP"
rm -f dist/FlorentinPlanes-Mac.zip
ditto -c -k --keepParent "$APP" dist/FlorentinPlanes-Mac.zip
