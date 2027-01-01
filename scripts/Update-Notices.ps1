#Requires -Version 7.0
# Generate after "cargo fetch --locked" with cargo-about 0.9.3.
[CmdletBinding()]
param([switch]$Check, [switch]$DesktopPreview)

$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $tmp = New-TemporaryFile
    try {
        $config = if ($DesktopPreview) { 'packaging/preview/about.toml' } else { 'about.toml' }
        cargo about generate --config $config --workspace --locked --offline --format json --fail -o $tmp.FullName
        if ($LASTEXITCODE) { throw 'cargo-about failed' }
        $report = Get-Content -Raw -LiteralPath $tmp.FullName | ConvertFrom-Json -Depth 100
    } finally {
        Remove-Item -LiteralPath $tmp.FullName
    }
    $packages = @($report.crates.package)
    $covered = @($report.licenses.used_by.crate.id)
    if (!$packages.Count -or ($packages | Where-Object { $_.id -notin $covered })) {
        throw 'One or more packages have no license text'
    }
    $assets = @($packages | Where-Object name -eq 'gpui-kit-assets')
    if ($assets.Count -ne 1) { throw 'Check the icon license for this GPUI Kit version' }
    $iconFile = Join-Path (Split-Path -Parent $assets[0].manifest_path) 'LICENSE-LUCIDE'

    # cargo-about can fall back to an SPDX template with placeholder owners.
    # Use the original bundled text, including notices for embedded source.
    function Get-PackageText([string]$Name, [string]$File) {
        $package = @($packages | Where-Object name -eq $Name)
        if ($package.Count -ne 1) { throw "Review notices for $Name" }
        $dir = Split-Path -Parent $package[0].manifest_path
        (Get-Content -Raw -LiteralPath (Join-Path $dir $File)).TrimEnd()
    }

    function Get-Attribution($Package, $License) {
        $name = "$($Package.name) $($Package.version)"
        "----- $($License.id) -----`n$name"
        switch ($name) {
            { $_ -in @('zed-xim-ctext 0.3.0', 'zed-xim-parser 0.3.0') } {
                # Both subcrates ship from the same commit as the workspace root.
                Get-PackageText zed-xim LICENSE
            }
            'harfrust 0.5.2' {
                # https://github.com/harfbuzz/harfrust/blob/efdae3142ab76a2f1524d72cff9e3dfdc5afd7ca/LICENSE
                (Get-Content -Raw -LiteralPath 'docs/licenses/harfrust-0.5.2-MIT.txt').TrimEnd()
            }
            { $_ -in @('block2 0.6.2','objc-sys 0.3.5','objc2 0.5.3','objc2 0.6.5',
                    'objc2-app-kit 0.2.2','objc2-encode 4.1.0','objc2-foundation 0.2.2','objc2-foundation 0.3.2') } {
                # https://github.com/madsmtm/objc2/blob/5237cbf081d04ef75a1f6a207b4018e7c1ae7438/LICENSE.txt
                # https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md
                'objc2 project, Steven Sheldon, Mads Marquart and contributors'
                (Get-Content -Raw -LiteralPath 'docs/licenses/objc2-MIT.txt').TrimEnd()
            }
            'wayland-protocols-plasma 0.3.12' {
                # Use the crate license and protocol authors in place of the embedded MIT template.
                $base = Split-Path -Parent $Package.manifest_path
                Get-PackageText wayland-protocols-plasma LICENSE.txt
                $authors = [string[]]@(Get-ChildItem "$base/plasma-wayland-protocols" -Recurse -Filter '*.xml' |
                    Select-String 'SPDX-FileCopyrightText:' | ForEach-Object { $_.Line.Trim() } | Select-Object -Unique)
                if (!$authors) { throw 'Missing Plasma protocol credits' }
                [array]::Sort($authors, [StringComparer]::Ordinal)
                $authors
            }
            'exr 1.74.2' { Get-PackageText exr LICENSE.md }
            'sha1_smol 1.0.1' {
                Get-PackageText sha1_smol LICENSE
                Get-PackageText sha1_smol AUTHORS
            }
            'dpi 0.1.2' { Get-PackageText dpi LICENSE-LIBM-MIT }
            'libm 0.2.16' { Get-PackageText libm LICENSE.txt }
            'pulp-wasm-simd-flag 0.1.1' { Get-PackageText pulp LICENSE }
            'rust-i18n-macro 4.2.4' { Get-PackageText rust-i18n LICENSE }
            'rust-i18n-support 4.2.4' { Get-PackageText rust-i18n LICENSE }
            'taffy 0.16.1' {
                # https://github.com/DioxusLabs/taffy/blob/d0ab9cf7344d702d2d24774d31e5237bde989c14/LICENSE
                (Get-Content -Raw -LiteralPath 'docs/licenses/taffy-0.16.1-MIT.txt').TrimEnd()
            }
            'seahash 4.1.0' {
                # No license file in the published crate. Use its manifest and the SPDX MIT text.
                $authors = ($Package.authors -replace '\s*<[^>]*>', '') -join ', '
                $License.text.Replace('Copyright (c) <year> <copyright holders>', "Package authors: $authors").TrimEnd()
            }
            default { throw "Review missing attribution for $name" }
        }
    }

    $sections = @(
        if ($DesktopPreview) {
            'OxPin - third-party notices for the macOS arm64 and Linux x64 previews'
        } else {
            'OxPin - third-party notices for Windows x64'
        }
        'Generated by scripts/Update-Notices.ps1. License selections are in about.toml.'
        'The following licenses apply to their respective components.'
        if ($DesktopPreview) {
            'Linux x64 includes ONNX Runtime CPU 1.32.0. See ONNX-LICENSE and ONNX-ThirdPartyNotices.txt in the DEB.'
            'https://github.com/microsoft/onnxruntime/releases/tag/v1.32.0'
        }
        'Optional PP-OCRv5_mobile_rec_onnx model and dictionary by PaddlePaddle. Unmodified. Apache-2.0 (see below).'
        'https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx/tree/ed152b8b495f84de93cda5709d768548a9127622'
        'Source for option-ext (MPL-2.0) is available at https://crates.io/crates/option-ext/' +
            ($packages | Where-Object name -eq 'option-ext').version
        'Lucide and Feather icons from gpui-kit-assets ' + $assets[0].version
        (Get-Content -Raw -LiteralPath $iconFile).TrimEnd()
        foreach ($license in $report.licenses) {
            if (!$license.text.Trim()) { throw "Missing license $($license.id)" }
            if ((!$license.source_path -or $license.text.Contains('<year> <')) -and $license.id -in 'MIT', 'BSD-3-Clause') {
                foreach ($pkg in ($license.used_by.crate | Sort-Object name, version)) {
                    Get-Attribution $pkg $license
                }
                continue
            }
            $names = $license.used_by.crate | ForEach-Object { "$($_.name) $($_.version)" }
            $names = [string[]]@($names)
            [array]::Sort($names, [StringComparer]::Ordinal)
            "----- $($license.id) -----`n" + ($names -join "`n") + "`n`n" + $license.text.TrimEnd()
        }
    )
    $text = (($sections -join "`n`n") + "`n").Replace("`r`n", "`n")
    $text = $text -replace '(?m)[ \t]+$', ''
    if ($text -match '<year> <') { throw 'Unresolved third-party attribution' }
    $root = if ($DesktopPreview) { Join-Path $PWD 'packaging/preview' } else { $PWD }
    $file = Join-Path $root 'THIRD-PARTY-NOTICES.txt'
    if ($Check) {
        if ([IO.File]::ReadAllText($file).Replace("`r`n", "`n") -cne $text) {
            throw 'Third-party notices are out of date'
        }
    } else {
        [IO.File]::WriteAllText($file, $text)
    }
    Write-Host "$($packages.Count) packages covered by third-party notices."
} finally {
    Pop-Location
}
