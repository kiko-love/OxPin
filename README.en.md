# ![OxPin selecting a travel poster with OCR, translation and copy controls below the selection](docs/images/hero.png)

<div align="center">

**Screen capture, pinning and offline OCR for Windows, macOS and Linux.**

[![Windows CI](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/kiko-love/OxPin/actions/workflows/ci.yml)
[![macOS and Linux CI](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml/badge.svg?branch=main)](https://github.com/kiko-love/OxPin/actions/workflows/platforms.yml)
[![Rust](https://img.shields.io/badge/Rust-2024-B7410E?style=flat-square)](rust-toolchain.toml)
[![GPUI Kit](https://img.shields.io/badge/GPUI_Kit-1.2.0-52525B?style=flat-square)](https://crates.io/crates/gpui-kit/1.2.0)
[![License](https://img.shields.io/badge/License-AGPL--3.0--or--later-A42E2B?style=flat-square)](LICENSE)

[简体中文](README.md) · English

**[Download and install](#download-and-install)** · [Quick start](#quick-start) · [Selection assistant](#selection-assistant) · [Build from source](#build-from-source) · [Privacy](PRIVACY.md#english)

</div>

## Download and install

The interface is in Simplified Chinese. Capture, annotation, pinning, OCR and table extraction run locally without an account. Translation and smart actions use a model of your choice.

**[OxPin v0.6.0](https://github.com/kiko-love/OxPin/releases/tag/v0.6.0)** · [Changelog](CHANGELOG.md) · [SHA-256 checksums](https://github.com/kiko-love/OxPin/releases/download/v0.6.0/SHA256SUMS.txt)

| Platform | Download | Installation |
| --- | --- | --- |
| Windows x64 | [Installer EXE](https://github.com/kiko-love/OxPin/releases/download/v0.6.0/OxPin-0.6.0-windows-x64-setup.exe) · [SHA-256](https://github.com/kiko-love/OxPin/releases/download/v0.6.0/OxPin-0.6.0-windows-x64-setup.exe.sha256) | Run the installer and open OxPin from Start |
| Windows x64 | [Portable ZIP](https://github.com/kiko-love/OxPin/releases/download/v0.6.0/OxPin-0.6.0-windows-x64.zip) · [SHA-256](https://github.com/kiko-love/OxPin/releases/download/v0.6.0/OxPin-0.6.0-windows-x64.zip.sha256) | Extract the entire ZIP. Keep `models` beside `OxPin.exe` and run it |
| macOS 15+ · Apple Silicon | [DMG](https://github.com/kiko-love/OxPin/releases/download/v0.6.0/OxPin-0.6.0-macos-arm64.dmg) · [SHA-256](https://github.com/kiko-love/OxPin/releases/download/v0.6.0/OxPin-0.6.0-macos-arm64.dmg.sha256) | Drag OxPin to Applications |
| Ubuntu 24.04 · x86-64 | [DEB](https://github.com/kiko-love/OxPin/releases/download/v0.6.0/OxPin-0.6.0-linux-amd64.deb) · [SHA-256](https://github.com/kiko-love/OxPin/releases/download/v0.6.0/OxPin-0.6.0-linux-amd64.deb.sha256) | Use the `apt` command under Linux below |

Save the package and its `.sha256` file in the same folder. Verify the download before installing. Quit OxPin before upgrading.

> [!NOTE]
> Windows binaries are unsigned. The macOS app is ad hoc signed, without Developer ID signing or Apple notarization. Your system may block startup.

<details>
<summary><strong>Windows</strong> · Verification and startup</summary>

Open PowerShell in the download folder. For the portable edition, change the filename on the first line to `OxPin-0.6.0-windows-x64.zip`. A result of `True` confirms a match.

```powershell
$file = '.\OxPin-0.6.0-windows-x64-setup.exe'
$expected = ((Get-Content -LiteralPath "$file.sha256" -Raw) -split '\s+')[0]
(Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -eq $expected
```

- If `VCRUNTIME140.dll` is missing, install the [Microsoft Visual C++ v14 runtime for x64](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist?view=msvc-170).
- If `F1` is in use, OxPin tries alternatives such as `Ctrl+Alt+O`. Check or change the shortcut in 设置 → 截图.
- Right-click the tray icon to quit. Both editions share settings and history, which survive uninstall.

</details>

<details>
<summary><strong>macOS</strong> · Verification, permissions and multiple displays</summary>

```sh
shasum -a 256 -c OxPin-0.6.0-macos-arm64.dmg.sha256
```

In System Settings → Privacy & Security, allow screen recording and restart OxPin when prompted. Control snapping also requires Accessibility access.

For captures spanning displays, the screen under the pointer when you press `F1` determines the output scale. Start on a Retina display to preserve detail.

</details>

<details>
<summary><strong>Linux</strong> · Install the DEB and set up Wayland shortcuts</summary>

```sh
sha256sum -c OxPin-0.6.0-linux-amd64.deb.sha256 &&
  sudo apt install ./OxPin-0.6.0-linux-amd64.deb
oxpin --settings
```

- **X11** supports global shortcuts and cross-display selections. Control snapping uses AT-SPI information exposed by the target application.
- **GNOME / KDE Wayland** — Bind the commands in the table below in your desktop keyboard settings. Grant access through the screenshot portal and select the screen before cropping. Use `xdg-desktop-portal-gnome` with animations enabled on GNOME 46. On Plasma 5.27 with `xdg-desktop-portal-kde`, move the permission dialog clear of the selection before clicking Take and Save.
- **Sway** — Install `grim` to capture the focused output. Bind `F1` with `bindsym F1 exec oxpin --capture`. Other wlroots portal configurations may also require `slurp`.

To uninstall, disable autostart in OxPin, quit the application and run `sudo apt remove oxpin`. See the [desktop notes](packaging/preview/README.md) for additional bindings.

</details>

## Quick start

| Task | Windows | macOS | Linux X11 | Linux Wayland |
| --- | --- | --- | --- | --- |
| Capture | `F1` | `F1` or `fn+F1` | `F1` | `oxpin --capture` |
| Extract text | `Ctrl+Alt+T` | `Control+Option+T` | `Ctrl+Alt+R` | `oxpin --ocr` |
| Copy selection | `Ctrl+C` | `⌘C` | `Ctrl+C` | `Ctrl+C` |
| Pin clipboard | `F3` | `F3` or `fn+F3` | `F3` | `oxpin --pin` |

Hover to preview a region, scroll through controls and windows, then click to select or drag manually. Double-click to copy, press `Enter` to save a PNG, `P` to pin or `Esc` to go back. The OCR shortcut copies text when you release the mouse.

### Control snapping

| macOS · Accessibility | Linux · GNOME Wayland |
| :---: | :---: |
| ![OxPin snapping to the export button in a macOS report window](docs/images/macos-control.png) | ![A GTK export button selected after granting screen access on GNOME](docs/images/gnome-control.png) |

OxPin uses UI Automation and native window information on Windows, Accessibility on macOS and AT-SPI on Linux. Drag manually if a view is obscured, a layout repeats or the app exposes no controls.

### Cross-display capture

Windows, macOS and Linux X11 support selections across displays. On Wayland, the desktop determines which displays are available.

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

Set per-app shortcut exclusions such as `Code.exe=F1,F3; game.exe` in 设置 → 截图. Choose light, dark or system colors under 外观. The combined desktop must fit within 16,384 pixels on each axis and 100 million pixels in total.

![Number, arrow and text annotations in the Windows editor](docs/images/windows-markup.png)

</details>

### Offline OCR

Select the ticket and click 识字 or press `E`. Edit the text on the right, then press `Ctrl+Enter` to copy everything or `Ctrl+C` to copy selected lines. Press `Esc` to return. To read a single QR code or barcode, include the surrounding margin and press `Q`. Links never open automatically.

![Boarding pass and editable text recognized locally by OxPin](docs/images/ocr.png)

- **Windows** includes [PP-OCRv5](https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx) for Chinese and English. Complex layouts may use Windows OCR with the relevant language pack. Choose on-demand, balanced (default) or resident model loading in 设置 → 截图 → 识字加速.
- **macOS** uses Vision.
- **Linux** uses Tesseract. The DEB loads PP-OCRv5 on demand for small ruled tables.

### Scrolling capture and PDF export

These steps apply to Windows. A single Wayland screenshot grant does not support continuous capture.

Before annotating, select the content without floating controls or scrollbars. Press `J` for vertical capture or `Shift+J` for horizontal capture. Scroll manually or use automatic scrolling. Scroll back or adjust the seam if animation or repeated content interrupts stitching.

Choose 完成并导出 or press `O` on a regular selection. Press `1`, `2` or `3` for PNG, JPEG or image-only PDF. Preview JPEG quality changes, or click the PDF preview to add or remove page breaks. Press `Enter` to save.

![Dark export preview showing a chart, JPEG quality and file size](docs/images/export.png)

<sub>Scrolling capture supports one stitch undo and a 224 MiB pixel buffer. Above 96 MiB, save directly to PNG or PDF. Preview exports are separate from regular screenshot history.</sub>

## Selection assistant

### Table extraction

Press `G` or choose 工具 → 识别表格. Hover over a cell to locate its source. Adjust column guides before editing individual cells. Merge or split cells, copy a table or Markdown, or export to Excel. For just a few phrases, press `L` to select text directly on the image.

![The Desktop, Mobile and Web rows of a chart converted to an editable two-column table](docs/images/table.png)

**Linux shortcut OCR** can copy a small ruled table as rows and tab-separated columns. On X11, press `Ctrl+Alt+R`. On Wayland, run `oxpin --ocr`. Drag around the entire grid and paste into a spreadsheet.

![A bilingual table with shipment IDs, destinations and unit prices](docs/images/linux-table.png)

| 项目 Code | 收件地 | 单价 RMB |
| --- | --- | ---: |
| A-00365 | 苏州 K6 | 175.25 |
| B-00443 | 南京 F7 | 285.80 |

<sub>Clipboard output from the Ubuntu package. Check IDs and amounts against the original.</sub>

> [!IMPORTANT]
> Press `D` to review suggested redactions, add missing regions and verify the redacted copy. Capture OCR respects solid redaction. Blur and mosaic can leave text readable. See [Privacy](PRIVACY.md#english).

### In-place translation

After configuring a model, press `F`, choose a language and glossary, and review the request before sending. Hold Space to compare with the original, click a translation to edit it or retranslate selected passages. Copy, export or pin the translated image over the source. Complex textures may show artifacts. Where space or contrast is insufficient, OxPin keeps the original text.

![A local Qwen model translating a quarterly report into Chinese, with editable source and translation pairs](docs/images/translate.png)

### Smart actions

Press `Y` to ask a question, extract code, explain an error or organize tasks. Bind custom prompts to `Ctrl+1` through `Ctrl+9` inside the assistant. Share actions as JSON. Imported actions start as drafts for review.

![Custom shortcuts and suggested actions in the dark selection assistant](docs/images/actions.png)

<details>
<summary>Connect a local model or your preferred service</summary>

1. Open 设置 → 截图 → AI 模型与动作 → 配置模型. Choose a preset or enter an OpenAI-compatible base URL (often ending in `/v1`) and model ID. Claude also supports the native Messages API. Local-only mode restricts addresses to loopback.
2. Use the dedicated key field backed by Windows Credential Manager, macOS Keychain or Linux Secret Service. Save and test the connection. Select models by task and turn off streaming if needed. Translation requires segment-level JSON. Enable vision to attach images.
3. Check the destination, text, history and attachments before sending. Selecting words only limits the text input. An attached original image includes the whole selection. Local proxies can forward data and providers may charge for requests.

</details>

<sub>Screenshots from Windows, macOS and Linux virtual machines use fictional posters, tickets and reports. The translation example uses a locally running Qwen model.</sub>

## Build from source

### macOS and Linux

Install [Rustup](https://rustup.rs/). On macOS, install the Xcode Command Line Tools and a macOS 15 or newer SDK. For Ubuntu 24.04, use the dependency list in the [Linux build steps](.github/workflows/platforms.yml). Only install the dependencies. The scripts that simulate desktop input belong on isolated runners.

```sh
cargo run --release --locked -p oxpin -- --settings
```

A standard Linux source build uses Tesseract. The [DEB package](packaging/preview/README.md) also includes the PP-OCRv5 table model and ONNX Runtime.

### Windows

Install [Rustup](https://rustup.rs/) with the MSVC toolchain, [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with Desktop development with C++ and the Windows SDK, and [CMake](https://cmake.org/download/) on your PATH. Run this in PowerShell 7 at the repository root.

```powershell
# Optional. Skip this step to use Windows OCR alone.
./scripts/Get-OcrModel.ps1
cargo run --release --locked -p oxpin -- --settings
```

Rustup uses the version in [rust-toolchain.toml](rust-toolchain.toml). Run `.\target\release\oxpin.exe` without arguments to start in the system tray. Right-click the tray icon to open settings (设置) or quit (退出).

Run `./scripts/Build-Portable.ps1` to create a Windows x64 ZIP and SHA-256 checksum in `dist`. The ZIP includes the executable, offline OCR model, source and license notices. Pass `-WithoutOcrModel` to use Windows OCR alone.

Saved images go to the OxPin folder in Pictures by default. You can change the location on the 保存 page.

## Development and feedback

[Contributing](CONTRIBUTING.md) · [Architecture](docs/ARCHITECTURE.md) · [Testing](docs/TESTING.md) · [Security](SECURITY.md)

## License and credits

Copyright © 2026 OxPin contributors. Licensed under the [GNU Affero General Public License, version 3 or later](LICENSE). Keep applicable notices and provide corresponding source as required by the license.

OxPin uses [GPUI Kit](https://crates.io/crates/gpui-kit), [Lucide](https://lucide.dev/), [tiny-skia](https://crates.io/crates/tiny-skia) and [rusqlite](https://crates.io/crates/rusqlite). See third-party notices for [Windows](THIRD-PARTY-NOTICES.txt) and [macOS and Linux](packaging/preview/THIRD-PARTY-NOTICES.txt).
