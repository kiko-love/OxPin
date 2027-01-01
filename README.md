# ![OxPin · 在旅行海报上选取画面，识字、翻译和复制就在选区下方](docs/images/hero.png)

<div align="center">

**在 Windows、macOS 和 Linux 上截图、贴图，把画面中的文字和表格直接复制出来。**

[![Windows CI](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml)
[![macOS and Linux CI](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml/badge.svg?branch=main)](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml)
[![Rust](https://img.shields.io/badge/Rust-2024-B7410E?style=flat-square)](rust-toolchain.toml)
[![GPUI Kit](https://img.shields.io/badge/GPUI_Kit-1.2.0-52525B?style=flat-square)](https://crates.io/crates/gpui-kit/1.2.0)
[![License](https://img.shields.io/badge/License-AGPL--3.0--or--later-A42E2B?style=flat-square)](LICENSE)

简体中文 · [English](README.en.md)

**[下载与安装](#下载与安装)** · [快速上手](#快速上手) · [选区助手](#选区助手) · [从源码运行](#从源码运行) · [隐私说明](PRIVACY.md)

</div>

## 下载与安装

OxPin 的界面为简体中文。截图、标注、贴图、识字与表格提取都在本机完成，无需账号。翻译和智能动作可按需接入自己的模型。

**[正式版 v0.5.0](https://github.com/kiko-love/OxPin/releases/tag/v0.5.0) 面向 Windows x64。** 三端支持已进入 [v0.6.0 开发版](CHANGELOG.md)，尚未发布。可以先使用下方的预览包体验。

| 系统 | 安装包 | 开始使用 |
| --- | --- | --- |
| Windows x64 | [安装版 EXE](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64-setup.exe) · [SHA-256](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64-setup.exe.sha256) | 按向导为当前用户安装。在开始菜单打开 OxPin，按 `F1` |
| Windows x64 | [便携版 ZIP](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64.zip) · [SHA-256](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64.zip.sha256) | 完整解压，保留 `models` 文件夹，运行 `OxPin.exe` |
| macOS 15+ · Apple Silicon | [预览 DMG](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml?query=branch%3Apreview%2Fdesktop-platforms) | 把 OxPin 拖入「应用程序」，首次使用时允许屏幕录制 |
| Ubuntu 24.04 · x86-64 | [预览 DEB](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml?query=branch%3Apreview%2Fdesktop-platforms) | 使用下面的 `apt` 命令安装。支持 X11、GNOME、KDE 和 Sway |

**下载预览包**　登录 GitHub，打开上方预览链接，在最近一次通过的运行页底部找到 **Artifacts**，下载 `preview-macOS` 或 `preview-Linux`。[Windows 预览安装包](https://github.com/kiko-love/OxPin/actions/workflows/windows-setup.yml?query=branch%3Apreview%2Fdesktop-platforms) 名为 `Windows-setup`。先解压外层 ZIP，再校验里面的安装包。构建产物会过期，长期下载请以 [Releases](https://github.com/kiko-love/OxPin/releases) 为准。

> [!NOTE]
> 切换版本前先退出 OxPin。Windows 右键托盘图标可打开设置或退出。预览版可能共用已有的配置、历史和安装目录，建议用独立测试账户。Windows 安装版和便携版共用数据，卸载时保留用户数据。详见[隐私说明](PRIVACY.md)。

<details>
<summary><strong>macOS</strong> · 校验 DMG、开启权限和跨屏截图</summary>

```sh
shasum -a 256 -c OxPin-0.6.0-preview-macos-arm64.dmg.sha256
```

校验成功后打开 DMG，将 OxPin 拖到「应用程序」。预览版仅有临时签名，未使用 Developer ID 签名或经 Apple 公证，系统可能阻止启动。

在「系统设置 → 隐私与安全性」中允许屏幕录制，按提示重启 OxPin。需要按按钮或标题吸附时，再授予「辅助功能」权限。使用扩展桌面时，按 `F1` 时指针所在屏幕的倍率决定导出分辨率。想保留高分屏细节，请从 Retina 屏触发。

</details>

<details>
<summary><strong>Linux</strong> · 安装 DEB、配置 Wayland 快捷键</summary>

```sh
sha256sum -c OxPin-0.6.0-preview-linux-amd64.deb.sha256 &&
  sudo apt install ./OxPin-0.6.0-preview-linux-amd64.deb
oxpin --settings
```

- **X11** 支持全局热键和跨屏拖选。目标程序需提供 AT-SPI 控件信息才能逐层吸附。
- **GNOME / KDE Wayland** 在系统快捷键设置中绑定下表的命令。按系统提示授权截图，选择「屏幕」再框选。GNOME 46 建议开启动画。Plasma 5.27 可能拍进授权框，先将它移出目标区域，再点「截取」和「保存」。
- **Sway** 安装 `grim` 后可截取焦点所在屏幕。其他使用 wlroots 门户的环境还可能需要 `slurp`。

[桌面门户依赖、Sway 配置和卸载方法](packaging/preview/README.md)

</details>

<details>
<summary><strong>Windows</strong> · 校验下载及处理启动问题</summary>

安装版和便携版均未进行 Windows 代码签名。将下载文件与同一行的 `.sha256` 文件放在同一目录，在该目录打开 PowerShell。便携版请把第一行的文件名改为 `OxPin-0.5.0-windows-x64.zip`。运行结果为 `True` 表示文件校验通过。

```powershell
$file = '.\OxPin-0.5.0-windows-x64-setup.exe'
$expected = ((Get-Content -LiteralPath "$file.sha256" -Raw) -split '\s+')[0]
(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -eq $expected
```

如提示缺少 `VCRUNTIME140.dll`，请安装微软的 [Visual C++ v14 运行库（x64）](https://learn.microsoft.com/zh-cn/cpp/windows/latest-supported-vc-redist?view=msvc-170)。若 `F1` 已被占用，OxPin 会尝试 `Ctrl+Alt+O` 等备用键。可从「设置 → 截图」查看或更换快捷键。

</details>

## 快速上手

| 操作 | Windows | macOS | Linux X11 | Linux Wayland |
| --- | --- | --- | --- | --- |
| 截图 | `F1` | `F1` 或 `fn+F1` | `F1` | `oxpin --capture` |
| 框选识字 | `Ctrl+Alt+T` | `Control+Option+T` | `Ctrl+Alt+R` | `oxpin --ocr` |
| 复制选区 | `Ctrl+C` | `⌘C` | `Ctrl+C` | `Ctrl+C` |
| 贴出剪贴板 | `F3` | `F3` 或 `fn+F3` | `F3` | `oxpin --pin` |

**截图后**，移动鼠标预览蓝框，滚轮逐层切换控件和窗口，单击选中。也可以直接拖选。选区内外保持原图亮度，双击选区复制，按 `Enter` 保存 PNG，按 `P` 贴到桌面，按 `Esc` 返回。识字快捷键则在松开鼠标后直接复制文字。

### 吸附按钮和标题

| macOS · 辅助功能 | Linux · GNOME Wayland |
| :---: | :---: |
| ![macOS 在报表窗口中吸附到导出按钮，显示边界和放大镜](docs/images/macos-control.png) | ![GNOME 授权截图后，OxPin 在 GTK 窗口内选中导出按钮](docs/images/gnome-control.png) |

Windows 使用 UI Automation 和原生窗口信息，macOS 使用辅助功能，Linux 使用 AT-SPI。在 GNOME 和 KDE 上，OxPin 将窗口内的控件位置与系统授权的画面对齐。遇到遮挡、重复布局或没有公开控件的画布时，直接拖选更可靠。

### 从两块屏幕截成一张图

Windows、macOS 和 Linux X11 支持跨屏拖选。下面是从左侧 Retina 副屏拖到右侧主屏后复制出的图片，蓝色与杏色分别来自两块屏幕。Wayland 可选的范围取决于桌面提供的图像。

![一个选区内同时保留副屏的杭州发运信息和主屏的北京到达信息](docs/images/macos-cross-display.png)

在 Windows 上可按 `Ctrl+Shift+F3` 隐藏或显示所有贴图。按 `Tab` 切换吸附方式，`R` 恢复上次范围，`F5` 刷新画面。以下进阶快捷键以 Windows 为例。

<details>
<summary>精确选区、标注和贴图快捷键</summary>

| 操作 | 方法 |
| --- | --- |
| 调整范围 | 拖动八个手柄缩放，按住空格拖动平移。方向键移动 1 个物理像素，配合 `Ctrl` 扩张对应边，配合 `Shift` 收缩。单击尺寸标签可输入 `1280x720` |
| 取色 | 悬停按 `C` 复制 HEX，`I` 切换取色模式。放大镜显示像素和坐标 |
| 标注 | `T` 文字，`Ctrl+Enter` 确认，双击文字修改。`N` 编号，`A` 箭头，`B` 画笔，`M` 马赛克。更多工具提供荧光笔、模糊、局部放大、聚光灯和标尺 |
| 编辑标注 | `V` 选择，拖动或用方向键移动。`Ctrl+D` 复制对象，`[` / `]` 调整层级，`Delete` 删除，`Ctrl+Z` 撤销，`Ctrl+Y` 重做 |
| 操作贴图 | 滚轮缩放，`Ctrl+滚轮` 调透明度，双击缩成缩略图。`0` 恢复大小，`L` 锁定，`T` 穿透鼠标，托盘菜单可解除穿透。空格继续标注，`P` 创建新贴图 |
| 整理参考图 | `Shift` 拖出裁剪副本，`Ctrl` 单击多选后一起移动。`1` 至 `9` 分组，`A` 排列，`U` 恢复排列，`H` 临时独显 |
| 从贴图继续 | `E` 识字复制，`F` 选字，`G` 表格，`D` 遮盖，`R` 翻译，`Y` 提问。`Ctrl+C` 复制图片，`Ctrl+S` 保存，`Esc` 关闭 |

在「设置 → 截图」用 `Code.exe=F1,F3; game.exe` 这样的规则为指定应用让出快捷键。在「外观」切换浅色、深色或跟随系统。控件吸附取决于目标应用提供的辅助功能信息。虚拟桌面总宽和总高各不超过 16,384 像素，总面积不超过一亿像素。

![Windows 深色标注工具栏与编号、箭头和文字标记](docs/images/windows-markup.png)

</details>

### 从票据里复制文字

框选后点「识字」或按 `E`，在右侧校对文字，按 `Ctrl+Enter` 复制全部，或选中几行后按 `Ctrl+C`。按 `Esc` 回到选区。若只需识别单个二维码或条码，保留周围留白并按 `Q`，链接不会自动打开。

![登机牌与 OxPin 的本地识字面板，可以在复制前校对行程](docs/images/ocr.png)

Windows 安装版与便携版内置 [PP-OCRv5](https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx) 中英文识别模型，复杂页面可回退到 Windows OCR，需安装对应语言包。多列文字、金额和编号请核对原图。「设置 → 截图 → 识字加速」提供按需、均衡和常驻三种模式，默认均衡。macOS 使用系统 Vision。Linux 使用 Tesseract，预览 DEB 在识别带网格线的小表格时按需加载 PP-OCRv5。

### 把长网页保存成分页 PDF

以下操作已在 Windows 验证。Wayland 的单次截图授权不提供连续滚动捕获。

标注前框选正文，避开悬浮按钮和滚动条。按 `J` 纵向截取或 `Shift+J` 横向截取。可手动或自动滚动，反向滚动可退回。遇到重复背景或动画导致拼接暂停时，向回滚一点或拖动接缝微调。

点「完成并导出」，普通选区可直接按 `O`。用 `1`、`2`、`3` 选择 PNG、JPEG 或 PDF。JPEG 可对照预览调整质量，图像 PDF 可单击添加或移除分页线，`Enter` 保存。

![深色导出预览中核对图表、JPEG 质量和文件大小](docs/images/export.png)

<sub>长截图保留最近一次可撤销的拼接，像素缓存上限为 224 MiB。超过 96 MiB 时请直接保存 PNG 或 PDF。预览导出不写入常规截图历史。</sub>

## 选区助手

### 从报表截图提取数据

框选报表，按 `G` 或选择「工具 → 识别表格」。悬停单元格对照原图，调整列线后再修订单元格。可合并、拆分、复制为表格或 Markdown，也能直接导出 Excel 文件。只要几段文字时按 `L` 在图中点选。

![把图表中的 Desktop、Mobile 和 Web 三组数据识别为两列并导出 Excel](docs/images/table.png)

**Linux 快捷识字**可以把带网格线的小表格直接复制成多行多列。X11 按 `Ctrl+Alt+R`，Wayland 调用 `oxpin --ocr`，框住整张表格后粘贴到电子表格即可。

![带有中英文混排编号、收件地和单价的原始表格](docs/images/linux-table.png)

| 项目 Code | 收件地 | 单价 RMB |
| --- | --- | ---: |
| A-00365 | 苏州 K6 | 175.25 |
| B-00443 | 南京 F7 | 285.80 |

<sub>上表按 Ubuntu 安装版实际写入剪贴板的制表符和换行符展示。使用前请对照原图核对编号和小数位。</sub>

> [!IMPORTANT]
> 分享前可按 `D` 检查隐私候选，手动补选并核对遮盖副本。截图识字会应用「纯色遮盖」，马赛克和模糊下的文字仍可能被识别。详见[本地数据与隐私](PRIVACY.md)。

### 把译文放回图片

配置模型后按 `F` 打开原位翻译，指定目标语言和术语，核对请求后发送。按住空格看原图，点译文编辑，也可只选几段重译。结果可复制、导出或贴回桌面。复杂纹理可能残留痕迹，空间或对比度不足时会保留原文。

![本机 Qwen 把季度报告译成简体中文，右侧逐段对照原文并编辑](docs/images/translate.png)

### 把常用任务保存成智能动作

按 `Y` 打开截图问答，提取代码、解释报错或整理待办。自定义提示词可以绑定 `Ctrl+1` 至 `Ctrl+9`，在助手中调用。支持用 JSON 分享动作，导入后先生成草稿，保存前可检查内容。

![深色智能动作面板中有整理评审、生成周报等个人动作和内置建议](docs/images/actions.png)

<details>
<summary>接入本地模型或自选服务</summary>

1. 在「设置 → 截图 → AI 模型与动作」点「配置模型」。选择预设或填写 OpenAI 兼容接口的根地址（通常包含 `/v1`）与模型 ID。Claude 可选原生 Messages 协议。仅使用本机服务时可限制为回环地址。
2. 密钥请填入专用栏，由 Windows 凭据管理器、macOS 钥匙串或 Linux Secret Service 保存。保存后测试连接。可按任务选模型，不支持流式输出时选择普通响应。翻译需要模型按段返回 JSON，发送图片需启用视觉能力。
3. 发送前检查服务地址、文字、历史和附件。局部选字只限制文字输入，附加原图会发送整个选区。本机代理也可能转发请求，服务商可能收费。截图、OCR 和表格提取无需配置 AI。

</details>

<sub>以上画面来自 Windows、macOS 和 Linux 虚拟机，使用虚构的海报、票据和报表。翻译示例使用本机 Qwen 模型。</sub>

## 从源码运行

### macOS 和 Linux

先安装 [Rustup](https://rustup.rs/)。macOS 需要 Xcode 命令行工具和 macOS 15 或更新版本的 SDK。Ubuntu 24.04 的开发包和运行依赖见 [Linux 构建步骤](.github/workflows/platforms.yml)，仅需安装依赖，桌面模拟脚本留给隔离虚拟机运行。

```sh
cargo run --release --locked -p oxpin -- --settings
```

Linux 普通源码构建使用 Tesseract。预览 DEB 另含经校验的 PP-OCRv5 表格模型及 ONNX Runtime。详情见[平台说明](packaging/preview/README.md)。

### Windows

准备 [Rustup](https://rustup.rs/) 的 MSVC 工具链、[Visual Studio C++ 生成工具](https://visualstudio.microsoft.com/visual-cpp-build-tools/)（选择「使用 C++ 的桌面开发」和 Windows SDK）以及 [CMake](https://cmake.org/download/)。在仓库根目录打开 PowerShell 7，确认 `cmake --version` 可用，然后运行以下命令。

```powershell
# 可选，下载并校验中英文识别模型，跳过此步将使用 Windows OCR
./scripts/Get-OcrModel.ps1
cargo run --release --locked -p oxpin -- --settings
```

首次构建会下载依赖，Rust 版本由 [rust-toolchain.toml](rust-toolchain.toml) 固定。之后直接运行 `.\target\release\oxpin.exe` 即可驻留托盘。右键托盘图标可打开设置或退出。

在 PowerShell 7 中运行 `./scripts/Build-Portable.ps1`，可在 `dist` 下生成包含程序、离线识别模型、对应源码和许可声明的 Windows x64 ZIP 及 SHA-256 校验文件。解压后运行 `OxPin.exe`，设置和历史仍存放在用户目录。构建时可加 `-WithoutOcrModel` 仅使用 Windows OCR。

默认图片目录为系统「图片」下的 `OxPin` 文件夹，可在「设置 → 保存」中更改。

## 开发与反馈

- [变更记录](CHANGELOG.md) · 当前版本的功能范围
- [贡献指南](CONTRIBUTING.md) · 本地检查、测试和提交变更
- [架构说明](docs/ARCHITECTURE.md) · 截图、吸附、识别和导出流程
- [测试与性能测量](docs/TESTING.md) · 如何复现离屏预览与计时
- [安全报告](SECURITY.md) · 私下报告敏感问题

## 许可与致谢

Copyright © 2026 OxPin contributors. OxPin 采用 [GNU AGPL 第 3 版或任何更高版本](LICENSE)（`AGPL-3.0-or-later`）。分发时请保留适用的版权和许可声明，并按协议提供对应源码。

感谢 [GPUI Kit](https://crates.io/crates/gpui-kit)、[Lucide](https://lucide.dev/)、[tiny-skia](https://crates.io/crates/tiny-skia) 和 [rusqlite](https://crates.io/crates/rusqlite) 等项目。第三方组件保留各自的许可证，见 [Windows 声明](THIRD-PARTY-NOTICES.txt)和 [macOS 与 Linux 声明](packaging/preview/THIRD-PARTY-NOTICES.txt)。
