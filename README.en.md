# ![OxPin selecting a travel poster with OCR, translation and copy controls below the selection](docs/images/hero.png)

<div align="center">

**Capture and pin anything on Windows. Copy text, extract a table, or put a translation back where you found it.**

[![Windows CI](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml)
[![Windows x64](https://img.shields.io/badge/Windows-x64-0078D4?style=flat-square)](#build-from-source)
[![Rust](https://img.shields.io/badge/Rust-2024-B7410E?style=flat-square)](rust-toolchain.toml)
[![GPUI Kit](https://img.shields.io/badge/GPUI_Kit-1.2.0-52525B?style=flat-square)](https://crates.io/crates/gpui-kit/1.2.0)
[![License](https://img.shields.io/badge/License-AGPL--3.0--or--later-A42E2B?style=flat-square)](LICENSE)

[简体中文](README.md) · English

**[Windows x64 installer ↓](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64-setup.exe)** · [Portable ZIP](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64.zip) · [Quick start](#quick-start) · [Selection assistant](#selection-assistant) · [Build from source](#build-from-source) · [Privacy](PRIVACY.md)

</div>

## Get OxPin

OxPin runs on Windows x64 with a Simplified Chinese interface. Capture, annotation, pins, OCR and table extraction work offline without an account. Translation and custom actions use a local or remote model of your choice.

**[v0.5.0 release notes](https://github.com/kiko-love/OxPin/releases/tag/v0.5.0)** · [All releases](https://github.com/kiko-love/OxPin/releases)

| Edition | Download | Verify |
| --- | --- | --- |
| **Installer** · Start menu entry and optional desktop shortcut | [Setup.exe (24.3 MiB)](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64-setup.exe) | [SHA-256](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64-setup.exe.sha256) |
| **Portable** · No installation needed | [ZIP (27.6 MiB)](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64.zip) | [SHA-256](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64.zip.sha256) |

Run Setup to install for your account. For the portable edition, extract the full ZIP and keep `models` next to `OxPin.exe`. Launch OxPin and press `F1` to capture. Right-click the tray icon for settings or to quit.

Quit the running version before upgrading or switching editions. Both editions share your settings and history. Uninstalling keeps this data. See [Privacy](PRIVACY.md) for cleanup instructions.

<details>
<summary>Verify the download and troubleshoot startup</summary>

Both downloads are unsigned. Save your download and the `.sha256` file from the same row in one folder. Open PowerShell there. For the portable edition, replace the filename on the first line with `OxPin-0.5.0-windows-x64.zip`. A result of `True` means the checksum matches.

```powershell
$file = '.\OxPin-0.5.0-windows-x64-setup.exe'
$expected = ((Get-Content -LiteralPath "$file.sha256" -Raw) -split '\s+')[0]
(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -eq $expected
```

If Windows reports a missing `VCRUNTIME140.dll`, install the [Microsoft Visual C++ v14 runtime for x64](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170). If another app uses `F1`, OxPin tries alternatives such as `Ctrl+Alt+O`. Find the active shortcut in 设置 → 截图.

</details>

## Quick start

| Task | Default shortcut |
| --- | --- |
| Copy a screenshot | Press `F1`, click a control or drag a rectangle, then double-click the selection or press `Ctrl+C` |
| Save an image | Press `Enter` to save a PNG. OxPin also copies it by default |
| Copy text in one step | Press `Ctrl+Alt+T` and drag over text. Release to recognize and copy |
| Pin a reference | Press `P` or `F3` on a selection. Outside capture, `F3` pins a clipboard image, text or color value |
| Hide or show all pins | `Ctrl+Shift+F3` |
| Go back or exit | `Esc` |

### Select a button, card or window

The blue outline follows the control under the pointer without dimming the screen. Scroll up to expand the selection to a parent and down to narrow it. Drag freely across monitors when a custom control is unavailable. Use `Tab` to switch snapping modes, `R` to restore the last region and `F5` to refresh.

<details>
<summary>Precise selection, annotation and pin shortcuts</summary>

| Task | Controls |
| --- | --- |
| Adjust a region | Drag any of eight handles or hold Space and drag to move. Arrow keys move one physical pixel. Hold `Ctrl` to expand an edge or `Shift` to shrink it. Click the size label to enter dimensions like `1280x720` |
| Sample a color | Hover and press `C` to copy HEX. Press `I` to toggle the color picker |
| Annotate | `T` for text, `Ctrl+Enter` to apply, double-click to edit. `N` numbers items, `A` draws arrows, `B` draws freehand and `M` pixelates. Other tools include a highlighter, blur, magnifier, spotlight and ruler |
| Edit an object | Press `V` to select, then drag or use the arrow keys. `Ctrl+D` duplicates, `[` / `]` change stacking order, `Delete` removes, `Ctrl+Z` undoes and `Ctrl+Y` redoes |
| Adjust a pin | Scroll to zoom, hold `Ctrl` while scrolling to adjust opacity, double-click for a thumbnail. `0` resets size, `L` locks position and `T` enables click-through. Restore pointer access from the tray. Press Space to annotate again and `P` to create a new pin |
| Organize pins | Shift-drag a cropped copy or Ctrl-click multiple pins to move them together. `1`–`9` assign groups, `A` arranges, `U` restores the previous layout and `H` isolates the current pin |
| Work from a pin | `E` copies text, `F` selects words, `G` opens tables, `D` redacts, `R` translates and `Y` opens chat. `Ctrl+C` copies the image, `Ctrl+S` saves it and `Esc` closes the pin |

Set per-app shortcut exclusions such as `Code.exe=F1,F3; game.exe` in 设置 → 截图. Choose light, dark or system colors under 外观. Snapping depends on app accessibility support. The combined desktop must fit within 16,384 pixels on each axis and 100 million pixels in total.

</details>

### Copy details from a ticket

Select the ticket and click 识字 or press `E`. Edit the text on the right, then press `Ctrl+Enter` to copy everything or `Ctrl+C` to copy selected lines. Press `Esc` to return. To read a single QR code or barcode, include the surrounding margin and press `Q`. Links never open automatically.

![Boarding pass and editable text recognized locally by OxPin](docs/images/ocr.png)

The portable ZIP includes [PP-OCRv5](https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx) for Chinese and English. Complex layouts may fall back to Windows OCR with the relevant language pack. Verify column order, amounts and IDs. Choose on-demand, balanced (default) or resident model loading in 设置 → 截图 → 识字加速.

### Save a long page as a multipage PDF

Before annotating, select the content without floating controls or scrollbars. Press `J` for vertical capture or `Shift+J` for horizontal capture. Scroll manually or use automatic scrolling. Scroll back or adjust the seam if animation or repeated content interrupts stitching.

Choose 完成并导出 or press `O` on a regular selection. Press `1`, `2` or `3` for PNG, JPEG or image-only PDF. Preview JPEG quality changes, or click the PDF preview to add or remove page breaks. Press `Enter` to save.

![Dark export preview showing a chart, JPEG quality and file size](docs/images/export.png)

<sub>Scrolling capture supports one stitch undo and a 224 MiB pixel buffer. Above 96 MiB, save directly to PNG or PDF. Preview exports are separate from regular screenshot history.</sub>

## Selection assistant

### Extract data from a report

Press `G` or choose 工具 → 识别表格. Hover over a cell to locate its source. Adjust column guides before editing individual cells. Merge or split cells, copy a table or Markdown, or export to Excel. For just a few phrases, press `L` to select text directly on the image.

![The Desktop, Mobile and Web rows of a chart converted to an editable two-column table](docs/images/table.png)

> [!IMPORTANT]
> Press `D` to review suggested redactions, add missing regions and verify the redacted copy. Capture OCR respects solid redaction. Blur and mosaic can leave text readable. See [Privacy](PRIVACY.md).

### Translate in place

After configuring a model, press `F`, choose a language and glossary, and review the request before sending. Hold Space to compare with the original, click a translation to edit it or retranslate selected passages. Copy, export or pin the translated image over the source. Complex textures may show artifacts. Where space or contrast is insufficient, OxPin keeps the original text.

![A local Qwen model translating a quarterly report into Chinese, with editable source and translation pairs](docs/images/translate.png)

### Save frequent tasks as actions

Press `Y` to ask a question, extract code, explain an error or organize tasks. Bind custom prompts to `Ctrl+1` through `Ctrl+9` inside the assistant. Share actions as JSON. Imported actions start as drafts for review.

![Custom shortcuts and suggested actions in the dark selection assistant](docs/images/actions.png)

<details>
<summary>Connect a local model or your preferred service</summary>

1. Open 设置 → 截图 → AI 模型与动作 → 配置模型. Choose a preset or enter an OpenAI-compatible base URL (often ending in `/v1`) and model ID. Claude also supports the native Messages API. Local-only mode restricts addresses to loopback.
2. Use the dedicated key field backed by Windows Credential Manager. Save and test the connection. Select models by task and turn off streaming if needed. Translation requires segment-level JSON. Enable vision to attach images.
3. Check the destination, text, history and attachments before sending. Selecting words only limits the text input. An attached original image includes the whole selection. Local proxies can forward data and providers may charge for requests. Capture, OCR and table extraction work without AI.

</details>

<sub>Captured from OxPin on Windows virtual machines using a fictional poster, ticket and report. The translation example uses a locally running Qwen model.</sub>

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

[Contributing](CONTRIBUTING.md) · [Architecture](docs/ARCHITECTURE.md) · [Testing](docs/TESTING.md) · [Security](SECURITY.md)

Copyright © 2026 OxPin contributors. Licensed under the [GNU Affero General Public License, version 3 or later](LICENSE). Keep applicable notices and provide corresponding source as required by the license. See [third-party notices](THIRD-PARTY-NOTICES.txt) for dependencies and icons.
