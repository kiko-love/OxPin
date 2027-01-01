#!/usr/bin/env bash
set -euo pipefail
[[ "${LAB_RUNNER:-}" == github-hosted && "${GITHUB_REPOSITORY:-}" == kiko-love/OxPin ]]
# Headless RandR outputs on one X root test toolbar placement across a seam.
xrandr --setmonitor West 720/192x900/240+0+0 none
xrandr --setmonitor East 720/192x900/240+720+0 none
xrandr --listmonitors
/usr/bin/python3 packaging/preview/controls.py >"$RUNNER_TEMP/gtk.log" 2>&1 &
fixture=$!
trap 'cat "$RUNNER_TEMP/gtk.log"; kill "$fixture" || true' EXIT
sleep 2
read -r x y w h <"$RUNNER_TEMP/button-rect"
echo "GTK button $x $y $w $h"
xdotool mousemove $((x+w/2)) $((y+h/2)) key F1
sleep 2
import -window root dist/linux-controls.png
xdotool click 1
sleep .5
xdotool key ctrl+c
sleep 1
timeout 5s xclip -selection clipboard -target image/png -out >"$RUNNER_TEMP/button.png"
identify "$RUNNER_TEMP/button.png"
test "$(identify -format '%wx%h' "$RUNNER_TEMP/button.png")" = "${w}x${h}"
grep -E 'depth=[2-9]|depth=[1-9][0-9]' "$RUNNER_TEMP/oxpin.log"
echo "GTK control geometry passed"
xdotool mousemove 500 240
# An application menu command must reach the running instance.
oxpin --capture
sleep 1
xdotool mousemove 530 200 mousedown 1 sleep .1 mousemove 720 290 sleep .1 mousemove 950 440 mouseup 1
sleep .5
import -window root dist/linux-multiscreen.png
xdotool key ctrl+c
sleep 1
timeout 5s xclip -selection clipboard -target image/png -out >"$RUNNER_TEMP/span.png"
test "$(identify -format '%wx%h' "$RUNNER_TEMP/span.png")" = '421x241'
grep -q 'monitors=2 ' "$RUNNER_TEMP/oxpin.log"
echo "Cross-display selection passed"
