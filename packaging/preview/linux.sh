#!/usr/bin/env bash
set -euo pipefail
name=OxPin-0.6.0-linux-amd64
pkg="$RUNNER_TEMP/deb"
root="$pkg/usr"
mkdir -p dist "$pkg/DEBIAN" "$root/bin" "$root/share/applications" "$root/share/icons/hicolor/256x256/apps" "$root/share/doc/oxpin"
sdk="$RUNNER_TEMP/reader"
install -Dm644 "$sdk/lib/libonnxruntime.so.1.32.0" "$root/lib/oxpin/libonnxruntime.so"
install -d "$root/share/oxpin/models/ppocrv5"
install -m644 "$sdk/model"/inference.* "$root/share/oxpin/models/ppocrv5/"
install -m644 "$sdk/LICENSE" "$root/share/doc/oxpin/ONNX-LICENSE"
install -m644 "$sdk/ThirdPartyNotices.txt" "$root/share/doc/oxpin/ONNX-ThirdPartyNotices.txt"
install -m755 target/release/oxpin "$root/bin/oxpin"
convert packaging/OxPin.png -resize 256x256 "$root/share/icons/hicolor/256x256/apps/oxpin.png"
cat > "$root/share/applications/io.github.kiko_love.OxPin.desktop" <<'EOF'
[Desktop Entry]
Type=Application
Name=OxPin
Comment=Capture, pin and recognize text (X11 / Wayland)
Comment[zh_CN]=截图、贴图与本地识字（X11 / Wayland）
TryExec=/usr/bin/oxpin
Exec=/usr/bin/oxpin --settings
Icon=oxpin
Terminal=false
Categories=Graphics;Utility;
StartupNotify=false
Actions=Capture;OCR;Pin;

[Desktop Action Capture]
Name=Capture screen
Name[zh_CN]=框选截图
Exec=/usr/bin/oxpin --capture

[Desktop Action OCR]
Name=Extract text
Name[zh_CN]=框选识字
Exec=/usr/bin/oxpin --ocr

[Desktop Action Pin]
Name=Pin clipboard
Name[zh_CN]=贴出剪贴板
Exec=/usr/bin/oxpin --pin
EOF
install -m644 LICENSE "$root/share/doc/oxpin/copyright"
cp PRIVACY.md packaging/preview/README.md packaging/preview/THIRD-PARTY-NOTICES.txt "$root/share/doc/oxpin/"
cp dist/source.tar.gz "$root/share/doc/oxpin/"
cat > "$pkg/DEBIAN/control" <<'EOF'
Package: oxpin
Version: 0.6.0
Architecture: amd64
Section: graphics
Priority: optional
Maintainer: OxPin contributors <57704238+kiko-love@users.noreply.github.com>
Homepage: https://github.com/kiko-love/OxPin
Depends: libc6 (>= 2.39), libstdc++6, libssl3t64, libx11-6, libxrandr2, libportal1, wl-clipboard, xdg-desktop-portal, libatspi2.0-0t64, at-spi2-core, libxcb1, libxext6, libxkbcommon-x11-0, libxkbcommon0, libxtst6, libxfixes3, libfontconfig1, libasound2t64, libpangocairo-1.0-0, libpango-1.0-0, libsecret-1-0, libtesseract5, tesseract-ocr-eng, tesseract-ocr-chi-sim, libvulkan1, fonts-noto-cjk
Recommends: mesa-vulkan-drivers, grim
Description: OxPin for X11 and Wayland on Ubuntu 24.04
 Screenshot and pinning tool with local OCR and annotation.
EOF
dpkg-deb --root-owner-group --build "$pkg" "dist/$name.deb"
test "$(dpkg-deb -f "dist/$name.deb" Version)" = 0.6.0
test "$(dpkg-deb -f "dist/$name.deb" Architecture)" = amd64
(cd dist && sha256sum "$name.deb" > "$name.deb.sha256")
if [[ "${LAB_RUNNER:-}" != github-hosted || "${GITHUB_REPOSITORY:-}" != kiko-love/OxPin ]]; then exit 2; fi
sudo apt-get install --no-install-recommends -y "./dist/$name.deb"
test "$(dpkg-query -W -f='${Version}' oxpin)" = 0.6.0
cmp dist/source.tar.gz /usr/share/doc/oxpin/source.tar.gz
cmp /usr/bin/oxpin target/release/oxpin
cmp "$sdk/lib/libonnxruntime.so.1.32.0" /usr/lib/oxpin/libonnxruntime.so
for part in inference.yml inference.onnx; do cmp "$sdk/model/$part" "/usr/share/oxpin/models/ppocrv5/$part"; done
ldd /usr/bin/oxpin | tee "$RUNNER_TEMP/linked"
if grep -q 'not found' "$RUNNER_TEMP/linked"; then exit 3; fi
dbus-run-session -- xvfb-run -a -s "-screen 0 1440x900x24" bash packaging/preview/x11-smoke.sh
dbus-run-session -- bash packaging/preview/wayland-smoke.sh
sudo apt-get remove -y oxpin
test ! -f /usr/bin/oxpin
test ! -f /usr/lib/oxpin/libonnxruntime.so
test ! -f /usr/share/oxpin/models/ppocrv5/inference.onnx
test ! -f /usr/share/applications/io.github.kiko_love.OxPin.desktop
echo "Verified package installation and removal"
