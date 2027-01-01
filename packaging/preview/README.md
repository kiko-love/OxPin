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
- **GNOME Wayland** 需要 `xdg-desktop-portal-gnome`。在系统截图界面选择「屏幕」后按回车，再用 OxPin 框选。GNOME 46 在关闭动画的环境中可能没有返回文件，也可能把取消报告为失败。若系统已将图片放进剪贴板，可以主动执行 `oxpin --pin`。
- **KDE Wayland** 需要 `xdg-desktop-portal-kde`。Plasma 5.27 的全屏模式可能拍到授权窗口。先将窗口移到目标区域以外，关闭「包含鼠标指针」，点击「截取」后再点「保存」。预览只处理系统交回的图像。
- **Wayland 通用** 在系统键盘设置中将自定义快捷键绑定到表格中的命令。使用 wlroots 门户时还需安装 `grim` 和 `slurp`。多屏合成图按比例预览，导出使用原始像素。GNOME 和 KDE 门户未提供完整控件层级，建议手动框选。系统可能在图片目录保留截图，OxPin 不删除这些文件。

```ini
bindsym F1 exec oxpin --capture
bindsym Ctrl+Mod1+r exec oxpin --ocr
bindsym F3 exec oxpin --pin
```

识字使用 Tesseract，安装依赖包括简体中文、英文和 Wayland 剪贴板工具。卸载前在设置中关闭开机自启并退出，然后执行 `sudo apt remove oxpin`。

## 验证边界

[桌面实测](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml) 使用托管虚拟机和合成内容。macOS 测试 1× 主屏、左侧 2× 虚拟副屏和热拔插，另有 8 组几何检查。Linux 测试 Xvfb / Openbox、双输出 Sway、嵌套 GNOME Shell 和 KWin 虚拟输出。GNOME 和 KDE 的用例使用同一轮打包的 DEB，经过各自的桌面门户授权，核对框选结果和系统原图。各系统使用相同的两组中英文混排表格逐格核对，包括前导零、小数点和空格。识字或导出重要数据后，请对照原图复核。实体显示器、不同显卡、其他桌面版本及外部 AI 服务仍需单独验证。

安装包包含对应源码与第三方声明。在仓库根目录执行 `pwsh ./scripts/Update-Notices.ps1 -DesktopPreview -Check` 校验 macOS 和 Linux 的依赖声明。
