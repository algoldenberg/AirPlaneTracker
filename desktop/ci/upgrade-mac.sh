#!/bin/bash
# Обновление на настоящей macOS: стояла старая версия, поверх поставили новую. Сравнивает выпущенную и собранную.
mkdir -p shots
ID=online.roshpinaoverhead.desktop; APP="/Applications/Florentin Planes.app"; fail=0
R=https://github.com/algoldenberg/AirPlaneTracker/releases/download
curl -sfL -o /tmp/1.0.0.zip $R/desktop-v1.0.0/FlorentinPlanes-Mac.zip
curl -sfL -o /tmp/1.1.0.zip $R/desktop-v1.1.0/FlorentinPlanes-Mac.zip
cat > /tmp/win.swift <<'S'
import CoreGraphics
let l = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as! [[String: Any]]
let n = l.filter { ($0["kCGWindowOwnerName"] as? String ?? "").contains("Florentin") && (($0["kCGWindowBounds"] as! [String: Any])["Height"] as! Double) > 60 }.count
print(n)
S
swiftc -o /tmp/win /tmp/win.swift; swiftc -o /tmp/mouse ci/mouse.swift
stop() { pkill -x FlorentinPlanes; sleep 1; }
put() { rm -rf "$APP"; ditto -x -k "$1" /Applications; }
fresh() { stop; rm -rf ~/Library/LaunchAgents/$ID.plist ~/Library/"Application Support/Florentin Planes"; defaults delete $ID 2>/dev/null; }
# имя, что ждём (табло на экране: 1/0)
check() {
  sleep 3; n=$(/tmp/win); p=$(pgrep -x FlorentinPlanes | wc -l | tr -d ' ')
  echo "$1: processes $p, board windows $n (want $2)"; screencapture -x "shots/up-$1.png"
  if [ "$3" = must ] && { [ "$p" != 1 ] || [ "$n" != "$2" ]; }; then echo "  ^ FAILED"; fail=1; fi
}
export FLORENTIN_API=http://127.0.0.1:1
launchctl setenv FLORENTIN_API http://127.0.0.1:1   # сервер недоступен: на экране только то, что показала сама программа
/tmp/mouse move 700 600
for v in 1.1.0 new; do
  z=/tmp/$v.zip; m=; [ $v = new ] && { z=dist/FlorentinPlanes-Mac.zip; m=must; }
  fresh; put /tmp/1.0.0.zip; open "$APP"; check $v-a-old-first-run 1; sleep 12
  stop; put $z; open "$APP"; check $v-b-updated-after-quit 1 $m; sleep 12
  open "$APP"; check $v-c-opened-again 1 $m; sleep 12
  stop; put /tmp/1.0.0.zip; open "$APP"; sleep 3; put $z; open "$APP"; sleep 10; check $v-d-replaced-while-running 1; stop
done
# новая версия меняет саму себя на следующую
put dist/FlorentinPlanes-Mac.zip; open "$APP"; sleep 14; A=$(pgrep -x FlorentinPlanes)
sed -i '' 's/<string>1\.1\.[0-9]*</<string>9.9.9</' "$APP/Contents/Info.plist"; codesign --force --sign - "$APP"
open "$APP"; check self-replaced 1 must; [ "$A" != "$(pgrep -x FlorentinPlanes)" ] && echo "restarted ok" || { echo "NOT restarted"; fail=1; }
# автозапуск молчит
stop; put dist/FlorentinPlanes-Mac.zip; cat ~/Library/LaunchAgents/$ID.plist | grep -A1 Program
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/$ID.plist; check login-silent 0 must; launchctl bootout gui/$(id -u)/$ID; stop
# файл из браузера: что скажет Gatekeeper
xattr -r -w com.apple.quarantine "0081;$(printf %x $(date +%s));Safari;" "$APP"
sw_vers; spctl -a -vv "$APP"; codesign -dv "$APP"; open "$APP" & sleep 8; screencapture -x shots/up-gatekeeper.png; pgrep -x FlorentinPlanes || echo "not running until allowed"
exit $fail
