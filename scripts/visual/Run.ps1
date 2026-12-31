#Requires -Version 7
param([ValidateSet('light','dark')][string]$Style)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LAB_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'kiko-love/OxPin' -or $env:GITHUB_REF -ne 'refs/heads/bench/desktop-v050') {
    throw 'This lab requires its own GitHub-hosted Windows runner'
}
$dir = Join-Path $env:RUNNER_TEMP 'desktop-lab'
[void][IO.Directory]::CreateDirectory($dir)
$hostPath = Join-Path $dir 'DesktopLab.exe'
$wpf = "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\WPF"
$lab=Join-Path $PSScriptRoot '../lab'
& "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /target:exe /main:VisualTests /optimize+ /reference:System.Drawing.dll /reference:System.Windows.Forms.dll "/reference:$wpf\UIAutomationClient.dll" "/reference:$wpf\UIAutomationTypes.dll" "/reference:$wpf\WindowsBase.dll" "/out:$hostPath" "$lab\DesktopLab.cs" "$lab\Scenes.cs" "$lab\Quick.cs" "$lab\Studio.cs" "$PSScriptRoot\VisualTests.cs"
if ($LASTEXITCODE) { throw 'Lab build failed' }
"UserInteractive=$([Environment]::UserInteractive) session=$((Get-Process -Id $PID).SessionId)"
if (![Environment]::UserInteractive -or (Get-Process -Id $PID).SessionId -eq 0) {throw 'Inactive desktop'}

$folder=Join-Path $env:APPDATA 'OxPin'
if (Test-Path -LiteralPath (Join-Path $folder 'ai.json')){throw 'Expected new settings'}
[void][IO.Directory]::CreateDirectory($folder)
$env:LAB_EXPORT=Join-Path $dir 'exports'
[void][IO.Directory]::CreateDirectory($env:LAB_EXPORT)
@{saveDir=$env:LAB_EXPORT;appearance=$Style}|ConvertTo-Json|Set-Content (Join-Path $folder 'config.json') -Encoding utf8NoBOM
$app=Start-Process -FilePath (Resolve-Path 'lab/OxPin/oxpin.exe').Path -ArgumentList '--settings' -WorkingDirectory (Resolve-Path 'lab/OxPin').Path -WindowStyle Hidden -PassThru -RedirectStandardError "$dir/app.err"
Start-Sleep -Seconds 6
if ($app.HasExited){throw 'Guest did not start'}
& $hostPath
if($LASTEXITCODE){Get-Content "$dir/app.err" -Tail 18;throw 'Visual check failed'}
