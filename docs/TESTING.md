# 测试与性能测量

## 三端回归

主分支与面向主分支的 PR 在 Windows、macOS、Ubuntu 分别构建。macOS 和 Linux 使用同一批合成的混排表格逐格核对识别结果。Windows 另行验证 ZIP 内的程序、离线模型、源码、使用说明图片及 SHA-256。

需要鼠标、键盘、系统授权框或虚拟显示器的测试在 `preview/desktop-platforms` 的隔离虚拟机运行，勿在个人桌面运行。使用主仓库 [Windows 安装与桌面检查](https://github.com/kiko-love/OxPin/actions/workflows/windows-setup.yml)、[专项回归](https://github.com/kiko-love/OxPin/actions/workflows/preview-regression.yml)和 [macOS、Linux 构建与桌面检查](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml)。平台要求见[安装说明](../packaging/preview/README.md)。

README 中的跨屏原图、控件和表格来自[桌面测试](https://github.com/kiko-love/OxPin/actions/runs/53096494635)，深色标注来自 [Windows 专项测试](https://github.com/kiko-love/OxPin/actions/runs/53096494694)。两次运行均使用 `c5aa45c`。合成内容和虚拟显示器无法覆盖真实照片、所有控件框架或实体多屏硬件。

## Windows 本地检查

以下命令从仓库根目录在 Windows PowerShell 或 PowerShell 7 中运行。开发环境和常规检查见[贡献指南](../CONTRIBUTING.md)。普通 `cargo test` 会跳过需要图形环境、真实桌面或 OCR 语言包的测试。单独运行下列项目，避免测试窗口争用消息泵。

Windows CI 还会解压便携包，核对 SHA-256、程序、模型和对应源码。在 GitHub 托管的 Windows 虚拟机中，CI 从解压目录启动 OxPin，检查消息循环、本地数据库初始化及启动后 5 秒内是否提前退出。这个步骤不触发截图或读取剪贴板。

## 离屏界面与像素

在带 Direct3D 11 的图形会话中运行。测试创建隐藏窗口，使用 OxPin 自身的设置页作为样本。它检查冻结帧、选区内外的颜色，以及未合成标注的裁剪结果。设置 `OXPIN_PREVIEW_DIR` 才会输出预览 PNG。

```powershell
$env:OXPIN_PREVIEW_DIR = Join-Path $PWD 'target\preview'
cargo test --workspace --lib --locked --features offscreen render_offscreen -- --ignored --nocapture
```

要检查识字面板，在安装简体中文 OCR 语言包后运行。以下命令使用合成样本，不读取剪贴板。

```powershell
$env:OXPIN_TEST_OCR = '1'
cargo test --workspace --lib --locked --features offscreen render_offscreen -- --ignored --nocapture
cargo test --workspace --lib --locked windows_recognizes_kit_page -- --ignored --nocapture
Remove-Item Env:OXPIN_TEST_OCR, Env:OXPIN_PREVIEW_DIR
```

## 选区、标注与贴图

下面的测试在隐藏窗口中发送合成事件，检查选区、编辑、撤销和重做、预览和导出像素一致性。贴图命令发送到测试通道，不操作系统剪贴板。可将 `OXPIN_SAMPLE_PNG` 指向一份不含个人信息的合成 PNG 作为编辑背景。

```powershell
cargo test --workspace --lib --locked --all-features editor_interactions -- --ignored --nocapture
cargo test --workspace --lib --locked --all-features hidden_pin_controls -- --ignored --nocapture
```

## 不读取桌面的性能基准

使用 Release 构建逐项运行。OCR 测试需要上方 `render_offscreen` 生成的浅色和深色设置页，以及简体中文 OCR 语言包。

```powershell
$env:OXPIN_PREVIEW_DIR = Join-Path $PWD 'target\preview'
cargo test --locked --release -p oxpin --bin oxpin synthetic_export -- --ignored --nocapture
cargo test --locked --release -p oxpin-capture -p oxpin-system --lib synthetic_ -- --ignored --test-threads=1 --nocapture
cargo test --locked --release -p oxpin-ui --features offscreen --lib synthetic_first_frame -- --ignored --nocapture
cargo test --locked --release -p oxpin-ocr --lib tests:: -- --ignored --test-threads=1 --nocapture
Remove-Item Env:OXPIN_PREVIEW_DIR
```

导出基准在 1080p 和 4K 合成图上叠加七种标注并在内存编码 PNG，分别计时，首次解码后逐像素比对。未写入剪贴板或图片目录。内存 DIB 基准包含 GDI 复制和通道处理，未访问真实桌面。控件基准只测缓存的合成矩形，未调用应用的辅助功能提供者。首帧基准含合成图生成和 GPU 读回，未计入热键、真实桌面取图和屏幕出画。各阶段独立计时，不能相加推算端到端延迟。

## 小字识别回归

在安装简体中文 OCR 语言包、微软雅黑、Segoe UI 和 Consolas 的 Windows 上，以下命令生成 96 张虚构的短文本图片。按测试文本区分调参集和验证集，每组 12 条不同文字，各有四种字号和背景组合。评分忽略空白，保留大小写、数字和标点。字符错误率为累计编辑距离除以参考字符总数。不同字体、系统识别包和渲染方式可能会影响结果。

```powershell
./scripts/New-OcrSamples.ps1
$env:OXPIN_OCR_FIXTURES = (Resolve-Path target/ocr-fixtures).Path
cargo test --release --locked -p oxpin-ocr --lib labeled_text -- --ignored --nocapture
Remove-Item Env:OXPIN_OCR_FIXTURES
```

## 本机混排模型与回归

`./scripts/Build-Portable.ps1` 默认获取固定版本的 [PP-OCRv5_mobile_rec_onnx](https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx/tree/ed152b8b495f84de93cda5709d768548a9127622)（Apache-2.0）并在打包时校验原始权重与字典。使用 `-WithoutOcrModel` 可生成仅依赖 Windows OCR 的包。开发时可用下列命令准备 Release 目录。程序只读取可执行文件旁的 `models/ppocrv5`，不会联网下载。测试专用环境变量仅在测试构建中生效。

```powershell
./scripts/Get-OcrModel.ps1
./scripts/New-MixedSamples.ps1
$env:OXPIN_OCR_MODEL_DIR = (Resolve-Path target/release/models/ppocrv5).Path
$env:OXPIN_OCR_MIXED = (Resolve-Path target/ocr-mixed).Path
cargo test --locked --release -p oxpin-ocr --lib mixed_text -- --ignored --nocapture --test-threads=1
Remove-Item Env:OXPIN_OCR_MIXED
Remove-Item Env:OXPIN_OCR_MODEL_DIR
```

图集含 24 条短句和四组段落，每条均有四种渲染样式。测试逐张输出分组、索引、字号、参考字符数、Windows 基线编辑距离、当前编辑距离、输出行数、是否使用模型及微秒耗时。缺少中文 Windows OCR 时基线记录为 -1。忽略空白计算字符错误率，另测段落行数。每组第一张不计入 P95，首次加载单独记录。另用 `Quick` 在一次性托管虚拟机通过 `Ctrl+Alt+T` 拖选并核对剪贴板。该脚本不在个人桌面执行。

## 控件吸附

只选择你有权测试的窗口。用任务管理器确认目标的进程号，运行时输入。测试查询可见窗口的控件类型和几何边界，不移动光标，也不读取控件文字。

```powershell
$env:OXPIN_PROBE_PID = Read-Host '输入进程号，多个用逗号分隔'
cargo test --release --locked -p oxpin-system --lib real_window_geometry -- --ignored --nocapture
Remove-Item Env:OXPIN_PROBE_PID
```

`point-first` 记录提前拿到具体候选所需的时间，`point-reference` 核对它是否匹配独立参考查询。`first-request` 包含首次收集完整边界的开销。`median` 和 `p95` 是已确定窗口后的按点查询时间。以另一次 UIA 查询的控件中心作参考，`leaf` 表示默认首选命中数，`exact` 表示候选中能找到对应边界的次数。两次查询依赖同一辅助功能提供者，无法反映未暴露的控件或用户实际意图。

## v0.5.0 的验证范围

[Windows 桌面验证](https://github.com/kiko-love/OxPin/actions/runs/52954374923)与[回归测试](https://github.com/kiko-love/OxPin/actions/runs/52954374902)使用[集成前的应用源码](https://github.com/kiko-love/OxPin/tree/1a6c26b5199effeece0f1eb26e5bdd693558b1df)。交互脚本保留在验证分支，使用 GitHub 托管的临时 Windows 桌面和虚构数据。验证覆盖浅色和深色界面、截图像素比对、控件吸附、识字、表格、滚动拼接、导出与选区助手。AI 测试分别使用模拟服务和本机运行的 Qwen 模型。

主分支的 Windows CI 在每次构建时验证便携包与启动流程。虚拟机结果只代表该运行环境，不能代替多屏混合缩放、不同显卡和真实应用版本的兼容性测试。

## 隔离桌面对照测试

`bench/desktop-v020` 上的专用工作流只允许在本仓库的 GitHub 托管 Windows 虚拟机中执行。不要在个人桌面运行测试助手。测试生成一份 WinForms 清单、一个仅含虚构文件的资源管理器目录和一个本地网页。Chrome 和资源管理器的控件命中率只对系统暴露的控件计算。原生按钮、输入框和静态标签优先使用 HWND 边界，其余控件继续从 UIA 获取候选。

同机对照使用已校验的官方 Windows 便携包，轮换应用顺序。为避免快捷键冲突，虚拟机中 OxPin 使用 `F9`，PixPin 使用 `Ctrl+1`，Snipaste 使用 `F1`。每款工具独立预热一次。每行 `SAMPLE` 依次记录应用、轮次、操作、可见响应、移入响应、复制响应、总时间、宽、高和不同像素数。所有时间单位均为毫秒。

- 可见响应从最后一个热键按下起算，终点是检测到目标进程的大窗口，且测试区域出现足够多变化的像素并保留蓝色色块。受虚拟机桌面合成和屏幕轮询影响。
- 复制响应从双击的第二次按下开始，直到观察到新的剪贴板序号并读到可解码图片。拖选总时间从热键到读到图片，包括固定的移动、按下和等待时间。取消行的总时间仅代表右键到覆盖层消失。
- 鼠标从 (85, 115) 拖到 (635, 455)，包含终点时应为 551 × 341。测试助手也记录旧版不含终点的 550 × 340 图片，汇总时分别报告尺寸。控件测试以 170 × 80 的按钮为目标。仅比较 RGB，像素差异为 0 表示匹配，−1 表示没有可比结果。
- 同时报告有效样本和失败次数。不能把超时值当作零延迟，也不能将这组结果外推到其他桌面分辨率、物理显卡和显示器。

### 真实应用点击

`Scenes` 使用资源管理器的详细信息视图和三个各自使用临时配置的 Chrome 实例。每个实例轮换第一个截图工具。资源管理器优先定位列标题，缺失时依次采用虚构文件或工具栏按钮，并输出参考类型。网页按钮通过页面像素独立定位。没有提前通过辅助功能查询网页，以便覆盖首次展开无障碍树的情况。

`SCENE` 依次记录目标、工具、序号、等待、参考宽高、实际宽高、差异像素、覆盖层窗口出现时间和总时间。等待时间从发现全屏窗口算起，交替使用 90 和 520 毫秒，之后单击并双击复制。此处的窗口出现时间不检查屏幕像素变化，不能直接与 `SAMPLE` 的可见响应比较。按尺寸、RGB 和失败次数分别检查，工作流成功只表示脚本能运行完成。

对于浏览器首次只返回大面积容器的情况，OxPin 留下同一位置的点击，等待已有的异步查询刷新。对于可能因亚像素坐标向外取整的纯色控件，仅当四边采样颜色一致、待去除的整行或整列均为背景且仍然包含指针时，才校正最内层候选的边缘。手动拖选不使用这种校正。

## 显式主屏测试

**下列三条命令会读取整个主屏。** 先关闭敏感内容。测试只在内存中处理主屏像素。第一条为单次冒烟测试，后两条预热后各测 30 次。隐藏窗口绘制包含 GPU 读回，不含系统热键分发和显示器出画。

```powershell
cargo test --workspace --lib --locked gdi_backend_captures_display -- --ignored
cargo test --workspace --lib --release --locked preview_timings -- --ignored --nocapture
cargo test --workspace --lib --release --features offscreen --locked capture_to_hidden_frame -- --ignored --nocapture
```

## 连续标注

以下测试使用合成背景。预热后测量 120 次更新、绘制和 D3D11 整帧读回，不能直接换算为实际刷新率。

```powershell
cargo test --workspace --lib --release --features offscreen --locked continuous_annotation_frames -- --ignored --nocapture
```

复现报告请写明 Windows 版本、分辨率、缩放比例、显卡、构建模式、样本数和计时起止点。程序支持 `OXPIN_METRICS=1` 输出诊断计时。触发到渲染包含用户设置的截图延迟。分享输出前清理本机路径。
