# 测试与性能测量

以下命令从仓库根目录在 Windows PowerShell 或 PowerShell 7 中运行。开发环境和常规检查见[贡献指南](../CONTRIBUTING.md)。普通 `cargo test` 会跳过需要图形环境、真实桌面或 OCR 语言包的测试。单独运行下列项目，避免测试窗口争用消息泵。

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
cargo test --locked --release -p oxpin-ocr --lib -- --ignored --test-threads=1 --nocapture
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

## 控件吸附

只选择你有权测试的窗口。用任务管理器确认目标的进程号，运行时输入。测试查询可见窗口的控件类型和几何边界，不移动光标，也不读取控件文字。

```powershell
$env:OXPIN_PROBE_PID = Read-Host '输入进程号，多个用逗号分隔'
cargo test --release --locked -p oxpin-system --lib real_window_geometry -- --ignored --nocapture
Remove-Item Env:OXPIN_PROBE_PID
```

`first-request` 包含首次收集边界的开销。`median` 和 `p95` 是已确定窗口后的按点查询时间。以另一次 UIA 查询的控件中心作参考，`leaf` 表示默认首选命中数，`exact` 表示候选中能找到对应边界的次数。两次查询依赖同一辅助功能提供者，无法反映未暴露的控件或用户实际意图。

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
