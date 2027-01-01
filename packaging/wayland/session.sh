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
shot(){ DISPLAY="$outer" import -window root "dist/$DESKTOP-$1.png"; }
trap 'shot end || true; tail -n 35 "$log"/* || true' EXIT
openbox >"$log/openbox" 2>&1 &
sleep .5
pipewire >"$log/pipewire" 2>&1 &
if [[ $DESKTOP == GNOME ]]; then
    export GNOME_SHELL_SLOWDOWN_FACTOR=2 MUTTER_DEBUG_DUMMY_MODE_SPECS=1280x800
    gnome-shell --version
    gnome-shell --force-animations --nested --wayland --wayland-display=wayland-lab --no-x11 >"$log/compositor" 2>&1 &
else
    export KWIN_COMPOSE=Q KDE_FULL_SESSION=true KDE_SESSION_VERSION=5
    printf 'XDG_PICTURES_DIR="$HOME/Pictures"\n' >"$HOME/.config/user-dirs.dirs"
    kwin_wayland --version
    kwin_wayland --x11-display "$DISPLAY" --width 1280 --height 800 --no-lockscreen --socket wayland-lab >"$log/compositor" 2>&1 &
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
    dbus-monitor --session "type='error'" >"$log/errors" 2>&1 &
fi
xd(){ DISPLAY="$outer" xdotool "$@"; }
xd mousemove 700 400
if [[ $DESKTOP == GNOME ]]; then xd key Super_L; sleep 2; fi
oxpin --settings >"$log/oxpin" 2>&1 &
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
xd mousemove 620 410 mousedown 1 sleep .12 mousemove 799 530 sleep .2 mousemove 1040 690 sleep .1 mouseup 1
sleep 1
shot selection
xd key ctrl+c
sleep 1
timeout 7s wl-paste --type image/png >"dist/$DESKTOP-copy.png"
identify "dist/$DESKTOP-copy.png"
test "$(identify -format '%wx%h' "dist/$DESKTOP-copy.png")" = 421x281
echo "$DESKTOP native Wayland capture and clipboard passed"
