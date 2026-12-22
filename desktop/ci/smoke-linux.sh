#!/bin/bash
# Проверка на Linux: запуск, показ, раскрытие, перетаскивание, размер, команды, автозапуск. Нужны Xvfb, openbox, picom, xdotool, imagemagick.
# Использование: ci/smoke-linux.sh путь-к-программе
BIN=$1; mkdir -p shots
export HOME=$(mktemp -d) XDG_RUNTIME_DIR=$(mktemp -d) FLORENTIN_API=http://127.0.0.1:8099
unset WAYLAND_DISPLAY XDG_CONFIG_HOME XDG_CACHE_HOME XDG_SESSION_TYPE
python3 ci/mock.py & MOCK=$!
Xvfb :77 -screen 0 1280x800x24 >/dev/null 2>&1 & X=$!
export DISPLAY=:77; sleep 2
openbox >/dev/null 2>&1 & xsetroot -solid '#4a6a8a' 2>/dev/null
picom --backend xrender >/dev/null 2>&1 & COMP=$!; sleep 1
trap 'kill $P $COMP $X $MOCK 2>/dev/null' EXIT
shot() { import -window root "shots/linux-$1.png"; }
mem() { awk -v n="$1" '/^Private_Dirty|^Pss:/{printf "%s %s %.1f MB  ", n, $1, $2/1024}' /proc/$P/smaps_rollup; echo "cpu $(ps -o time= -p $P)"; }
alive() { kill -0 $P 2>/dev/null || { echo "CRASHED at $1"; cat shots/linux-log.txt; exit 1; }; }
xdotool mousemove 700 600
"$BIN" >shots/linux-log.txt 2>&1 & P=$!
sleep 5; alive start; shot 1-flight; mem shown
xdotool mousemove 200 90; sleep .4; xdotool click 1; sleep 2; alive open; shot 2-open; mem open
xdotool mousedown 1; for i in $(seq 12); do xdotool mousemove $((200+80*i)) $((90+22*i)); sleep .03; done; xdotool mouseup 1; sleep 1; alive drag; shot 3-dragged
for i in 1 2 3; do xdotool click 4; sleep .1; done; sleep 1; shot 4-zoomed
xdotool mousemove 300 700; sleep 13; alive hide; shot 5-hidden; mem hidden
xdotool mousemove 1278 400; sleep 1.5; shot 6-peek; xdotool mousemove 300 700; sleep 13
"$BIN" --style; sleep 2; "$BIN" --last; sleep 2.5; alive command; shot 7-pixel
kill $COMP; sleep .5; "$BIN" --style; "$BIN" --reset; sleep 2; alive nocomp; shot 8-no-transparency; mem end
cat "$HOME/.config/florentin-planes/settings"; cat "$HOME/.config/autostart/florentin-planes.desktop"; ls "$HOME/.cache/florentin-planes/logos"
"$BIN" --quit; sleep 1; if kill -0 $P 2>/dev/null; then echo "did not quit"; exit 1; fi; echo "quit cleanly"; cat shots/linux-log.txt
