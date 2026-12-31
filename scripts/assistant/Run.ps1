#Requires -Version 7
param([ValidateSet('translate','actions','privacy','real','texture','reference')][string]$Scenario)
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
& "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /target:exe /main:AssistantTests /optimize+ /reference:System.Drawing.dll /reference:System.Windows.Forms.dll "/reference:$wpf\UIAutomationClient.dll" "/reference:$wpf\UIAutomationTypes.dll" "/reference:$wpf\WindowsBase.dll" "/out:$hostPath" "$lab\DesktopLab.cs" "$lab\Scenes.cs" "$lab\Quick.cs" "$lab\Studio.cs" "$PSScriptRoot\AssistantTests.cs"
if ($LASTEXITCODE) { throw 'Lab build failed' }
"UserInteractive=$([Environment]::UserInteractive) session=$((Get-Process -Id $PID).SessionId)"
if (![Environment]::UserInteractive -or (Get-Process -Id $PID).SessionId -eq 0) {throw 'Inactive desktop'}

$folder=Join-Path $env:APPDATA 'OxPin'
if (Test-Path -LiteralPath (Join-Path $folder 'ai.json')){throw 'Expected new settings'}
[void][IO.Directory]::CreateDirectory($folder)
$env:LAB_EXPORT=Join-Path $dir 'exports'
[void][IO.Directory]::CreateDirectory($env:LAB_EXPORT)
@{saveDir=$env:LAB_EXPORT}|ConvertTo-Json|Set-Content (Join-Path $folder 'config.json') -Encoding utf8NoBOM
$real=$Scenario -eq 'real'
$id=if ($real){'qwen-local'}else{'fixture'}
$prompt=if($real){'用简体中文翻译以下文字。只输出译文，保留每一行。{{text}}'}else{'TASK-REVIEW {{text}}'}
@{
    models=@(@{name='本地助手';base='http://127.0.0.1:19383/v1';model=$id},@{name='图片服务';base='http://127.0.0.1:19383/v1';model='fixture-vision';vision=$true;anthropic=$true;plain=$true})
    only_local=$true
    actions=@(
        @{name='整理反馈';prompt=$prompt;shortcut=1}
        @{name='提取要点';prompt='TASK-SLOW {{text}}';shortcut=2}
        @{name='说明配图';model='图片服务';prompt='TASK-IMAGE {{image}}';shortcut=3}
        @{name='检查请求';prompt='TASK-ERROR {{text}}';shortcut=4}
    )
} |ConvertTo-Json -Depth 6 | Set-Content (Join-Path $folder 'ai.json') -Encoding utf8NoBOM
if ($real) {
    $server=(Get-ChildItem 'runtime' -Recurse -Filter 'llama-server.exe' -File|Select-Object -First 1).FullName
    $proc=Start-Process -FilePath $server -ArgumentList '-m model.gguf --alias qwen-local --port 19383 --host 127.0.0.1 -c 4096 --threads 3 --temp 0 --seed 42' -RedirectStandardError "$dir/model.err" -PassThru -WindowStyle Hidden
    $ready=$false
    foreach ($n in 1..60) {
        if ($proc.HasExited) {Get-Content "$dir/model.err" -Tail 4; throw 'Model exited'}
        try {if((Invoke-RestMethod 'http://127.0.0.1:19383/health' -TimeoutSec 2).status -eq 'ok'){$ready=$true;break}} catch {}
        Start-Sleep -Seconds 2
    }
    if(!$ready){throw 'No local inference service'}
}else{
    $proc=Start-Process -FilePath 'python.exe' -ArgumentList 'scripts/assistant/server.py' -WindowStyle Hidden -PassThru
}
# Both processes are private to the disposable runner, which owns their cleanup.
$app=Start-Process -FilePath (Resolve-Path 'lab/OxPin/oxpin.exe').Path -WorkingDirectory (Resolve-Path 'lab/OxPin').Path -WindowStyle Hidden -PassThru -RedirectStandardError "$dir/app.err"
Start-Sleep -Seconds 6
if ($proc.HasExited -or $app.HasExited){throw 'Guest did not start'}
& $hostPath $Scenario
if($LASTEXITCODE){Get-Content "$dir/app.err" -Tail 18;throw 'Selection assistant failed'}
if ($Scenario -eq 'translate'){
    $zip=(Get-ChildItem "$env:LAB_EXPORT/*.xlsx"|Select-Object -First 1).FullName
    $workbook=[IO.Compression.ZipFile]::OpenRead($zip)
    try {
        $stream=[IO.StreamReader]::new($workbook.GetEntry('xl/worksheets/sheet1.xml').Open())
        try{[xml]$sheet=$stream.ReadToEnd()}finally{$stream.Dispose()}
        if ($sheet.GetElementsByTagName('c').Count -lt 3 -or $sheet.GetElementsByTagName('f').Count){throw 'Cells invalid'}
        Write-Host 'XLSX structure verified'
    }finally{$workbook.Dispose()}
}
