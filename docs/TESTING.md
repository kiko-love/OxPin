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
