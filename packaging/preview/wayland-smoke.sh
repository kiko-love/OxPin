#!/usr/bin/env bash
# Real wlroots compositor and two independent outputs. No X server or XWayland.
set -euo pipefail
[[ "${LAB_RUNNER:-}" == github-hosted && "${GITHUB_REPOSITORY:-}" == kiko-love/OxPin ]]
unset DISPLAY WAYLAND_DISPLAY SWAYSOCK
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman
export WLR_HEADLESS_OUTPUTS=2 WLR_RENDERER_ALLOW_SOFTWARE=1
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=sway XDG_RUNTIME_DIR="$RUNNER_TEMP/oxpin-wl"
mkdir -pm700 "$XDG_RUNTIME_DIR"
export OXPIN_METRICS=1 RUST_BACKTRACE=1
cat >"$XDG_RUNTIME_DIR/config" <<'EOF'
xwayland disable
default_border none
focus_follows_mouse no
output HEADLESS-1 mode 1280x720 pos 0 0 bg #263459 solid_color
output HEADLESS-2 mode 1440x900 pos 1280 0 bg #388476 solid_color
workspace 1 output HEADLESS-1
workspace 2 output HEADLESS-2
bindsym F1 exec oxpin --capture
bindsym Ctrl+Mod1+r exec oxpin --ocr
EOF
sway -c "$XDG_RUNTIME_DIR/config" >"$RUNNER_TEMP/sway.log" 2>&1 &
wm=$!
trap 'tail -40 "$RUNNER_TEMP/sway.log"; tail -65 "$RUNNER_TEMP/wayland.log" || true; if [[ -n "${app:-}" ]]; then kill "$app" || true; fi; kill "$wm" || true' EXIT
sleep 2
kill -0 "$wm"
export SWAYSOCK=$(find "$XDG_RUNTIME_DIR" -name 'sway-ipc*sock' |head -1)
export WAYLAND_DISPLAY=$(find "$XDG_RUNTIME_DIR" -type s -name 'wayland-*' -printf '%f' |head -1)
swaymsg -t get_outputs -r |jq -c '.[] | {name,rect,focused}'
swaymsg focus output HEADLESS-1 >/dev/null
oxpin --settings >"$RUNNER_TEMP/wayland.log" 2>&1 &
app=$!
sleep 4
kill -0 "$app"
grim -o HEADLESS-1 dist/wayland-settings.png
swaymsg focus output HEADLESS-2 >/dev/null
seat(){ swaymsg seat seat0 cursor "$@" >/dev/null; }
seat set 1370 124
sleep .3
grim -o HEADLESS-2 "$RUNNER_TEMP/wl-original.png"
wtype -k F1
for _ in {1..80}; do
    grep -q 'capture=' "$RUNNER_TEMP/wayland.log" && break
    sleep .1
done
sleep .3
swaymsg -t get_seats -r |jq -c '.[]|{name,capabilities}'
swaymsg -t get_tree -r | jq -c '..|objects|select(.pid?)|{name,rect,focused}'
seat set 1370 124
seat press button1
sleep .1
seat set 1560 280
sleep .15
seat set 1790 404
sleep .1
seat release button1
sleep 1
grim -o HEADLESS-2 dist/wayland-selection.png
wtype -M ctrl -k c -m ctrl
sleep 1
timeout 6s wl-paste --type image/png >"$RUNNER_TEMP/wl-copy.png"
identify "$RUNNER_TEMP/wl-copy.png"
test "$(identify -format '%wx%h' "$RUNNER_TEMP/wl-copy.png")" = '421x281'
convert "$RUNNER_TEMP/wl-original.png" -crop 421x281+90+124 +repage -alpha off -depth 8 "RGB:$RUNNER_TEMP/wl-source.rgb"
convert "$RUNNER_TEMP/wl-copy.png" -alpha off -depth 8 "RGB:$RUNNER_TEMP/wl-clip.rgb"
cmp "$RUNNER_TEMP/wl-source.rgb" "$RUNNER_TEMP/wl-clip.rgb"
grep -q 'w: 1440, h: 900' "$RUNNER_TEMP/wayland.log"
echo "Wayland second-output pixel comparison passed"
