# OxPin 0.6.0 桌面预览

预览安装包来自 [preview/desktop-platforms](https://github.com/kiko-love/OxPin/tree/preview/desktop-platforms) 的 GitHub Actions 构建。此分支不发布 Release。预览版可能读写现有设置和历史，建议使用独立测试账户。AI 功能默认关闭。

| 操作 | Windows x64 | macOS Apple Silicon | Linux X11 | Linux Wayland |
| --- | --- | --- | --- | --- |
| 框选 | F1 | F1 或 fn + F1 | F1 | `oxpin --capture` |
| 快捷识字 | Ctrl + Alt + T | Control + Option + T | Ctrl + Alt + R | `oxpin --ocr` |
| 复制选区 | Ctrl + C | ⌘C | Ctrl + C | Ctrl + C |
| 贴出剪贴板 | F3 | F3 或 fn + F3 | F3 | `oxpin --pin` |

移到控件上预览边界，滚轮切换父级，单击选中。可随时直接拖选，Esc 取消。应用未提供控件时，OxPin 会尝试匹配清晰的按钮边缘。复杂画布、阴影和自绘界面可能只提供窗口或手动选区。

## Windows

在下载目录用 `Get-FileHash .\OxPin-0.6.0-preview-windows-x64-setup.exe` 对照同名 SHA-256 文件。安装程序按当前用户安装，使用与正式版相同的目录。不要在保留正式版的账户上并行安装。卸载保留用户数据。

## macOS 15 及以上

```sh
shasum -a 256 -c OxPin-0.6.0-preview-macos-arm64.dmg.sha256
```

打开 DMG，将 OxPin 拖到 Applications 后启动。预览版只有本地临时签名，未使用 Developer ID 签名或 Apple 公证，系统可能阻止打开。

在「系统设置 → 隐私与安全性」允许屏幕录制，按系统提示重新打开应用。如需原生控件层级，可另行授予辅助功能权限。快捷截图以指针所在显示器为准，保持该屏像素密度，一次截一块屏幕。识字使用本机 Vision。

## Ubuntu 24.04 x86-64

```sh
sha256sum -c OxPin-0.6.0-preview-linux-amd64.deb.sha256
sudo apt install ./OxPin-0.6.0-preview-linux-amd64.deb
oxpin --settings
```

- **X11** 使用 RandR 枚举屏幕，可跨屏拖选。控件吸附需要目标应用提供 AT-SPI 可访问性信息。
- **Sway** 安装 `grim`，截取当前焦点输出。在 Sway 配置中添加下方绑定并重新加载配置。OxPin 使用可见窗口的几何信息和窗口内 AT-SPI 坐标匹配控件。
- **其他 Wayland 桌面** 在系统键盘设置中将自定义快捷键绑定到表格中的命令。需安装桌面对应的 XDG Desktop Portal 后端，并根据系统提示选取要共享的屏幕或区域。使用 wlroots 门户时也需安装 `grim` 和 `slurp`。若收到多屏合成图，预览会按比例缩放，导出使用原始像素。窗口位置、置顶及全局快捷键受合成器管理，实际支持取决于桌面环境。

```ini
bindsym F1 exec oxpin --capture
bindsym Ctrl+Mod1+r exec oxpin --ocr
bindsym F3 exec oxpin --pin
```

识字使用 Tesseract，安装依赖包括简体中文、英文和 Wayland 剪贴板工具。卸载前在设置中关闭开机自启并退出，然后执行 `sudo apt remove oxpin`。

## 验证边界

[桌面实测](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml) 使用托管虚拟机和合成内容。macOS 使用单个虚拟显示器，另外测试负坐标、上下排列和 1×、2× 坐标转换。Linux 使用 Xvfb / Openbox 和关闭 XWayland 的 Sway。不同实际显卡、硬件混合缩放、GNOME、KDE、长截图和第三方 AI 服务仍需更多设备验证。

安装包包含对应源码与第三方声明。在仓库根目录执行 `pwsh ./scripts/Update-Notices.ps1 -DesktopPreview -Check` 校验 macOS 和 Linux 的依赖声明。
