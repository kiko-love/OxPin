#!/usr/bin/env bash
set -euo pipefail
[[ "${LAB_RUNNER:-}" == github-hosted && "${GITHUB_REPOSITORY:-}" == kiko-love/OxPin ]]
export XDG_SESSION_TYPE=x11
export OXPIN_METRICS=1
export GTK_MODULES=gail:atk-bridge
export NO_AT_BRIDGE=0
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
xdotool mousemove 60 150
sleep .3
import -window root dist/linux-settings.png
xdotool search --onlyvisible --name OxPin getwindowname
xdotool key F1
sleep 2
xdotool mousemove 45 130 mousedown 1 sleep .1 mousemove 245 265 sleep .15 mousemove 465 410 sleep .1 mouseup 1
sleep 2
import -window root dist/linux-selection.png
xdotool key ctrl+c
sleep 2
timeout 6s xclip -selection clipboard -target image/png -out >"$RUNNER_TEMP/capture.png"
identify "$RUNNER_TEMP/capture.png"
test "$(identify -format '%wx%h' "$RUNNER_TEMP/capture.png")" = '421x281'
convert dist/linux-settings.png -crop 421x281+45+130 +repage -alpha off -depth 8 "RGB:$RUNNER_TEMP/expected.rgb"
convert "$RUNNER_TEMP/capture.png" -alpha off -depth 8 "RGB:$RUNNER_TEMP/clipboard.rgb"
cmp "$RUNNER_TEMP/expected.rgb" "$RUNNER_TEMP/clipboard.rgb"
cp "$RUNNER_TEMP/capture.png" dist/linux-clipboard.png
echo "F1 clipboard matches all 118301 source pixels"
xdotool key F3
sleep 2
import -window root dist/linux-pin.png
kill -0 "$app"
# A second global shortcut must be able to replace the PNG with real OCR text.
convert -size 500x112 xc:white -fill '#1d2530' -font DejaVu-Sans -pointsize 48 -gravity Center -annotate 0 'Flight 285' "$RUNNER_TEMP/flight.png"
display -immutable -title 'Flight fixture' -geometry +70+650 "$RUNNER_TEMP/flight.png" &
sleep 2
fixture=$(xdotool search --onlyvisible --name '^Flight fixture$' | head -1)
geo=$(xdotool getwindowgeometry --shell "$fixture")
x=$(awk -F= '/^X=/{print $2}' <<<"$geo")
y=$(awk -F= '/^Y=/{print $2}' <<<"$geo")
xdotool mousemove $((x+10)) $((y+6)) key ctrl+alt+r
sleep 2
import -window root dist/linux-ocr.png
xdotool mousemove $((x+10)) $((y+6)) mousedown 1 sleep .1 mousemove $((x+270)) $((y+63)) sleep .15 mousemove $((x+490)) $((y+108)) sleep .1 mouseup 1
for i in {1..20}; do
    sleep .5
    if timeout 2s xclip -selection clipboard -target UTF8_STRING -out >"$RUNNER_TEMP/result.txt" 2>/dev/null && grep -q 285 "$RUNNER_TEMP/result.txt"; then
        echo "Ctrl+Alt+R recognized: $(cat "$RUNNER_TEMP/result.txt")"
        kill -0 "$app"
        bash packaging/preview/x11-controls.sh
        bash packaging/preview/x11-table.sh "$app"
        exit 0
    fi
done
import -window root dist/linux-ocr-error.png
echo "No OCR result received by clipboard client"
exit 1
