#!/usr/bin/env bash
set -euo pipefail
[[ "${LAB_RUNNER:-}" == github-hosted && "${GITHUB_REPOSITORY:-}" == kiko-love/OxPin ]]
test "$(uname -m)" = arm64
name=OxPin-0.6.0-macos-arm64
work="$RUNNER_TEMP/stage"
app="$work/OxPin.app"
res="$app/Contents/Resources"
icons="$RUNNER_TEMP/OxPin.iconset"
mkdir -p "$icons" "$res" "$app/Contents/MacOS" dist
for n in 16 32 128 256 512; do
    sips -z "$n" "$n" packaging/OxPin.png --out "$icons/icon_${n}x${n}.png" >/dev/null
    sips -z "$((2*n))" "$((2*n))" packaging/OxPin.png --out "$icons/icon_${n}x${n}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$res/OxPin.icns"
cp LICENSE PRIVACY.md packaging/preview/README.md packaging/preview/THIRD-PARTY-NOTICES.txt dist/source.tar.gz "$res/"
install -m755 target/release/oxpin "$app/Contents/MacOS/OxPin"
cat > "$app/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleDisplayName</key><string>OxPin</string>
<key>CFBundleName</key><string>OxPin</string>
<key>CFBundleExecutable</key><string>OxPin</string>
<key>CFBundleIconFile</key><string>OxPin.icns</string>
<key>CFBundleIdentifier</key><string>io.github.kiko-love.OxPin</string>
<key>CFBundleShortVersionString</key><string>0.6.0</string>
<key>CFBundleVersion</key><string>6002</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
<key>LSMinimumSystemVersion</key><string>15.0</string>
<key>NSScreenCaptureUsageDescription</key><string>OxPin 仅在你触发截图时读取屏幕，用于框选、标注和本地识字。</string>
</dict></plist>
EOF
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --deep --strict --verbose "$app"
ln -s /Applications "$work/Applications"
hdiutil create -volname 'OxPin 0.6.0' -srcfolder "$work" -format UDZO -ov "dist/$name.dmg"
# Disk Arbitration may still hold the newly created image. Retry only a
# transient lock, and require verification before mounting in every case.
for attempt in 1 2 3; do
    if hdiutil verify "dist/$name.dmg" 2>"$RUNNER_TEMP/verify.log"; then break; fi
    cat "$RUNNER_TEMP/verify.log" >&2
    if [[ $attempt == 3 ]] || ! grep -q 'Resource temporarily unavailable' "$RUNNER_TEMP/verify.log"; then exit 1; fi
    sleep "$attempt"
done
(cd dist && shasum -a 256 "$name.dmg" > "$name.dmg.sha256")
mount="$RUNNER_TEMP/volume"
hdiutil attach "dist/$name.dmg" -nobrowse -readonly -mountpoint "$mount"
test ! -e /Applications/OxPin.app
ditto "$mount/OxPin.app" /Applications/OxPin.app
hdiutil detach "$mount"
codesign --verify --deep --strict /Applications/OxPin.app
test "$(plutil -extract CFBundleShortVersionString raw /Applications/OxPin.app/Contents/Info.plist)" = 0.6.0
test "$(plutil -extract CFBundleVersion raw /Applications/OxPin.app/Contents/Info.plist)" = 6002
test "$(lipo -archs /Applications/OxPin.app/Contents/MacOS/OxPin)" = arm64
cmp dist/source.tar.gz /Applications/OxPin.app/Contents/Resources/source.tar.gz
cmp "$app/Contents/MacOS/OxPin" /Applications/OxPin.app/Contents/MacOS/OxPin
OXPIN_METRICS=1 RUST_BACKTRACE=1 /Applications/OxPin.app/Contents/MacOS/OxPin --settings > "$RUNNER_TEMP/oxpin.log" 2>&1 &
pid=$!
trap 'tail -55 "$RUNNER_TEMP/oxpin.log"; if kill -0 "$pid" 2>/dev/null; then kill "$pid"; fi' EXIT
sleep 9
kill -0 "$pid"
swift - "$pid" <<'SWIFT'
import Foundation
import CoreGraphics
let pid = Int(CommandLine.arguments[1])!
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)! as! [[String: Any]]
let owned = windows.filter { ($0[kCGWindowOwnerPID as String] as? Int) == pid && ($0[kCGWindowLayer as String] as? Int) == 0 }
guard owned.contains(where: { item in
    let r = item[kCGWindowBounds as String] as? [String:NSNumber]
    return (r?["Width"]?.intValue ?? 0) >= 720 && (r?["Height"]?.intValue ?? 0) >= 500
}) else { print("No visible OxPin settings window"); exit(1) }
print("Visible OxPin settings window confirmed")
SWIFT
if /usr/sbin/screencapture -x -m "dist/macos-settings.png"; then sips -g pixelWidth dist/macos-settings.png; else echo 'No screen recording access in this guest'; fi
clang -fobjc-arc -fblocks -Icrates/oxpin-native/native packaging/preview/mac-capture.m \
    crates/oxpin-native/native/mac.m -framework AppKit -framework ApplicationServices -framework CoreGraphics \
    -framework ScreenCaptureKit -framework Vision -framework Security -o "$RUNNER_TEMP/oxpin-probe"
"$RUNNER_TEMP/oxpin-probe" "$pid"
clang -fobjc-arc packaging/preview/mac-controls.m packaging/preview/mac-display.m -framework CoreGraphics -framework AppKit -framework QuartzCore -o "$RUNNER_TEMP/harbor"
"$RUNNER_TEMP/harbor" > "$RUNNER_TEMP/button-rect" &
fixture=$!
sleep 2
read -r x y w h < "$RUNNER_TEMP/button-rect"
"$RUNNER_TEMP/oxpin-probe" "$pid" "$x" "$y" "$w" "$h"
kill "$fixture"
# Hot-plug after prewarming OxPin, then remove the display and use F1 again.
"$RUNNER_TEMP/harbor" --retina > "$RUNNER_TEMP/second-rect" &
second=$!
sleep 6
kill -0 "$second"
read -r x y w h < "$RUNNER_TEMP/second-rect"
test "$x" -lt 0
/usr/sbin/screencapture -x -D 2 "dist/macos-retina-source.png"
/usr/sbin/screencapture -x -m "dist/macos-main-source.png"
"$RUNNER_TEMP/oxpin-probe" "$pid" --left
"$RUNNER_TEMP/oxpin-probe" "$pid" --right
"$RUNNER_TEMP/oxpin-probe" "$pid" --retina
"$RUNNER_TEMP/oxpin-probe" "$pid" "$x" "$y" "$w" "$h"
test -s dist/macos-cross-1x.png
test -s dist/macos-cross-2x.png
kill "$second"
wait "$second" || true
sleep 3
/usr/sbin/screencapture -x -m "dist/macos-restored.png"
"$RUNNER_TEMP/oxpin-probe" "$pid"
test -s dist/macos-retina.png
kill -0 "$pid"
echo 'Installed app bundle launched'
