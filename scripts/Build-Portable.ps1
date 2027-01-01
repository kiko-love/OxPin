#Requires -Version 7.0
# Build locally or on a Windows x64 runner. Only files explicitly listed below are packaged.
[CmdletBinding()]
param([switch]$WithoutOcrModel)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cargo metadata failed' }
    $version = ($metadata.packages | Where-Object name -eq 'oxpin').version
    if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid OxPin version' }
    cargo build --release --locked -p oxpin
    if ($LASTEXITCODE) { throw 'Release build failed' }
    $exe = Join-Path $metadata.target_directory 'release/oxpin.exe'
    $modelDir = Join-Path $metadata.target_directory 'release/models/ppocrv5'
    if (!$WithoutOcrModel) { & ./scripts/Get-OcrModel.ps1 -Output $modelDir }
    $out = Join-Path $PWD 'dist'
    [void][IO.Directory]::CreateDirectory($out)
    $name = "OxPin-$version-windows-x64"
    $path = Join-Path $out "$name.zip"
    $tmp = Join-Path $out ("$name-" + [guid]::NewGuid().ToString('N') + '.tmp')
    $archive = [IO.Compression.ZipFile]::Open($tmp, 'Create')
    try {
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $exe, "$name/OxPin.exe")
        if (!$WithoutOcrModel) {
            foreach ($part in 'inference.yml','inference.onnx') {
                [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, (Join-Path $modelDir $part), "$name/models/ppocrv5/$part")
            }
        }
        foreach ($doc in 'LICENSE','README.md','README.en.md','PRIVACY.md','THIRD-PARTY-NOTICES.txt',
            'CHANGELOG.md','CONTRIBUTING.md','CODE_OF_CONDUCT.md','SECURITY.md','rust-toolchain.toml',
            'docs/ARCHITECTURE.md','docs/TESTING.md','docs/images/hero.png','docs/images/ocr.png',
            'docs/images/export.png','docs/images/table.png','docs/images/translate.png','docs/images/actions.png',
            'docs/images/windows-markup.png','docs/images/macos-control.png','docs/images/gnome-control.png',
            'docs/images/macos-cross-display.png','docs/images/linux-table.png','packaging/preview/README.md',
            'packaging/preview/THIRD-PARTY-NOTICES.txt') {
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, (Join-Path $PWD $doc), "$name/$doc")
        }
        # Include the corresponding sources, even for a local build before the first commit.
        $files = @('Cargo.lock','Cargo.toml','rust-toolchain.toml','about.toml','deny.toml','LICENSE',
            'scripts/Update-Notices.ps1','scripts/New-OcrSamples.ps1','scripts/New-MixedSamples.ps1','scripts/New-FormSamples.ps1','crates/oxpin-output/tests/forms.rs','scripts/Get-OcrModel.ps1','scripts/Build-Portable.ps1','THIRD-PARTY-NOTICES.txt')
        foreach ($package in $metadata.packages) {
            $files += [IO.Path]::GetRelativePath($PWD, $package.manifest_path)
            $src = Join-Path (Split-Path -Parent $package.manifest_path) 'src'
            $files += Get-ChildItem -LiteralPath $src -Recurse -File -Filter '*.rs' | ForEach-Object {
                [IO.Path]::GetRelativePath($PWD, $_.FullName)
            }
        }
        $files += Get-ChildItem -LiteralPath 'docs/licenses' -File -Filter '*.txt' | ForEach-Object {
            [IO.Path]::GetRelativePath($PWD, $_.FullName)
        }
        # The Unix platform module is part of the workspace even on a Windows checkout.
        $files += 'crates/oxpin-native/build.rs'
        $files += Get-ChildItem -LiteralPath 'crates/oxpin-native/native' -File | Where-Object {
            $_.Extension -in '.h','.c','.m'
        } | ForEach-Object { [IO.Path]::GetRelativePath($PWD, $_.FullName) }
        foreach ($file in $files) {
            $relative = $file.Replace('\','/')
            if ($relative.StartsWith('..') -or [IO.Path]::IsPathRooted($relative)) { throw 'Unexpected source location' }
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, (Join-Path $PWD $file), "$name/source/$relative")
        }
    } finally {
        $archive.Dispose()
    }
    [IO.File]::Move($tmp, $path, $true)
    $sum = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$path.sha256", "$sum  $name.zip" + [char]10, [Text.Encoding]::ASCII)
    Write-Host "$path  SHA256 $sum"
} finally {
    Pop-Location
}
