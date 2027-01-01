# ![OxPin selecting a travel poster with OCR, translation and copy controls below the selection](docs/images/hero.png)

<div align="center">

**Capture a region, pin a reference, or copy text and tables on Windows, macOS and Linux.**

[![Windows CI](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml)
[![macOS and Linux CI](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml/badge.svg?branch=main)](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml)
[![Rust](https://img.shields.io/badge/Rust-2024-B7410E?style=flat-square)](rust-toolchain.toml)
[![GPUI Kit](https://img.shields.io/badge/GPUI_Kit-1.2.0-52525B?style=flat-square)](https://crates.io/crates/gpui-kit/1.2.0)
[![License](https://img.shields.io/badge/License-AGPL--3.0--or--later-A42E2B?style=flat-square)](LICENSE)

[简体中文](README.md) · English

**[Download and install](#download-and-install)** · [Quick start](#quick-start) · [Selection assistant](#selection-assistant) · [Build from source](#build-from-source) · [Privacy](PRIVACY.md#english)

</div>

## Download and install

The interface is in Simplified Chinese. Capture, annotation, pinning, OCR and table extraction run locally without an account. Translation and smart actions can use a local or remote model of your choice.

**[Stable v0.5.0](https://github.com/kiko-love/OxPin/releases/tag/v0.5.0) is available for Windows x64.** The [v0.6.0 development build](CHANGELOG.md) adds macOS and Linux. You can try all three platforms before the release.

| System | Package | First launch |
| --- | --- | --- |
| Windows x64 | [Installer EXE](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64-setup.exe) · [SHA-256](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64-setup.exe.sha256) | Install for your account. Open OxPin from Start and press `F1` |
| Windows x64 | [Portable ZIP](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64.zip) · [SHA-256](https://github.com/kiko-love/OxPin/releases/download/v0.5.0/OxPin-0.5.0-windows-x64.zip.sha256) | Extract the entire ZIP. Keep `models` beside `OxPin.exe` and run it |
| macOS 15+ · Apple Silicon | [Preview DMG](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml?query=branch%3Apreview%2Fdesktop-platforms) | Drag OxPin to Applications and allow screen recording |
| Ubuntu 24.04 · x86-64 | [Preview DEB](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml?query=branch%3Apreview%2Fdesktop-platforms) | Install with `apt` as shown below. Supports X11, GNOME, KDE and Sway |

**To download a preview**, sign in to GitHub, open the latest successful run from a preview link above and find **Artifacts** at the bottom. Choose `preview-macOS` or `preview-Linux`. The [Windows preview installer](https://github.com/kiko-love/OxPin/actions/workflows/windows-setup.yml?query=branch%3Apreview%2Fdesktop-platforms) is called `Windows-setup`. Extract the outer ZIP before verifying the package. Build artifacts expire. See [Releases](https://github.com/kiko-love/OxPin/releases) for permanent downloads.

> [!NOTE]
> Quit OxPin before switching builds. On Windows, right-click the tray icon to open settings or quit. Previews may share the installation directory, settings and history with an existing installation. Use a separate test account. The Windows installer and portable edition share data, which survives uninstall. See [Privacy](PRIVACY.md#english).

<details>
<summary><strong>macOS</strong> · Verify the DMG, grant access and capture across displays</summary>

```sh
shasum -a 256 -c OxPin-0.6.0-preview-macos-arm64.dmg.sha256
```

Once verified, open the DMG and drag OxPin into Applications. The preview has an ad hoc signature only. It lacks Developer ID signing and Apple notarization, so macOS may block it.

In System Settings → Privacy & Security, allow screen recording and restart OxPin when prompted. Grant Accessibility access if you need native control snapping. On an extended desktop, the display under the pointer when you press `F1` determines the resolution of the entire capture. Start on the Retina display to keep its detail.

</details>

<details>
<summary><strong>Linux</strong> · Install the DEB and set up Wayland shortcuts</summary>

```sh
sha256sum -c OxPin-0.6.0-preview-linux-amd64.deb.sha256 &&
  sudo apt install ./OxPin-0.6.0-preview-linux-amd64.deb
oxpin --settings
```

- **X11** supports global shortcuts and cross-display selections. Control snapping uses AT-SPI information exposed by the target application.
- **GNOME / KDE Wayland** — Bind the commands in the table below in your desktop keyboard settings. Grant access through the screenshot portal and select the screen before cropping. Use `xdg-desktop-portal-gnome` with animations enabled on GNOME 46. On Plasma 5.27 with `xdg-desktop-portal-kde`, move the permission dialog clear of the selection before clicking Take and Save.
- **Sway** — Install `grim` to capture the focused output. Bind `F1` with `bindsym F1 exec oxpin --capture`. Other wlroots portal configurations may also require `slurp`.

To uninstall, disable autostart in OxPin, quit the application and run `sudo apt remove oxpin`. See the [desktop notes](packaging/preview/README.md) for additional bindings.

</details>

<details>
<summary><strong>Windows</strong> · Verify the download and troubleshoot startup</summary>

Both downloads are unsigned. Save your download and the `.sha256` file from the same row in one folder. Open PowerShell there. For the portable edition, replace the filename on the first line with `OxPin-0.5.0-windows-x64.zip`. A result of `True` means the checksum matches.

```powershell
$file = '.\OxPin-0.5.0-windows-x64-setup.exe'
$expected = ((Get-Content -LiteralPath "$file.sha256" -Raw) -split '\s+')[0]
(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -eq $expected
```

If Windows reports a missing `VCRUNTIME140.dll`, install the [Microsoft Visual C++ v14 runtime for x64](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170). If another app uses `F1`, OxPin tries alternatives such as `Ctrl+Alt+O`. Find the active shortcut in 设置 → 截图.

</details>

## Quick start

| Task | Windows | macOS | Linux X11 | Linux Wayland |
| --- | --- | --- | --- | --- |
| Capture | `F1` | `F1` or `fn+F1` | `F1` | `oxpin --capture` |
| Extract text | `Ctrl+Alt+T` | `Control+Option+T` | `Ctrl+Alt+R` | `oxpin --ocr` |
| Copy selection | `Ctrl+C` | `⌘C` | `Ctrl+C` | `Ctrl+C` |
| Pin clipboard | `F3` | `F3` or `fn+F3` | `F3` | `oxpin --pin` |

**After capture**, hover to preview the blue outline. Scroll through controls and their parent windows, then click to select. You can also drag freely. The image stays at its original brightness. Double-click to copy, press `Enter` to save a PNG, `P` to pin or `Esc` to go back. The OCR shortcut copies text as soon as you finish dragging.

### Snap to a button or heading

| macOS · Accessibility | Linux · GNOME Wayland |
| :---: | :---: |
| ![OxPin snapping to the export button in a macOS report window](docs/images/macos-control.png) | ![A GTK export button selected after granting screen access on GNOME](docs/images/gnome-control.png) |

OxPin uses UI Automation and native windows on Windows, Accessibility on macOS and AT-SPI on Linux. On GNOME and KDE, it maps window-relative controls to the screenshot returned by the portal. Drag manually if the layout repeats, the view is obscured or a custom canvas exposes no controls.

### Capture across two displays

Drag across displays on Windows, macOS and Linux X11. This clipboard image spans a Retina display on the left and the main display on the right. Each color comes from a different screen. On Wayland, the desktop determines which outputs are available.

![One capture shows dispatch details on the left display and arrival details on the right](docs/images/macos-cross-display.png)

On Windows, `Ctrl+Shift+F3` toggles all pins. Use `Tab` to switch snapping modes, `R` to restore the last region and `F5` to refresh. The advanced shortcuts below use Windows key names.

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

![Number, arrow and text annotations in the Windows editor](docs/images/windows-markup.png)

</details>

### Copy details from a ticket

Select the ticket and click 识字 or press `E`. Edit the text on the right, then press `Ctrl+Enter` to copy everything or `Ctrl+C` to copy selected lines. Press `Esc` to return. To read a single QR code or barcode, include the surrounding margin and press `Q`. Links never open automatically.

![Boarding pass and editable text recognized locally by OxPin](docs/images/ocr.png)

The Windows installer and portable ZIP include [PP-OCRv5](https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx) for Chinese and English. Complex layouts may fall back to Windows OCR with the relevant language pack. Verify column order, amounts and IDs. Choose on-demand, balanced (default) or resident model loading in 设置 → 截图 → 识字加速. macOS uses Vision. Linux uses Tesseract, and the preview DEB loads PP-OCRv5 on demand for small ruled tables.

### Save a long page as a multipage PDF

These steps were tested on Windows. A single Wayland screenshot grant does not support continuous scrolling capture.

Before annotating, select the content without floating controls or scrollbars. Press `J` for vertical capture or `Shift+J` for horizontal capture. Scroll manually or use automatic scrolling. Scroll back or adjust the seam if animation or repeated content interrupts stitching.

Choose 完成并导出 or press `O` on a regular selection. Press `1`, `2` or `3` for PNG, JPEG or image-only PDF. Preview JPEG quality changes, or click the PDF preview to add or remove page breaks. Press `Enter` to save.

![Dark export preview showing a chart, JPEG quality and file size](docs/images/export.png)

<sub>Scrolling capture supports one stitch undo and a 224 MiB pixel buffer. Above 96 MiB, save directly to PNG or PDF. Preview exports are separate from regular screenshot history.</sub>

## Selection assistant

### Extract data from a report

Press `G` or choose 工具 → 识别表格. Hover over a cell to locate its source. Adjust column guides before editing individual cells. Merge or split cells, copy a table or Markdown, or export to Excel. For just a few phrases, press `L` to select text directly on the image.

![The Desktop, Mobile and Web rows of a chart converted to an editable two-column table](docs/images/table.png)

**Linux shortcut OCR** can copy a small ruled table as rows and tab-separated columns. On X11, press `Ctrl+Alt+R`. On Wayland, run `oxpin --ocr`. Drag around the entire grid and paste into a spreadsheet.

![A bilingual table with shipment IDs, destinations and unit prices](docs/images/linux-table.png)

| 项目 Code | 收件地 | 单价 RMB |
| --- | --- | ---: |
| A-00365 | 苏州 K6 | 175.25 |
| B-00443 | 南京 F7 | 285.80 |

<sub>Clipboard output from the installed Ubuntu build, shown as a table. Check IDs and decimal places against the source before using the data.</sub>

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
2. Use the dedicated key field backed by Windows Credential Manager, macOS Keychain or Linux Secret Service. Save and test the connection. Select models by task and turn off streaming if needed. Translation requires segment-level JSON. Enable vision to attach images.
3. Check the destination, text, history and attachments before sending. Selecting words only limits the text input. An attached original image includes the whole selection. Local proxies can forward data and providers may charge for requests. Capture, OCR and table extraction work without AI.

</details>

<sub>Screenshots from Windows, macOS and Linux virtual machines use fictional posters, tickets and reports. The translation example uses a locally running Qwen model.</sub>

## Build from source

### macOS and Linux

Install [Rustup](https://rustup.rs/). On macOS, install the Xcode Command Line Tools and a macOS 15 or newer SDK. For Ubuntu 24.04, use the dependency list in the [Linux build steps](.github/workflows/platforms.yml). Only install the dependencies. The scripts that simulate desktop input belong on isolated runners.

```sh
cargo run --release --locked -p oxpin -- --settings
```

A standard Linux source build uses Tesseract. The preview DEB also includes the verified PP-OCRv5 table model and ONNX Runtime.

### Windows

Install [Rustup](https://rustup.rs/) with the MSVC toolchain, [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with Desktop development with C++ and the Windows SDK, and [CMake](https://cmake.org/download/) on your PATH. Run this in PowerShell 7 at the repository root.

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

Copyright © 2026 OxPin contributors. Licensed under the [GNU Affero General Public License, version 3 or later](LICENSE). Keep applicable notices and provide corresponding source as required by the license. See third-party notices for [Windows](THIRD-PARTY-NOTICES.txt) and [macOS and Linux](packaging/preview/THIRD-PARTY-NOTICES.txt).
