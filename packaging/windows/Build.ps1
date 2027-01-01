#Requires -Version 7
# The compiler is pinned. Install only the verified archive from this build.
$ErrorActionPreference='Stop'
if ($env:GITHUB_REPOSITORY -ne 'kiko-love/OxPin' -or $env:LAB_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REF -ne 'refs/heads/preview/desktop-platforms' -or !$IsWindows) {throw 'Runner only'}
$dir = Join-Path $env:RUNNER_TEMP 'oxpin-setup'
[void][IO.Directory]::CreateDirectory($dir)
function Receive-VerifiedFile($url,$out,$hash) {
    curl.exe --disable -fsSL --proto '=https' --proto-redir '=https' --retry 3 --max-time 180 -o $out $url
    if ($LASTEXITCODE -or (Get-FileHash -LiteralPath $out).Hash -ne $hash) { throw "Integrity failure for $out" }
}
function Invoke-Installer($path,$extra) {
    $p=Start-Process -FilePath $path -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- $extra" -WindowStyle Hidden -Wait -PassThru
    if ($p.ExitCode){throw "$path returned $($p.ExitCode)"}
}
Receive-VerifiedFile 'https://github.com/jrsoftware/issrc/releases/download/is-6_7_4/innosetup-6.7.4.exe' "$dir/inno.exe" 'a549929319f9120716677c685535ca4671e4b937b5fdc87e2585f32d8eb30e8c'
Invoke-Installer "$dir/inno.exe" "/CURRENTUSER /DIR=""$dir/compiler"""
Receive-VerifiedFile 'https://raw.githubusercontent.com/jrsoftware/issrc/is-6_7_4/Files/Languages/Unofficial/ChineseSimplified.isl' "$PSScriptRoot/ChineseSimplified.isl" '7d544b9bb1d142cfa11f2e5d3cc8abe2e55f8e066c5124e3772675aa236e1278'
$zip=Get-Item 'dist/OxPin-0.6.0-windows-x64.zip'
$hash=(Get-FileHash $zip.FullName).Hash.ToLowerInvariant()
if ((Get-Content "$($zip.FullName).sha256" -Raw).Trim() -cne "$hash  $($zip.Name)") {throw 'Portable ZIP integrity'}
Expand-Archive -LiteralPath $zip.FullName -DestinationPath "$dir/extract"
$source=Join-Path $PSScriptRoot 'package'
Copy-Item -LiteralPath "$dir/extract/OxPin-0.6.0-windows-x64" -Destination $source -Recurse
& "$dir/compiler/ISCC.exe" /Qp "$PSScriptRoot/OxPin.iss"
if($LASTEXITCODE){throw 'ISCC failed'}
$setup=Get-Item 'dist/setup/OxPin-0.6.0-windows-x64-setup.exe'
if ($setup.VersionInfo.FileVersion.Trim() -ne '0.6.0.0') {throw 'Unexpected installer version'}
$installed=Join-Path $env:LOCALAPPDATA 'Programs/OxPin'
$settings=Join-Path $env:APPDATA 'OxPin/config.json'
$database=Join-Path $env:LOCALAPPDATA 'OxPin/oxpin.db'
$link=Join-Path ([Environment]::GetFolderPath('Programs')) 'OxPin.lnk'
if((Test-Path $installed) -or (Test-Path $link) -or (Test-Path $settings) -or (Test-Path $database)){throw 'Expected a clean user profile'}
function Test-InstalledPayload {
    $files=Get-ChildItem $source -Recurse -File
    foreach($file in $files){
        $path=Join-Path $installed ([IO.Path]::GetRelativePath($source,$file.FullName))
        if((Get-FileHash $path).Hash -ne (Get-FileHash $file.FullName).Hash){throw "Payload mismatch $path"}
    }
    $shortcut=(New-Object -ComObject WScript.Shell).CreateShortcut($link)
    if ($shortcut.TargetPath -ne [IO.Path]::GetFullPath("$installed/OxPin.exe")){throw 'Shortcut target'}
    Write-Host "Verified $($files.Count) installed files and Start menu"
}
Invoke-Installer $setup.FullName '/LANG=zh'
Test-InstalledPayload
[void][IO.Directory]::CreateDirectory((Split-Path $settings))
Set-Content -LiteralPath $settings -Value '{"appearance":"dark"}' -Encoding utf8NoBOM
$app=Start-Process -FilePath "$installed/OxPin.exe" -WorkingDirectory $installed -WindowStyle Hidden -PassThru
try {
    if(!$app.WaitForInputIdle(30000) -or $app.WaitForExit(5000) -or !(Get-Item $database).Length){throw 'Installed app did not start'}
} finally {if(!$app.HasExited){$app.Kill();$app.WaitForExit()};$app.Dispose()}
$expected=@((Get-FileHash $settings).Hash,(Get-FileHash $database).Hash)
Invoke-Installer $setup.FullName '/LANG=en'
Test-InstalledPayload
Invoke-Installer "$installed/unins000.exe" ''
if((Test-Path $link) -or (Test-Path "$installed/OxPin.exe") -or (Test-Path "$installed/models")){throw 'Incomplete uninstall'}
if((Get-FileHash $settings).Hash -ne $expected[0] -or (Get-FileHash $database).Hash -ne $expected[1]){throw 'User data changed'}
Write-Host 'Startup, reinstall, uninstall and user data preservation passed'
$hash=(Get-FileHash $setup.FullName).Hash.ToLowerInvariant()
[IO.File]::WriteAllText("$($setup.FullName).sha256","$hash  $($setup.Name)"+[char]10,[Text.Encoding]::ASCII)
Write-Host "Setup SHA256 $hash"
