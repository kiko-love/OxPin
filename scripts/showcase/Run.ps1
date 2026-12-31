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
& "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /target:exe /main:Showcase /optimize+ /reference:System.Drawing.dll /reference:System.Windows.Forms.dll "/reference:$wpf\UIAutomationClient.dll" "/reference:$wpf\UIAutomationTypes.dll" "/reference:$wpf\WindowsBase.dll" "/out:$hostPath" "$lab\DesktopLab.cs" "$lab\Scenes.cs" "$lab\Quick.cs" "$lab\Studio.cs" "$PSScriptRoot\..\visual\VisualTests.cs" "$PSScriptRoot\..\assistant\AssistantTests.cs" "$PSScriptRoot\Showcase.cs"
if ($LASTEXITCODE) { throw 'Lab build failed' }
"UserInteractive=$([Environment]::UserInteractive) session=$((Get-Process -Id $PID).SessionId)"
if (![Environment]::UserInteractive -or (Get-Process -Id $PID).SessionId -eq 0) {throw 'Inactive desktop'}

$folder=Join-Path $env:APPDATA 'OxPin'
if (Test-Path -LiteralPath (Join-Path $folder 'ai.json')){throw 'Expected new settings'}
[void][IO.Directory]::CreateDirectory($folder)
$env:LAB_EXPORT=Join-Path $dir 'exports'
[void][IO.Directory]::CreateDirectory($env:LAB_EXPORT)
@{saveDir=$env:LAB_EXPORT;appearance=$Style}|ConvertTo-Json|Set-Content (Join-Path $folder 'config.json') -Encoding utf8NoBOM
@{
    models=@(@{name='本机 Qwen';base='http://127.0.0.1:19383/v1';model='qwen-local'})
    only_local=$true
    actions=@(
        @{name='整理评审';prompt='按设计模块整理评审记录 {{text}}';shortcut=1}
        @{name='列出风险';prompt='列出项目风险和影响范围 {{text}}';shortcut=2}
        @{name='生成周报';prompt='写一段简短的项目周报 {{text}}';shortcut=3}
        @{name='翻译成英文';prompt='翻译成自然的英文 {{text}}';shortcut=4}
    )
} |ConvertTo-Json -Depth 6 | Set-Content (Join-Path $folder 'ai.json') -Encoding utf8NoBOM
if ($Style -eq 'light') {
    $server=(Get-ChildItem 'runtime' -Recurse -Filter 'llama-server.exe' -File|Select-Object -First 1).FullName
    $proc=Start-Process -FilePath $server -ArgumentList '-m model.gguf --alias qwen-local --port 19383 --host 127.0.0.1 -c 4096 --threads 3 --temp 0 --seed 42' -RedirectStandardError "$dir/model.err" -PassThru -WindowStyle Hidden
    $ready=$false
    foreach ($n in 1..60) {
        if ($proc.HasExited) {Get-Content "$dir/model.err" -Tail 4; throw 'Model exited'}
        try {if((Invoke-RestMethod 'http://127.0.0.1:19383/health' -TimeoutSec 2).status -eq 'ok'){$ready=$true;break}} catch {}
        Start-Sleep -Seconds 2
    }
    if(!$ready){throw 'No local inference service'}
}
$app=Start-Process -FilePath (Resolve-Path 'lab/OxPin/oxpin.exe').Path -ArgumentList '--settings' -WorkingDirectory (Resolve-Path 'lab/OxPin').Path -WindowStyle Hidden -PassThru -RedirectStandardError "$dir/app.err"
Start-Sleep -Seconds 6
if ($app.HasExited){throw 'Guest did not start'}
& $hostPath $Style
if($LASTEXITCODE){Get-Content "$dir/app.err" -Tail 18;throw 'Visual check failed'}
