# OxPin 桌面预览版

这些安装包来自 `preview/desktop-platforms` 分支。正式版 v0.5.0 仍仅面向 Windows。预览包优先验证单屏截图、贴图和本机识字，暂时只支持窗口级吸附。请勿把预览包当作正式版分发。

## macOS 15 及以上 · Apple Silicon

1. 在下载目录运行 `shasum -a 256 -c OxPin-0.5.0-preview-macos-arm64.dmg.sha256`。
2. 打开 DMG，将 OxPin 拖到 Applications，从应用程序目录启动。此版本使用本地临时签名，没有 Developer ID 签名或 Apple 公证，系统可能阻止启动。
3. 第一次截图时根据系统提示授予屏幕录制权限，然后重新打开 OxPin。目前捕获主显示器，使用 Vision 在本机识字。
4. 可从菜单栏打开设置。按 `F1` 或 `fn + F1` 框选，按 `⌘C` 复制。若系统占用功能键，可在「设置 → 截图」改键。使用 `Control + Option + T` 直接框选提取文字。
5. 卸载前在设置中关闭开机自启，从菜单栏退出，然后将应用移到废纸篓。

## Ubuntu 24.04 · x86-64 · X11

请先确认 `echo "$XDG_SESSION_TYPE"` 输出 `x11`。本预览版不支持 Wayland 会话。

```sh
sha256sum -c OxPin-0.5.0-preview-linux-amd64.deb.sha256
sudo apt install ./OxPin-0.5.0-preview-linux-amd64.deb
```

从应用菜单打开 OxPin 或运行 `oxpin --settings`。按 `F1` 框选，`Ctrl+C` 复制，`F3` 贴图。用 `Ctrl+Alt+R` 框选后自动识字并复制，Tesseract 的简体中文和英文语言包由安装依赖提供。

关闭设置窗口会将它最小化，可从任务栏恢复。在「系统」页点击「退出」结束应用。卸载前请关闭开机自启，然后执行 `sudo apt remove oxpin`。卸载会保留用户配置和历史。

## 验证范围

两个预览包都附带对应源码与第三方声明。凭据使用系统钥匙串或 Secret Service，联网 AI 功能默认关闭。尚未完成多显示器、复杂控件、长截图和第三方 AI 服务的全场景验证。

在仓库根目录执行 `pwsh ./scripts/Update-Notices.ps1 -DesktopPreview -Check` 可校验预览包的依赖声明。打包和桌面实测使用 [GitHub Actions](https://github.com/kiko-love/OxPin/blob/preview/desktop-platforms/.github/workflows/platforms.yml) 的隔离环境。
