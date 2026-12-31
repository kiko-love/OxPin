#Requires -Version 7
param([ValidateRange(0,4)][int]$Shard)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LAB_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'kiko-love/OxPin' -or $env:GITHUB_REF -ne 'refs/heads/bench/desktop-v030') {
    throw 'This lab requires its own GitHub-hosted Windows runner'
}
$dir = Join-Path $env:RUNNER_TEMP 'desktop-lab'
[void][IO.Directory]::CreateDirectory($dir)
$hostPath = Join-Path $dir 'DesktopLab.exe'
$wpf = "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\WPF"
$lab=Join-Path $PSScriptRoot '../lab'
& "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /target:exe /main:WindowTests /optimize+ /reference:System.Drawing.dll /reference:System.Windows.Forms.dll "/reference:$wpf\UIAutomationClient.dll" "/reference:$wpf\UIAutomationTypes.dll" "/reference:$wpf\WindowsBase.dll" "/out:$hostPath" "$lab\DesktopLab.cs" "$lab\Scenes.cs" "$lab\Quick.cs" "$lab\Studio.cs" "$PSScriptRoot\WindowTests.cs"
if ($LASTEXITCODE) { throw 'Lab build failed' }
"UserInteractive=$([Environment]::UserInteractive) session=$((Get-Process -Id $PID).SessionId)"
if (![Environment]::UserInteractive -or (Get-Process -Id $PID).SessionId -eq 0) {throw 'Inactive desktop'}

$scroll=$Shard -eq 4
$folder=Join-Path $env:APPDATA 'OxPin'
[void][IO.Directory]::CreateDirectory($folder)
$path=Join-Path $folder 'config.json'
if (Test-Path $path) {throw 'Expected a fresh profile'}
'{"hotkeyCapture":"F9"}' | Set-Content -LiteralPath $path -Encoding utf8NoBOM
$tools=if($scroll){'OxPin'}else{'PixPin','Snipaste','OxPin'}
$running=@()
foreach ($tool in $tools) {
    $exe=(Get-ChildItem lab -File -Recurse -Filter "$tool.exe" | Select-Object -First 1).FullName
    if (!$exe) {throw "Missing test binary $tool"}
    "$tool $((Get-Item $exe).VersionInfo.ProductVersion)"
    $running+=Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe -Parent) -PassThru -WindowStyle Hidden -RedirectStandardError "$dir/$tool.err"
    Start-Sleep -Seconds 2
}
Start-Sleep -Seconds $(if ($tools -contains 'PixPin'){24}else{6})
foreach ($proc in $running) {
    if ($proc.HasExited) {throw "Tool exited with $($proc.ExitCode)"}
}

$page=Join-Path $dir 'document.html'
if (!$scroll){
    $samples = Join-Path $dir 'Reports'
    [void][IO.Directory]::CreateDirectory($samples)
    foreach ($i in 1..12) {"Sample row $i" | Set-Content (Join-Path $samples "report-$i.txt")}
    $shell=New-Object -ComObject Shell.Application
    $shell.Open($samples)
    Test-WindowGeometry explorer
    $page = Join-Path $dir 'fixture.html'
    @"
<!doctype html><meta charset="utf-8"><title>Project checklist</title>
<style>body {font:16px Segoe UI; background:#edf3fa; margin:36px} button,input {padding:12px; margin:6px} </style>
<h1>Project checklist</h1><label>Version <input value="0.2.0"></label>
<button>Start review</button><p>Recent changes</p>
<script>for(let i=0;i<12;i++){const b=document.createElement('button');b.textContent='Task '+(i+1);document.body.appendChild(b);}</script>
"@ | Set-Content $page -Encoding utf8NoBOM
    $browser = Join-Path $env:ProgramFiles 'Google/Chrome/Application/chrome.exe'
    $browserArgs = @('--no-first-run','--no-default-browser-check','--disable-sync','--disable-background-networking',"--user-data-dir=$dir/temporary-profile",'--new-window',([uri]::new($page).AbsoluteUri))
    Write-Host "Launching Chrome $((Get-Item $browser).VersionInfo.ProductVersion) for the local fixture"
    Start-Process -FilePath $browser -ArgumentList $browserArgs -WindowStyle Normal
    Test-WindowGeometry chrome
    if ($failed.Count) { throw "Failed probes $failed" }
    exit 0
}
$tools = @($App)
if ($App -eq 'Studio') {
    $tools=@('OxPin')
    $env:LAB_EXPORT=Join-Path $dir 'export'
    $folder=Join-Path $env:APPDATA 'OxPin'
    [void][IO.Directory]::CreateDirectory($folder)
    [void][IO.Directory]::CreateDirectory($env:LAB_EXPORT)
    @{saveDir=$env:LAB_EXPORT} | ConvertTo-Json | Set-Content (Join-Path $folder 'config.json') -Encoding utf8NoBOM
}
if ($App -eq 'Quick') {
    $tools=@('OxPin')
    if ($env:LAB_IDLE -eq '1') {
        $folder = Join-Path $env:APPDATA 'OxPin'
        [void][IO.Directory]::CreateDirectory($folder)
        '{"idleOcr":true}' | Set-Content (Join-Path $folder 'config.json') -Encoding utf8NoBOM
    }
}
if ($App -in 'Compare','Scenes','Outline') {
    # The VM is disposable. Reserve a distinct unmodified key for each utility.
    $folder = Join-Path $env:APPDATA 'OxPin'
    [void][IO.Directory]::CreateDirectory($folder)
    $path = Join-Path $folder 'config.json'
    if (Test-Path $path) {throw 'Expected a fresh OxPin profile'}
    '{"hotkeyCapture":"F9"}' | Set-Content -LiteralPath $path -Encoding utf8NoBOM
    $tools=@('PixPin','Snipaste','OxPin')
    if ($App -eq 'Outline') {
        $tools=@('OxPin')
        $env:OXPIN_LAB_OUTLINE='1'
    }
}
$running=@()
foreach ($tool in $tools) {
    $exe=(Get-ChildItem lab -File -Recurse -Filter "$tool.exe" | Select-Object -First 1).FullName
    if (!$exe) {throw "Missing test binary $tool"}
    "$tool $((Get-Item $exe).VersionInfo.ProductVersion)"
    if ($tool -eq 'OxPin' -and $App -ne 'Compare') {$env:OXPIN_METRICS='1'}
    $running+=Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe -Parent) -PassThru -WindowStyle Hidden -RedirectStandardError "$dir/$tool.err"
    Start-Sleep -Seconds 2
}
Start-Sleep -Seconds $(if ($tools -contains 'PixPin'){24}else{6})
foreach ($proc in $running) {
    if ($proc.HasExited) {throw "Tool exited with $($proc.ExitCode)"}
}
if ($App -eq 'Studio') {
    & $hostPath Studio
    $result=$LASTEXITCODE
    Get-Content "$dir/OxPin.err" -Tail 55
    if($result){throw "Output checks failed ($result)"}
    & "$env:WinDir\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -WindowStyle Hidden -File "$PSScriptRoot\VerifyPdf.ps1"
    if($LASTEXITCODE){throw 'Independent PDF validation failed'}
    exit 0
}
if ($App -eq 'Quick') {
    Write-Host "IDLE-RSS $((Get-Process -Id $running[0].Id).WorkingSet64)"
    & $hostPath Quick 24
    $failed=$LASTEXITCODE
    Get-Content "$dir/OxPin.err" -Tail 20
    if ($failed) { throw "Quick OCR failed" }
    exit 0
}
if ($App -in 'Scenes','Outline') {
    $samples = Join-Path $dir 'Reports'
    [void][IO.Directory]::CreateDirectory($samples)
    $rows = if ($App -eq 'Outline') {120} else {12}
    foreach ($i in 1..$rows) {"Sample row $i" | Set-Content (Join-Path $samples "report-$i.txt")}
    $shell=New-Object -ComObject Shell.Application
    $shell.Open($samples)
    Start-Sleep -Seconds 5
    $window = $shell.Windows() | Where-Object { $_.Document.Folder.Self.Path -eq $samples } | Select-Object -First 1
    if (!$window) {throw "Missing reports folder"}
    $window.Document.CurrentViewMode = 4
    Start-Sleep -Seconds 2
    & $hostPath explorer $window.HWND $Shard
    if($LASTEXITCODE){throw 'Explorer fixture failed'}
    $ink='#{0:x6}' -f (0x1362b7+$Shard)
    $left=36+83*$Shard
    @"
<!doctype html><title>Weekly report</title><style>
body{background:#edf3fa;font:18px Segoe UI;margin:40px ${left}px}
button{background:$ink;color:white;border:0;padding:0;width:200px;height:90px;font:18px Segoe UI}
</style><h1>Team $Shard</h1><button>Review</button>
"@ | Set-Content -LiteralPath $page
}else{
    $doc=Join-Path $dir 'document.png'
    & $hostPath render $doc
    if($LASTEXITCODE){throw 'Cannot render reference'}
    @"
<!doctype html><title>Report</title><style>
body{margin:32px;background:#edf3fa}
main{width:551px;height:341px;overflow:auto;scrollbar-width:none}
img{display:block}
</style><main><img src="document.png" alt="Document"></main>
"@ | Set-Content -LiteralPath $page
}
$chrome=Join-Path $env:ProgramFiles 'Google/Chrome/Application/chrome.exe'
$argv=@('--start-maximized','--no-first-run','--no-default-browser-check','--disable-sync','--disable-background-networking',"--user-data-dir=$dir/profile",'--new-window',([uri]::new($page).AbsoluteUri))
$proc=Start-Process -FilePath $chrome -ArgumentList $argv -WindowStyle Normal -PassThru
for($i=0;$i -lt 24;$i++){
    Start-Sleep -Seconds 1
    $proc.Refresh()
    if($proc.MainWindowHandle -ne 0){break}
}
if(!$proc.MainWindowHandle.ToInt64()){throw 'Chrome did not start'}
Start-Sleep -Seconds 5
if($scroll){
    & $hostPath scroll $proc.MainWindowHandle.ToInt64() $doc
}else{
    & $hostPath chrome $proc.MainWindowHandle.ToInt64() $Shard
}
if ($LASTEXITCODE) {throw 'Chrome check failed'}
