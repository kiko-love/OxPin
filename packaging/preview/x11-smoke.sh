#!/usr/bin/env bash
set -euo pipefail
[[ "${LAB_RUNNER:-}" == github-hosted && "${GITHUB_REPOSITORY:-}" == kiko-love/OxPin ]]
export XDG_SESSION_TYPE=x11
export XDG_RUNTIME_DIR="$RUNNER_TEMP/oxpin-runtime"
mkdir -pm700 "$XDG_RUNTIME_DIR"
export OMP_THREAD_LIMIT=2
openbox > "$RUNNER_TEMP/openbox.log" 2>&1 &
sleep 1
xsetroot -solid '#8cb6d2'
oxpin --settings >"$RUNNER_TEMP/oxpin.log" 2>&1 &
app=$!
trap 'tail -55 "$RUNNER_TEMP/oxpin.log"; if kill -0 "$app" 2>/dev/null; then kill "$app"; fi' EXIT
sleep 7
kill -0 "$app"
import -window root dist/linux-settings.png
xdotool search --onlyvisible --name OxPin getwindowname
xdotool mousemove 60 150 key F1
sleep 2
xdotool mousemove 45 130 mousedown 1 sleep .1 mousemove 245 265 sleep .15 mousemove 465 410 sleep .1 mouseup 1
sleep 2
import -window root dist/linux-selection.png
xdotool key ctrl+c
sleep 2
timeout 6s xclip -selection clipboard -target image/png -out >"$RUNNER_TEMP/capture.png"
identify "$RUNNER_TEMP/capture.png"
test "$(identify -format '%wx%h' "$RUNNER_TEMP/capture.png")" = '421x281'
echo "F1 drag to clipboard passed"
xdotool key F3
sleep 2
import -window root dist/linux-pin.png
kill -0 "$app"
