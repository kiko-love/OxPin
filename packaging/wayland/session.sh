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
WAYLAND_DEBUG=client oxpin --settings > >(grep --line-buffered -E 'wl_pointer.*(motion|button|enter)|^\[oxpin\]|panicked' >"$log/oxpin") 2>&1 &
app=$!
sleep 4
kill -0 "$app"
shot settings
/usr/bin/python3 packaging/preview/controls.py >"$log/fixture" 2>&1 &
fixture=$!
sleep 2
kill -0 "$fixture"
shot source
oxpin --capture &
sleep 3
shot chooser
if [[ $DESKTOP == GNOME ]]; then
    xd key c sleep .5 key Return
else
    # Plasma 5.27: disable the cursor and click Take in the system dialog.
    xd mousemove 742 548 click 1 sleep .3 mousemove 971 678 click 1
fi
sleep 3
shot response
if [[ $DESKTOP == KDE ]]; then xd mousemove 797 679 click 1; sleep 2; fi
grep 'capture=' "$log/oxpin"
sleep 2
xd mousemove 600 390 sleep .4 mousemove 610 400 sleep .3 mousemove 620 410 sleep .35
shot hover
xd mousedown 1 sleep .12 mousemove 799 530 sleep .2 mousemove 1040 690 sleep .1 mouseup 1
sleep 1
shot selection
xd key ctrl+c
sleep 1
timeout 7s wl-paste --type image/png >"dist/$DESKTOP-copy.png"
identify "dist/$DESKTOP-copy.png"
test "$(identify -format '%wx%h' "dist/$DESKTOP-copy.png")" = 421x281
echo "$DESKTOP native Wayland capture and clipboard passed"
