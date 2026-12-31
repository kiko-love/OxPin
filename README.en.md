# ![OxPin highlighting a mountain cabin in a travel journal](docs/images/hero.webp)

<div align="center">

**Screen capture, floating pins, annotation and on-device OCR for Windows**

[![Windows CI](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml)
[![Windows x64](https://img.shields.io/badge/Windows-x64-0078D4?style=flat-square)](#build-from-source)
[![Rust](https://img.shields.io/badge/Rust-2024-B7410E?style=flat-square)](rust-toolchain.toml)
[![GPUI Kit](https://img.shields.io/badge/GPUI_Kit-1.2.0-52525B?style=flat-square)](https://crates.io/crates/gpui-kit/1.2.0)
[![License](https://img.shields.io/badge/License-AGPL--3.0--or--later-A42E2B?style=flat-square)](LICENSE)

[简体中文](README.md) · English

**[Download for Windows x64 ↓](https://github.com/kiko-love/OxPin/releases/download/v0.2.0/OxPin-0.2.0-windows-x64.zip)** · [v0.2.0 preview](https://github.com/kiko-love/OxPin/releases/tag/v0.2.0) · [Quick start](#quick-start) · [Build from source](#build-from-source) · [Privacy](PRIVACY.md) · [Contribute](CONTRIBUTING.md)

</div>

## Get OxPin

OxPin runs on Windows x64 with a Simplified Chinese interface. The [v0.2.0 portable ZIP](https://github.com/kiko-love/OxPin/releases/download/v0.2.0/OxPin-0.2.0-windows-x64.zip) (27.8 MiB) includes a Chinese and English OCR model. You can download it without signing in. This preview is unsigned. Check the ZIP against its [SHA-256 checksum](https://github.com/kiko-love/OxPin/releases/download/v0.2.0/OxPin-0.2.0-windows-x64.zip.sha256) before running the app.

Extract the entire portable ZIP and keep the `models` folder beside `OxPin.exe`. Run `OxPin.exe` and right-click its tray icon for settings, active shortcuts or the exit command.

If Windows reports a missing `VCRUNTIME140.dll`, install Microsoft's [Visual C++ v14 Redistributable (x64)](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170) and try again.

<details>
<summary>Check the portable ZIP's SHA-256</summary>

Open PowerShell in the folder containing the ZIP and checksum. The hashes in these two outputs should match.

```powershell
Get-FileHash .\OxPin-*-windows-x64.zip -Algorithm SHA256
Get-Content .\OxPin-*-windows-x64.zip.sha256
```

</details>

## Test branch

Build this branch from source to try the features below. The downloadable ZIP is still v0.2.0.

- Select a viewport before annotating. Press `J` for vertical scrolling or `Shift+J` for horizontal scrolling. Scroll slowly, or start automatic scrolling. Reverse to backtrack. If matching pauses, roll back a little and resume, or drag the seam control and fine-tune by one pixel.
- Press `O` on a selection or finish a scroll to preview PNG, JPEG or image-only PDF. Click the PDF preview to add or remove page breaks. Press Enter to save. The pixel cache is limited to 224 MiB. Above 96 MiB, save directly to PNG or PDF.
- Press `Q` to read one QR code or barcode offline. Use `Ctrl+Enter` to copy the result. Links stay closed.
- Shift-drag on a pin for a cropped copy, Ctrl-click to select several pins, `A` to arrange, `U` to restore and `H` to isolate one pin.
- In capture settings, enter `Code.exe=F1,F3; game.exe` to release F1 and F3 in the first application and all registered shortcuts in the second. New profiles use balanced OCR startup, warming Windows ML with a blank sample and releasing the unused model. Choose on-demand loading to avoid warmup or keep the model resident for faster first use. Existing preferences are preserved.

### Selection assistant

After selecting an area, use `L` for text, `G` for editable tables and XLSX, `D` for privacy review, `F` for in-place translation or `Y` for questions and custom actions. Add your own OpenAI-compatible endpoint or Claude Messages service in capture settings. Choose the actual model ID and enable images only for vision models. Requests require confirmation. Review text, history and images in the preview. Keys use Windows Credential Manager. See [Privacy](PRIVACY.md).

## Quick start

| Task | Default shortcut |
| --- | --- |
| Capture and copy | Press `F1`, click a control or drag a region, then double-click the selection |
| Copy text directly | Press `Ctrl+Alt+T` and drag over the text |
| Pin a selection or clipboard content | `F3` |
| Show or hide all pins | `Ctrl+Shift+F3` |
| Cancel capture | `Esc` |

### Capture a single chart

Hover over a chart. OxPin looks for the control under the pointer first, then fills in its parent regions. Scroll up to expand the selection to a container or the whole window. Scroll down to narrow it, then click to confirm. Drag to select custom-drawn controls that don't expose accessibility information. The preview keeps the original brightness across the screen.

![The selection follows the page views chart, leaving the adjacent traffic sources out](docs/images/snap.webp)

Select across monitors. Drag a handle to resize, hold Space and drag to move, or use arrow keys to nudge by one physical pixel. Hold Ctrl or Shift with an arrow to expand or shrink that edge. Click the size label and type `1280x720`. Use `Tab` to toggle window snapping, `R` to recall a region, `F5` to refresh, `I` for the color picker and `C` to copy a HEX value.

### Point out a deadline

Highlight a task, draw a box around the deadline and add an arrow. Adjust the color and stroke width in the toolbar. Press `Ctrl+Z` to undo. Double-click the selection or press `Ctrl+C` to copy. `Enter` saves a PNG and also copies it by default.

![A highlighted task and a red arrow pointing to a deadline on a dark project board](docs/images/markup.webp)

Use `T` for text, `Ctrl+Enter` to confirm, `N` to number steps and `V` to select annotations. Move them with arrows, duplicate with `Ctrl+D`, change stacking order with `[` and `]` or press `Delete`. The additional tools include a ruler, spotlight and magnification.

### Keep a reference on top

Press `P` or `F3` to pin a selection. Outside capture, `F3` pins an image, text or a hex color from the clipboard. Drag to move, scroll to zoom, Ctrl-scroll for opacity or double-click for a thumbnail. Use `L` to lock, `T` for click-through, and the tray to restore mouse input. Assign groups with `1`–`9` and arrange from the tray. Press `Ctrl+Shift+F3` to toggle all pins.

Press Space to edit a pin and `P` to create a new one. Use `E` to copy recognized text, `Ctrl+C` to copy the image, `Ctrl+S` to save or `Esc` to close.

### Copy event details from a ticket

Press `E` over a control or after selecting a region to review the recognized text. Copy a few lines or press `Ctrl+Enter` to copy everything. Press `Esc` to return to the selection and again to cancel. Use `Ctrl+Shift+C` during capture to skip the review step.

![A workshop ticket beside the editable text recognized by Windows OCR](docs/images/ocr.webp)

Use `Ctrl+Alt+T` to select text and copy it. The portable package runs [PP-OCRv5](https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx) locally for short lines and simple text blocks. Complex layouts fall back to Windows OCR with the installed language packs. During capture, OCR reads the selection with solid redactions applied. Blur, mosaic and other marks leave the underlying text available to OCR. Capture and OCR work offline. Optional AI requests can send text or selected images after confirmation. The system clipboard and synced folders may retain copies. See [Privacy](PRIVACY.md) for storage locations and removal.

### Customize the shortcuts and theme

Open settings (设置) from the tray to select a light, dark or system theme. If `F1` is taken, OxPin tries alternatives such as `Ctrl+Alt+O`. Check the 截图 page for the active shortcut, capture delay and a button to start OCR when its global shortcut is unavailable.

![Capture preferences in dark mode and general settings in light mode](docs/images/themes.webp)

<sub>The example pages, data and ticket are fictional. The landscape is AI-generated. OxPin rendered the selection, annotations, toolbar and settings offscreen. Windows OCR read the ticket.</sub>

> [!NOTE]
> The current build targets Windows x64, uses a Simplified Chinese interface and captures across displays up to 16,384 pixels per axis and 100 million pixels total. The first recognition loads the model for reuse. Windows OCR needs an installed recognition language. Check small text, numbers and icons before sharing.

## Build from source

OxPin targets Windows x64. Install [Rustup](https://rustup.rs/) with the MSVC toolchain, [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with Desktop development with C++ and the Windows SDK, and [CMake](https://cmake.org/download/) on your PATH. Run this in PowerShell 7 at the repository root.

```powershell
# Optional. Skip this step to use Windows OCR alone.
./scripts/Get-OcrModel.ps1
cargo run --release --locked -p oxpin -- --settings
```

Rustup uses the version in [rust-toolchain.toml](rust-toolchain.toml). Run `.\target\release\oxpin.exe` without arguments to start in the system tray. Right-click the tray icon to open settings (设置) or quit (退出).

Run `./scripts/Build-Portable.ps1` in PowerShell 7 to build a ZIP with the executable, offline recognition model, source, license notices and a separate SHA-256 checksum in `dist`. Settings and history remain in your user profile. Pass `-WithoutOcrModel` for a Windows OCR-only package.

Saved images go to the OxPin folder in Pictures by default. You can change the location on the 保存 page.

## Project

To try unreleased changes, sign in to GitHub and open the latest successful `main` run in [Windows CI](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml?query=branch%3Amain). Download `OxPin-windows-x64` under **Artifacts** and extract it to get the portable ZIP and checksum.

[Contributing](CONTRIBUTING.md) · [Architecture](docs/ARCHITECTURE.md) · [Testing](docs/TESTING.md) · [Security](SECURITY.md)

Copyright © 2026 OxPin contributors. Licensed under the [GNU Affero General Public License, version 3 or later](LICENSE). Keep applicable notices and provide corresponding source as required by the license. See [third-party notices](THIRD-PARTY-NOTICES.txt) for dependencies and icons.
