#!/bin/bash
# Проверка на настоящей macOS: запуск, показ, раскрытие, перетаскивание, размер, автозапуск.
set -e
mkdir -p shots
python3 ci/mock.py & sleep 1
APP="/Applications/Florentin Planes.app"
ditto -x -k dist/FlorentinPlanes-Mac.zip /Applications
codesign --verify --deep --strict "$APP" && echo "signature ok"
file "$APP/Contents/MacOS/FlorentinPlanes"
export FLORENTIN_API=http://127.0.0.1:8099
swiftc -o /tmp/mouse ci/mouse.swift
/tmp/mouse move 700 600
"$APP/Contents/MacOS/FlorentinPlanes" > shots/mac-log.txt 2>&1 & PID=$!
shot() { screencapture -x "shots/mac-$1.png"; }
mem() { ps -o rss=,time= -p $PID | awk -v n="$1" '{printf "%s: rss %.1f MB, cpu %s\n", n, $1/1024, $2}'; footprint -p $PID 2>/dev/null | grep -i 'footprint:' | head -1 || true; }
alive() { kill -0 $PID || { echo "CRASHED at $1"; cat shots/mac-log.txt; exit 1; }; }
sleep 5; alive start; shot 1-flight; mem shown
/tmp/mouse move 200 110; sleep 0.5; /tmp/mouse click 200 110; sleep 2; alive open; shot 2-open; mem open
/tmp/mouse drag 200 110 760 300; sleep 1; alive drag; shot 3-dragged
/tmp/mouse scroll 3; sleep 1; alive zoom; shot 4-zoomed
for i in $(seq 20); do /tmp/mouse click 760 300; sleep 0.6; done; alive toggles; mem "after 20 toggles"
/tmp/mouse move 400 700; sleep 14; alive hide; shot 5-hidden; mem hidden; sleep 15; mem "hidden +15 s"
/tmp/mouse move 1022 300; sleep 1.5; shot 6-peek
defaults read online.roshpinaoverhead.desktop || true
cat ~/Library/LaunchAgents/online.roshpinaoverhead.desktop.plist
kill $PID; sleep 1
if arch -x86_64 true 2>/dev/null; then
  arch -x86_64 "$APP/Contents/MacOS/FlorentinPlanes" & P=$!; sleep 6; kill -0 $P && echo "Intel build runs"; kill $P
fi
