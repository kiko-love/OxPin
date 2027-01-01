#!/usr/bin/env bash
# The outer X server is a virtual monitor and input device for the compositor.
# OxPin, the GTK fixture and the portal run on the inner Wayland socket only.
set -euo pipefail
[[ ${LAB_RUNNER:-} == github-hosted && ${GITHUB_REPOSITORY:-} == kiko-love/OxPin && ${GITHUB_REF:-} == refs/heads/preview/desktop-platforms ]]
cd "$GITHUB_WORKSPACE"
outer=$DISPLAY
unset WAYLAND_DISPLAY SWAYSOCK
export LIBGL_ALWAYS_SOFTWARE=1 XDG_CURRENT_DESKTOP="$DESKTOP" XDG_SESSION_TYPE=wayland
export OXPIN_METRICS=1 RUST_BACKTRACE=1
log=$RUNNER_TEMP/log
mkdir -p "$HOME/.local/share" "$log" "$HOME/Pictures" "$HOME/.config/xdg-desktop-portal"
shot(){
    if [[ $DESKTOP == KDE ]]; then
        timeout 8s spectacle -b -n -f -o "$PWD/dist/$DESKTOP-$1.png"
    else
        DISPLAY="$outer" import -window root -crop 1280x800+160+109 +repage "dist/$DESKTOP-$1.png"
    fi
}
trap 'shot end || true; tail -n 35 "$log"/* || true' EXIT
openbox >"$log/openbox" 2>&1 &
sleep .5
pipewire >"$log/pipewire" 2>&1 &
if [[ $DESKTOP == GNOME ]]; then
    export GNOME_SHELL_SLOWDOWN_FACTOR=2 MUTTER_DEBUG_DUMMY_MODE_SPECS=1280x800
    gnome-shell --version
    gnome-shell --force-animations --nested --wayland --wayland-display=wayland-lab --no-x11 >"$log/compositor" 2>&1 &
else
    export KWIN_COMPOSE=O2 KDE_FULL_SESSION=true KDE_SESSION_VERSION=5
    printf 'XDG_PICTURES_DIR="$HOME/Pictures"\n' >"$HOME/.config/user-dirs.dirs"
    kwin_wayland --version
    env -u DISPLAY kwin_wayland --virtual --width 1280 --height 800 --no-lockscreen --socket wayland-lab >"$log/compositor" 2>&1 &
fi
wm=$!
for _ in {1..80}; do
    kill -0 "$wm"
    [[ -S $XDG_RUNTIME_DIR/wayland-lab ]] && break
    sleep .2
done
test -S "$XDG_RUNTIME_DIR/wayland-lab"
sleep 6
xwininfo -root -tree | head -30 || true
unset DISPLAY
export WAYLAND_DISPLAY=wayland-lab GDK_BACKEND=wayland QT_QPA_PLATFORM=wayland
printf '[preferred]\ndefault=%s;gtk;\norg.freedesktop.impl.portal.Screenshot=%s\n' "${DESKTOP,,}" "${DESKTOP,,}" >"$HOME/.config/xdg-desktop-portal/portals.conf"
dbus-update-activation-environment WAYLAND_DISPLAY GDK_BACKEND QT_QPA_PLATFORM XDG_CURRENT_DESKTOP XDG_SESSION_TYPE XDG_RUNTIME_DIR
gdbus introspect --session --dest org.freedesktop.portal.Desktop --object-path /org/freedesktop/portal/desktop | grep -F 'interface org.freedesktop.portal.Screenshot'
busctl --user list | grep -E 'impl.portal|gnome.Shell|KWin'
if [[ $DESKTOP == KDE ]]; then
    gdbus introspect --session --dest org.kde.KWin --object-path /Screenshot |grep -E 'screenshot|interface' || true
    gdbus call --session --dest org.kde.KWin --object-path /Effects --method org.kde.kwin.Effects.isEffectLoaded screenshot || true
    xml=$(find /usr/share -name fake-input.xml -print -quit)
    wayland-scanner client-header "$xml" "$RUNNER_TEMP/seat.h"
    wayland-scanner private-code "$xml" "$RUNNER_TEMP/seat.c"
    cc -I"$RUNNER_TEMP" packaging/wayland/seat.c "$RUNNER_TEMP/seat.c" -lwayland-client -o "$RUNNER_TEMP/seat"
    # Register only this VM's input fixture with KService. KWin validates
    # client executable identity and declared interfaces via desktop entries.
    mkdir -p "$HOME/.local/share/applications"
    cat > "$HOME/.local/share/applications/oxpin-test-seat.desktop" <<EOF
[Desktop Entry]
Name=OxPin virtual input fixture
Type=Application
Exec=$RUNNER_TEMP/seat
NoDisplay=true
X-KDE-Wayland-Interfaces=org_kde_kwin_fake_input
EOF
    kbuildsycoca5 --noincremental >"$log/kservice" 2>&1
    exec 3> >("$RUNNER_TEMP/seat" || echo "Seat failed: $?" >&2)
fi
# Use the same 1280x800 test coordinates on both compositors.
xd(){
    if [[ $DESKTOP == GNOME ]]; then DISPLAY="$outer" xdotool "$@"; return; fi
    while (( $# )); do
        case "$1" in
            mousemove) echo "move $(($2-160)) $(($3-109))" >&3; shift 3;;
            mousedown) echo "button 1" >&3; shift 2;;
            mouseup) echo "button 0" >&3; shift 2;;
            click) sleep .25; echo 'button 1' >&3; sleep .1; echo 'button 0' >&3; shift 2;;
            sleep) sleep "$2"; shift 2;;
            key) case "$2" in
                ctrl+c) printf 'key 29 1\nkey 46 1\nkey 46 0\nkey 29 0\n' >&3;;
                Escape) printf 'key 1 1\nkey 1 0\n' >&3;;
                *) return 8;;
            esac; shift 2;;
            *) return 8;;
        esac
    done
}
xd mousemove 700 400
if [[ $DESKTOP == GNOME ]]; then xd key Super_L; sleep 2; fi
WAYLAND_DEBUG=client oxpin --settings > >(grep --line-buffered -E 'set_title.*贴图|wl_pointer.*(motion|button|enter)|^\[oxpin\]|panicked' >"$log/oxpin") 2>&1 &
app=$!
sleep 4
kill -0 "$app"
shot settings
/usr/bin/python3 packaging/preview/controls.py >"$log/fixture" 2>&1 &
fixture=$!
sleep 2
kill -0 "$fixture"
# Dismiss one request, then immediately start another without restarting.
oxpin --capture &
sleep 3
xd key Escape
sleep 6
kill -0 "$app"
if grep -q 'capture=' "$log/oxpin"; then echo 'Unexpected frame on cancel'; exit 4; fi
shot source
grant_screen(){
    oxpin "$1" &
    sleep 3
    shot "$2chooser"
    if [[ $DESKTOP == GNOME ]]; then
        xd key c sleep .5 key Return
    else
        # Plasma 5.27 can include its own dialog. Move it clear of the
        # report (left for the table, right for the boarding pass).
        local l b target=22 title=230
        if [[ $1 == --ocr ]]; then
            target=810
        elif [[ -z $2 ]]; then
            # A left-aligned dialog still obscures the start of a wide
            # label. Keep its shadow below the header during this capture.
            # Breeze casts a faint 44 px shadow even above its title bar.
            title=527
        fi
        read -r l b < <(/usr/bin/python3 packaging/wayland/locate-dialog.py "dist/$DESKTOP-${2}chooser.png")
        xd mousemove $((l+372)) $((b-261)) sleep .3 mousedown 1 sleep .2 mousemove $((372+(l+target)/2)) 280 sleep .3 mousemove $((372+target)) "$title" sleep .3 mouseup 1
        sleep .5
        shot "$2moved"
        read -r l b < <(/usr/bin/python3 packaging/wayland/locate-dialog.py "dist/$DESKTOP-${2}moved.png")
        xd mousemove $((l+324)) $((b-43)) click 1 sleep .3 mousemove $((l+553)) $((b+87)) click 1
    fi
    sleep 3
    shot "$2response"
    if [[ $DESKTOP == KDE ]]; then xd mousemove $((l+379)) $((b+88)) click 1; sleep 2; fi
    for _ in {1..40}; do
        if [[ $(grep -c 'capture=' "$log/oxpin") == "$3" ]]; then return; fi
        sleep .2
    done
    return 1
}
grant_screen --capture '' 1
sleep 2
read -r bx by bw bh tx ty tw th < <(/usr/bin/python3 packaging/wayland/verify-controls.py "dist/$DESKTOP-source.png")
echo "Expected GTK button $bx $by $bw $bh and transparent label $tx $ty $tw $th"
hover_control(){
    local name=$1 x=$2 y=$3 w=$4 h=$5
    # Nested Mutter can retain the previous enter coordinates after
    # the system picker. A middle-button grab delivers absolute motion
    # without opening or committing a left-button selection.
    if [[ $DESKTOP == GNOME ]]; then xd mousedown 2 sleep .12; fi
    xd mousemove $((x+160+w/2-10)) $((y+109+h/2)) sleep .4 mousemove $((x+160+w/2)) $((y+109+h/2)) sleep .6
    if [[ $DESKTOP == GNOME ]]; then xd mouseup 2 sleep .25; fi
    shot "$name"
    grep -E "depth=([3-9]|[1-9][0-9]+) leaf=Some\\(SnapRect \\{ x: $x, y: $y, w: $w, h: $h \\}" "$log/oxpin" | tail -1
}
hover_control controls "$bx" "$by" "$bw" "$bh"
hover_control label "$tx" "$ty" "$tw" "$th"
xd click 1 sleep .7 key ctrl+c
sleep 1
timeout 7s wl-paste --type image/png >"dist/$DESKTOP-label-copy.png"
test "$(identify -format '%wx%h' "dist/$DESKTOP-label-copy.png")" = "${tw}x${th}"
compare_crop(){
    local source
    source=$(find "$HOME" -type f -iname 'Screenshot*.png' -printf '%T@ %p\n' | sort -rn | head -1 | cut -d' ' -f2-)
    test -s "$source"
    convert "$source" -crop "$1" +repage -alpha off -depth 8 "RGB:$RUNNER_TEMP/source.rgb"
    convert "$2" -alpha off -depth 8 "RGB:$RUNNER_TEMP/clip.rgb"
    cmp "$RUNNER_TEMP/source.rgb" "$RUNNER_TEMP/clip.rgb"
}
compare_crop "${tw}x${th}+$tx+$ty" "dist/$DESKTOP-label-copy.png"
# Comparing against the authorized image alone cannot detect a permission
# dialog that was already covering part of the label when it was captured.
convert "dist/$DESKTOP-source.png" -crop "${tw}x${th}+$tx+$ty" +repage -alpha off -depth 8 "RGB:$RUNNER_TEMP/clean.rgb"
cmp "$RUNNER_TEMP/clean.rgb" "$RUNNER_TEMP/clip.rgb"
echo "$DESKTOP native controls matched button and transparent label, label RGB identical before and after authorization"
grant_screen --capture drag- 2
sleep 2
xd mousemove 695 410 sleep .5
# Mutter can keep a fractional enter point until the first grabbed motion.
# Anchor the drag to the actual Wayland event instead of an outer X warp.
read -r x y < <(python3 - "$log/oxpin" <<'PY'
import re,sys
events=re.findall(r'wl_pointer[^ ]*\.(?:motion|enter)\(.*?, ([\d.]+), ([\d.]+)\)',open(sys.argv[1]).read())
assert events, 'no pointer on the overlay'
print(*(int(float(v)+.5) for v in events[-1]))
PY
)
echo "Wayland drag anchor $x $y"
# The report is on the left in Mutter and centered in KWin.
left=$x
end=$((x+420))
if [[ $DESKTOP == GNOME && $x -ge 420 ]]; then
    left=$((x-420))
    end=$left
fi
((left<860 && y<520))
xd mousedown 1 sleep .12 mousemove $((160+(x+end)/2)) $((y+249)) sleep .2 mousemove $((160+end)) $((y+389)) sleep .2 mouseup 1
sleep 1
shot selection
xd key ctrl+c
sleep 1
timeout 7s wl-paste --type image/png >"dist/$DESKTOP-copy.png"
identify "dist/$DESKTOP-copy.png"
test "$(identify -format '%wx%h' "dist/$DESKTOP-copy.png")" = 421x281
compare_crop "421x281+$left+$y" "dist/$DESKTOP-copy.png"
echo "$DESKTOP native Wayland portal and clipboard match all 118301 RGB pixels"
oxpin --pin
sleep 2
grep -q 'set_title.*贴图' "$log/oxpin"
shot pin

# Exercise a second consent cycle and actual local recognition in the app.
# Keep the code at the lower left, independent of fractional pointer enter.
kill "$fixture"
/usr/bin/python3 packaging/wayland/flight.py >"$log/flight" 2>&1 &
sleep 2
shot document
grant_screen --ocr ocr- 3
sleep 1
xd mousemove 850 545 sleep .4 mousedown 1 sleep .15 mousemove 570 680 sleep .2 mousemove 190 841 sleep .2 mouseup 1
sleep 2
for _ in {1..8}; do
    if timeout 3s wl-paste --type text 2>/dev/null |grep -q 285; then
        echo "$DESKTOP screenshot, pin and shortcut OCR passed"
        exit 0
    fi
    sleep .6
done
echo 'No flight number on clipboard'
exit 5
