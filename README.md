# ![OxPin · 在旅行手记上圈出山间木屋并用箭头指向它](docs/images/hero.webp)

<div align="center">

**Windows 截图、贴图、标注与本地文字识别**

[![Windows CI](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml)
[![Windows x64](https://img.shields.io/badge/Windows-x64-0078D4?style=flat-square)](#从源码运行)
[![Rust](https://img.shields.io/badge/Rust-2024-B7410E?style=flat-square)](rust-toolchain.toml)
[![GPUI Kit](https://img.shields.io/badge/GPUI_Kit-1.2.0-52525B?style=flat-square)](https://crates.io/crates/gpui-kit/1.2.0)
[![License](https://img.shields.io/badge/License-AGPL--3.0--or--later-A42E2B?style=flat-square)](LICENSE)

简体中文 · [English](README.en.md)

**[下载 Windows x64 便携版 ↓](https://github.com/kiko-love/OxPin/releases/download/v0.2.0/OxPin-0.2.0-windows-x64.zip)** · [v0.2.0 公开测试版](https://github.com/kiko-love/OxPin/releases/tag/v0.2.0) · [快速上手](#快速上手) · [从源码运行](#从源码运行) · [隐私说明](PRIVACY.md) · [参与贡献](CONTRIBUTING.md)

</div>

## 获取 OxPin

OxPin 运行在 Windows x64 上，界面为简体中文。[v0.2.0 便携包](https://github.com/kiko-love/OxPin/releases/download/v0.2.0/OxPin-0.2.0-windows-x64.zip)（27.8 MiB）内置中英文识别模型，无需登录即可下载。此测试版尚未进行 Windows 代码签名，运行前可用 [SHA-256 校验文件](https://github.com/kiko-love/OxPin/releases/download/v0.2.0/OxPin-0.2.0-windows-x64.zip.sha256) 核对下载内容。

完整解压便携包，保留 `OxPin.exe` 旁的 `models` 文件夹。运行 `OxPin.exe` 后，右键系统托盘中的 OxPin 图标可打开设置、查看快捷键或退出。

如果启动时提示缺少 `VCRUNTIME140.dll`，请安装微软提供的 [Visual C++ v14 运行库（x64）](https://learn.microsoft.com/zh-cn/cpp/windows/latest-supported-vc-redist?view=msvc-170) 后重试。

<details>
<summary>如何核对便携包的 SHA-256</summary>

在便携包和校验文件所在的目录打开 PowerShell，运行以下命令。两行输出的哈希值应一致。

```powershell
Get-FileHash .\OxPin-*-windows-x64.zip -Algorithm SHA256
Get-Content .\OxPin-*-windows-x64.zip.sha256
```

</details>

## 测试分支新增功能

这些功能需要从本分支构建，公开下载仍为 v0.2.0。

| 要完成的事 | 操作 |
| --- | --- |
| 截取滚动内容 | 在添加标注前框选滚动区域，按 `J` 纵向截取，按 `Shift+J` 横向截取。避开悬浮按钮和滚动条。 |
| 修正长截图 | 缓慢滚动或点「自动滚动」，反向滚动可退回。遇到不确定的接缝会暂停，向回滚一点再继续，或拖动接缝调节条并用 `−1`、`+1` 微调。 |
| 导出和分页 | 截图时按 `O`，长截图点「完成并导出」。用 `1`、`2`、`3` 切换 PNG、JPEG 和 PDF。在 PDF 预览上单击添加或移除分页线，按 `Enter` 保存到设置中的目录。 |
| 读取二维码或条码 | 框住单个码和周围留白，按 `Q` 查看结果。按 `Ctrl+Enter` 复制。链接不会自动打开。 |
| 按应用暂停热键 | 在「设置 → 截图」填写 `Code.exe=F1,F3; game.exe`，可在前者中让出两个键，在后者中暂停所有已注册的快捷键。 |
| 缩短第一次识字等待 | 在「设置 → 截图 → 识字加速」选择模式。新配置默认「均衡」，启动后用空白样本预热并释放未使用的模型。「常驻」保留模型以便快速识字。「按需」在首次识别时加载。升级会保留之前的开关选择。 |

长截图保留最近一次可撤销的拼接。重复背景、动画、遮挡和过快滚动可能让拼接暂停。关闭面板会结束取帧。长图像素缓存限 224 MiB，超过 96 MiB 时请用 PNG 或 PDF 直接保存。PDF 只包含图像。导出预览独立于常规截图的自动复制和保存记录。

### 选区助手与可选 AI

框选后按 `L` 定位文字，按 `G` 核对表格或保存 XLSX，按 `D` 选择隐私遮盖。悬停表格可在原图中定位单元格。修改列线会按原文重新分列。贴图上按 `F` 选字、`G` 看表格、`D` 遮盖、`R` 翻译或 `Y` 提问。

1. 在「设置 → 截图 → AI 模型与动作」选一个预设，或填写 OpenAI 兼容 API 的根地址（通常包含 `/v1`）和实际模型 ID。Claude 可选原生 Messages 协议。若服务不支持流式响应，请选普通响应。保存后测试连接。
2. 按 `F` 打开原位翻译。可指定语言和术语、选择部分文字重译、点译文修改。用「原图 / 译图」切换，或按住空格临时看原图。悬停译文能定位到图片，焦点在面板时按 `Ctrl+C` 复制译图。也支持长图。底色根据周边像素估计，照片和复杂图案可能留下痕迹。空间或对比度不足时会保留原文。贴回原位会创建独立置顶图片。
3. 按 `Y` 打开智能动作或问答。在助手内用 `Ctrl+1` 至 `Ctrl+9` 选择已绑定的动作。可复制动作 JSON 分享，导入只建立草稿，需自行保存。动作不会执行脚本。
4. 检查请求中的服务地址、文字、历史和附件，确认后才发送。翻译需要模型准确返回逐段 JSON。截图问答发图需要启用视觉能力。服务可能产生费用。见[隐私说明](PRIVACY.md)。

## 快速上手

| 想做什么 | 默认快捷键 |
| --- | --- |
| 截图并复制 | `F1` 后单击控件或拖动框选，双击选区 |
| 直接复制图片里的文字 | `Ctrl+Alt+T` 后框选，松手即识别 |
| 把截图或剪贴板内容贴到桌面 | `F3` |
| 隐藏或显示全部贴图 | `Ctrl+Shift+F3` |
| 退出截图 | `Esc` |

### 只截需要的那张图表

鼠标移到图表上，蓝框会先标出指针下的控件，再补全可切换的父级范围。向上滚动可以扩大到整张卡片或窗口，向下滚动缩小范围，单击确认。遇到无法识别的自绘控件，直接按住左键拖动框选。选区内外都保留原来的亮度。

![访问概览中，蓝色选框只选中左侧的浏览量趋势图，右侧流量来源不在选区内](docs/images/snap.webp)

在多屏桌面上可跨屏框选。`Tab` 切换窗口与控件吸附，`R` 恢复上一次完成截图的范围，`F5` 重新取图。

| 操作 | 方法 |
| --- | --- |
| 微调选区 | 拖动八个手柄缩放，按住空格拖动平移。方向键移动 1 个物理像素，配合 `Ctrl` 扩张对应边，配合 `Shift` 收缩 |
| 输入尺寸 | 单击尺寸标签，输入 `1280x720` 后按回车 |
| 取色 | 悬停时按 `C` 复制 HEX，`I` 切换取色模式。放大镜显示像素和桌面坐标 |
| 放到桌面 | 选区确定后按 `P` 或 `F3`。退出截图后按 `F3` 可将剪贴板图片、文字或 `#RRGGBB` 贴到桌面 |

### 标出需要同事确认的细节

用荧光笔划出待办事项，再用矩形和箭头标出截止时间。工具栏可以调整颜色和线宽。按 `Ctrl+Z` 撤销，双击选区或按 `Ctrl+C` 复制，按 `Enter` 保存 PNG，默认同时复制。

![深色项目看板上用荧光笔划出核对安装包版本号的任务，红框与箭头标出今天 18 点的截止时间](docs/images/markup.webp)

用 `T` 添加文字，`Ctrl+Enter` 确认，双击文字可修改。`N` 连续编号，`A` 画箭头，`B` 画笔，`M` 马赛克。更多工具包含直线、虚线、模糊、局部放大、聚光灯和标尺。按 `V` 选择标注，拖动或用方向键移动。`Ctrl+D` 复制对象，`[` / `]` 调整层级，`Delete` 删除，`Ctrl+Y` 重做。

### 边看参考图边工作

贴图支持拖动贴边、滚轮缩放、`Ctrl+滚轮` 调透明度、双击缩成缩略图。`0` 恢复原始大小，`L` 锁定位置，`T` 开启鼠标穿透，托盘菜单可解除穿透。`1` 到 `9` 设置分组，托盘菜单可按组排列。`Ctrl+Shift+F3` 隐藏或显示全部贴图。

在贴图上按 `E` 识字并复制，`Ctrl+C` 复制图片，`Ctrl+S` 保存，`Esc` 关闭。空格打开贴图继续标注，按 `P` 创建新贴图。测试分支会保留可编辑标注，带纯色遮盖、模糊或马赛克的贴图只保留合成结果。

测试分支还支持按住 `Shift` 拖出裁剪副本，按住 `Ctrl` 单击多选并一起移动，`A` 排列、`U` 恢复排列，`H` 临时只看当前贴图。

### 复制票据里的时间和地点

悬停或选中后按 `E`，也可以点击「提取文字」。在右侧校对识别结果，按 `Ctrl+Enter` 复制全部，或选中其中几行复制。按 `Esc` 返回选区，再按一次退出截图。无需校对时，截图中按 `Ctrl+Shift+C` 直接识别并复制。

![左侧是城市摄影工作坊的电子票，右侧是 Windows OCR 识别出的中英文活动信息，可直接编辑](docs/images/ocr.webp)

按 `Ctrl+Alt+T` 框选即可识字并复制。截图时，OxPin 先应用「纯色遮盖」，再在本机识别选区。便携包使用 [PP-OCRv5](https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx) 识别中英文短句和简单段落，复杂页面回退到 Windows OCR。箭头、马赛克和模糊等效果不参与这一步。分享敏感内容前请用纯色遮盖并核对结果。复制后内容会进入系统剪贴板。详见[本地数据与隐私](PRIVACY.md)。

### 按自己的习惯设置

在托盘菜单打开「设置」，可选择浅色、深色或跟随系统。如果 `F1` 被占用，OxPin 会尝试 `Ctrl+Alt+O` 等备用键。在「截图」页可以查看或更换截图热键、设置延迟。全局识字热键冲突时，仍可点击「提取文字」。

![深色截图设置和浅色系统设置，两种主题下的快捷键、截图延迟与自动复制选项](docs/images/themes.webp)

<sub>演示使用虚构的网页、数据和票据，山景配图由 AI 生成。选框、工具栏、标注和设置页均由 OxPin 离屏渲染，票据文字由 Windows OCR 实际识别。</sub>

> [!NOTE]
> 当前版本面向 Windows x64，界面为简体中文，支持多显示器，桌面总宽和总高各不超过 16,384 像素，总面积不超过一亿像素。控件吸附取决于目标应用提供的辅助功能信息。首次识字需要加载模型，后续识别会复用它。Windows OCR 回退需要相应的系统识别语言包。小字、金额和编号请人工校对。

## 从源码运行

准备 [Rustup](https://rustup.rs/) 的 MSVC 工具链、[Visual Studio C++ 生成工具](https://visualstudio.microsoft.com/visual-cpp-build-tools/)（选择「使用 C++ 的桌面开发」和 Windows SDK）以及 [CMake](https://cmake.org/download/)。在仓库根目录打开 PowerShell 7，确认 `cmake --version` 可用，然后运行：

```powershell
# 可选，下载并校验中英文识别模型，跳过此步将使用 Windows OCR
./scripts/Get-OcrModel.ps1
cargo run --release --locked -p oxpin -- --settings
```

首次构建会下载依赖，Rust 版本由 [rust-toolchain.toml](rust-toolchain.toml) 固定。之后直接运行 `.\target\release\oxpin.exe` 即可驻留托盘。右键托盘图标可打开设置或退出。

在 PowerShell 7 中运行 `./scripts/Build-Portable.ps1`，可在 `dist` 下生成包含程序、离线识别模型、对应源码和许可声明的 Windows x64 ZIP 及 SHA-256 校验文件。解压后运行 `OxPin.exe`，设置和历史仍存放在用户目录。构建时可加 `-WithoutOcrModel` 仅使用 Windows OCR。

默认图片目录为系统「图片」下的 `OxPin` 文件夹，可在「设置 → 保存」中更改。

## 开发与反馈

如需试用尚未发布的改动，登录 GitHub，打开 [Windows CI](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml?query=branch%3Amain) 最近一次成功的 `main` 构建。在 **Artifacts** 中下载 `OxPin-windows-x64`，解压一层即可得到便携包和校验文件。

- [变更记录](CHANGELOG.md) · 当前版本的功能范围
- [贡献指南](CONTRIBUTING.md) · 本地检查、测试和提交变更
- [架构说明](docs/ARCHITECTURE.md) · 截图、吸附、识别和导出流程
- [测试与性能测量](docs/TESTING.md) · 如何复现离屏预览与计时
- [安全报告](SECURITY.md) · 私下报告敏感问题

## 许可与致谢

Copyright © 2026 OxPin contributors. OxPin 采用 [GNU AGPL 第 3 版或任何更高版本](LICENSE)（`AGPL-3.0-or-later`）。分发时请保留适用的版权和许可声明，并按协议提供对应源码。

感谢 [GPUI Kit](https://crates.io/crates/gpui-kit)、[Lucide](https://lucide.dev/)、[tiny-skia](https://crates.io/crates/tiny-skia) 和 [rusqlite](https://crates.io/crates/rusqlite) 等项目。第三方组件保留各自的许可证，见[第三方声明](THIRD-PARTY-NOTICES.txt)。
