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
# галочка Start at login: выключить, включить, потом когда папку нельзя менять
menu() { osascript -e 'tell application "System Events" to tell process "FlorentinPlanes"' -e 'set b to menu bar item 1 of menu bar (count of menu bars)' -e 'click b' -e 'delay 0.5' -e 'click menu item "Start at login" of menu 1 of b' -e 'end tell' 2>&1; sleep 1; }
A=~/Library/LaunchAgents/$ID.plist; ok() { [ -f $A ] && echo "$1: on" || echo "$1: off"; }
open "$APP"; sleep 3; ok start; menu; ok "click 1 (want off)"; menu; ok "click 2 (want on)"; menu; ok "click 3 (want off)"
sudo chown root ~/Library/LaunchAgents; sudo chmod 755 ~/Library/LaunchAgents; sleep 12; menu; ok "locked folder (want off)"; screencapture -x shots/up-locked.png
sudo chown $(id -un) ~/Library/LaunchAgents; stop
# файл из браузера: что скажет Gatekeeper
xattr -r -w com.apple.quarantine "0081;$(printf %x $(date +%s));Safari;" "$APP"
sw_vers; spctl -a -vv "$APP"; codesign -dv "$APP"; open "$APP" & sleep 8; screencapture -x shots/up-gatekeeper.png; pgrep -x FlorentinPlanes || echo "not running until allowed"
# временная копия (App Translocation): галочка в выпущенной и в новой, без программы в «Программах» и с ней
stop; mv "$APP" /tmp/keep.app
for v in 1.1.0 new; do
  z=/tmp/$v.zip; [ $v = new ] && z=dist/FlorentinPlanes-Mac.zip
  for t in absent present; do
    rm -f $A; rm -rf /tmp/dl "$APP"; mkdir /tmp/dl; ditto -x -k $z /tmp/dl; [ $t = present ] && ditto /tmp/keep.app "$APP"
    xattr -r -w com.apple.quarantine "00c1;$(printf %x $(date +%s));Safari;" "/tmp/dl/Florentin Planes.app"
    open "/tmp/dl/Florentin Planes.app"; sleep 13; ps -axo command | grep [F]lorentinPlanes | grep -c AppTranslocation
    menu >/dev/null; ok "$v translocated, Applications $t, after click"; screencapture -x shots/up-transloc-$v-$t.png; grep -o '<string>/[^<]*' $A 2>/dev/null
    [ $v$t = newpresent ] && { [ -f $A ] || fail=1; }; stop
  done
done
exit $fail
