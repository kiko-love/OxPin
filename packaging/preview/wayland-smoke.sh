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
for_window [title="^Harbor"] floating enable, resize set 704 422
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
proto=$(find "$HOME/.cargo/registry/src" -path '*/wayland-protocols-wlr-*/wlr-protocols/unstable/wlr-virtual-pointer-unstable-v1.xml' -print -quit)
wayland-scanner client-header "$proto" "$RUNNER_TEMP/pointer.h"
wayland-scanner private-code "$proto" "$RUNNER_TEMP/pointer.c"
cc -I"$RUNNER_TEMP" packaging/preview/wayland-pointer.c "$RUNNER_TEMP/pointer.c" -lwayland-client -o "$RUNNER_TEMP/seat"
exec 3> >("$RUNNER_TEMP/seat")
seat(){ echo "$*" >&3; }
wtype -s 100000 &
keyboard=$!
sleep .4
seat set 100 126
swaymsg focus output HEADLESS-1 >/dev/null
oxpin --settings >"$RUNNER_TEMP/wayland.log" 2>&1 &
app=$!
sleep 4
kill -0 "$app"
grim -o HEADLESS-1 dist/wayland-settings.png
swaymsg focus output HEADLESS-2 >/dev/null
GDK_BACKEND=wayland /usr/bin/python3 packaging/preview/controls.py >"$RUNNER_TEMP/wayland-gtk.log" 2>&1 &
fixture=$!
sleep 2
kill -0 "$fixture"
read -r x y w h <"$RUNNER_TEMP/button-rect"
read -r tx ty tw th <"$RUNNER_TEMP/label-rect"
read -r left top < <(swaymsg -t get_tree -r |jq -r --argjson p "$fixture" '.. | objects | select(.pid?==$p) | "\(.rect.x-1280) \(.rect.y)"')
x=$((x+left)); y=$((y+top)); tx=$((tx+left)); ty=$((ty+top))
echo "Wayland GTK button $x $y $w $h"
seat set 1648 295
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
seat set 1648 295
seat press button1
sleep .1
seat set 1850 415
sleep .15
seat set 2068 575
sleep .1
seat release button1
sleep 1
grim -o HEADLESS-2 dist/wayland-selection.png
wtype -M ctrl -k c -m ctrl
sleep 1
timeout 6s wl-paste --type image/png >"$RUNNER_TEMP/wl-copy.png"
identify "$RUNNER_TEMP/wl-copy.png"
test "$(identify -format '%wx%h' "$RUNNER_TEMP/wl-copy.png")" = '421x281'
convert "$RUNNER_TEMP/wl-original.png" -crop 421x281+368+295 +repage -alpha off -depth 8 "RGB:$RUNNER_TEMP/wl-source.rgb"
convert "$RUNNER_TEMP/wl-copy.png" -alpha off -depth 8 "RGB:$RUNNER_TEMP/wl-clip.rgb"
cmp "$RUNNER_TEMP/wl-source.rgb" "$RUNNER_TEMP/wl-clip.rgb"
grep -q 'w: 1440, h: 900' "$RUNNER_TEMP/wayland.log"
echo "Wayland second-output pixel comparison passed"
seat set $((1280+x+w/2)) $((y+h/2))
wtype -k F1
sleep 1
seat set $((1280+x+w/2+3)) $((y+h/2))
sleep .5
grim -o HEADLESS-2 dist/wayland-controls.png
seat press button1
sleep .1
seat release button1
sleep .4
wtype -M ctrl -k c -m ctrl
sleep .6
timeout 6s wl-paste --type image/png >"$RUNNER_TEMP/wl-button.png"
identify "$RUNNER_TEMP/wl-button.png"
test "$(identify -format '%wx%h' "$RUNNER_TEMP/wl-button.png")" = "${w}x${h}"
echo "Wayland GTK button passed"
seat set $((1280+tx-5)) $((ty-4))
wtype -M ctrl -M alt -k r -m alt -m ctrl
sleep 1
seat press button1
sleep .1
seat set $((1280+tx+200)) $((ty+15))
sleep .15
seat set $((1280+tx+tw)) $((ty+th+3))
sleep .1
seat release button1
for _ in {1..18}; do
    sleep .4
    if timeout 2s wl-paste --type text 2>/dev/null |grep -q 285; then
        echo "Wayland shortcut OCR passed"
        break
    fi
done
timeout 3s wl-paste --type text |grep -q 285
kill "$fixture"

# Switch to an output with the same logical size but twice the pixel density.
swaymsg output HEADLESS-1 mode 2560x1440 scale 2
swaymsg focus output HEADLESS-1
seat set 90 124
sleep 1
swaymsg -t get_outputs -r |jq -c '.[] | {name,rect,focused,scale}'
grim -o HEADLESS-1 -s 2 "$RUNNER_TEMP/hidpi-source.png"
wtype -k F1
sleep 1.5
seat set 90 124
seat press button1
sleep .1
seat set 285 290
sleep .15
seat set 510 404
sleep .1
seat release button1
sleep .6
grim -o HEADLESS-1 -s 2 dist/wayland-hidpi.png
wtype -M ctrl -k c -m ctrl
sleep .8
timeout 6s wl-paste --type image/png >"$RUNNER_TEMP/hidpi-copy.png"
identify "$RUNNER_TEMP/hidpi-copy.png"
test "$(identify -format '%wx%h' "$RUNNER_TEMP/hidpi-copy.png")" = '841x561'
convert "$RUNNER_TEMP/hidpi-source.png" -crop 841x561+180+248 +repage -alpha off -depth 8 "RGB:$RUNNER_TEMP/h-source.rgb"
convert "$RUNNER_TEMP/hidpi-copy.png" -alpha off -depth 8 "RGB:$RUNNER_TEMP/h-clip.rgb"
cmp "$RUNNER_TEMP/h-source.rgb" "$RUNNER_TEMP/h-clip.rgb"
echo "Wayland mixed-DPI pixel comparison passed"
oxpin --pin
sleep 1
swaymsg -t get_tree -r |jq -e '..|objects|select(.name?=="OxPin · 贴图")|.rect'
grim -o HEADLESS-1 dist/wayland-pin.png

# Start a fresh session bus with the compositor environment available to the
# portal service, and exercise the portal client without Sway IPC.
kill "$app"
wait "$app" || true
app=''
kill "$keyboard" || true
swaymsg output HEADLESS-2 disable
swaymsg output HEADLESS-1 mode 1280x720 scale 1
sleep .6
mkdir -p "$RUNNER_TEMP/config/xdg-desktop-portal"
printf '[preferred]\ndefault=gtk\norg.freedesktop.impl.portal.Screenshot=wlr\n' >"$RUNNER_TEMP/config/xdg-desktop-portal/portals.conf"
XDG_CONFIG_HOME="$RUNNER_TEMP/config" dbus-run-session -- bash -e -c '
    pipewire >"$RUNNER_TEMP/pipewire.log" 2>&1 &
    pw=$!
    sleep .6
    /usr/libexec/xdg-desktop-portal-wlr -l DEBUG >"$RUNNER_TEMP/wlr.log" 2>&1 &
    backend=$!
    sleep .6
    env -u SWAYSOCK timeout 25s oxpin --capture || true
    kill "$pw" "$backend" || true
' >"$RUNNER_TEMP/portal.log" 2>&1 &
client=$!
# Exercise the user-facing source chooser on the synthetic compositor. Do
# not edit the permission database or grant blanket screenshot permissions.
for _ in {1..55}; do
    if pgrep -x slurp >/dev/null; then
        sleep .3
        seat set 0 0
        sleep .1
        seat press button1
        sleep .1
        seat set 1350 450
        sleep .1
        seat set 2719 899
        sleep .1
        seat release button1
        break
    fi
    sleep .2
done
for _ in {1..100}; do
    if grep -q 'capture=' "$RUNNER_TEMP/portal.log"; then break; fi
    sleep .2
done
grep -Ei 'portal.*(fail|error)|\[oxpin\]|panic' "$RUNNER_TEMP/portal.log" |tail -15 || true
if grep -q 'capture=' "$RUNNER_TEMP/portal.log"; then
    grim -o HEADLESS-1 dist/wayland-portal.png
    wtype -k Escape
    echo "XDG screenshot portal returned a renderable frame"
else
    tail -18 "$RUNNER_TEMP/wlr.log"
    tail -14 "$RUNNER_TEMP/portal.log"
    echo "Portal did not return pixels on this compositor"
    exit 1
fi
wait "$client" || true
