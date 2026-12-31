#Requires -Version 7
param([ValidateSet('PixPin','Snipaste','OxPin','Probes','Compare','Scenes','Quick','Outline','Studio')][string]$App, [int]$Rounds=2)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LAB_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'kiko-love/OxPin' -or $env:GITHUB_REF -ne 'refs/heads/bench/desktop-v050') {
    throw 'This lab requires its own GitHub-hosted Windows runner'
}
$dir = Join-Path $env:RUNNER_TEMP 'desktop-lab'
[void][IO.Directory]::CreateDirectory($dir)
$hostPath = Join-Path $dir 'DesktopLab.exe'
$wpf = "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\WPF"
& "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /target:exe /optimize+ /reference:System.Drawing.dll /reference:System.Windows.Forms.dll "/reference:$wpf\UIAutomationClient.dll" "/reference:$wpf\UIAutomationTypes.dll" "/reference:$wpf\WindowsBase.dll" "/out:$hostPath" "$PSScriptRoot\DesktopLab.cs" "$PSScriptRoot\Scenes.cs" "$PSScriptRoot\Quick.cs" "$PSScriptRoot\Studio.cs"
if ($LASTEXITCODE) { throw 'Lab build failed' }
"UserInteractive=$([Environment]::UserInteractive) session=$((Get-Process -Id $PID).SessionId)"
if (![Environment]::UserInteractive -or (Get-Process -Id $PID).SessionId -eq 0) {throw 'Inactive desktop'}
Get-CimInstance Win32_VideoController | Select-Object Name,CurrentHorizontalResolution,CurrentVerticalResolution | Format-Table
if ($App -eq 'Probes') {
    $demo=Start-Process -FilePath $hostPath -ArgumentList 'fixture' -PassThru -WindowStyle Hidden
    Start-Sleep -Seconds 2
    if ($demo.HasExited) {throw "Fixture unavailable ($($demo.ExitCode))"}
    $env:OXPIN_PROBE_PID="$($demo.Id)"
    $failed=@()
    foreach ($item in 'oxpin_capture gdi_backend_captures_display','oxpin_capture preview_timings','oxpin_system real_window_geometry','oxpin_ui capture_to_hidden_frame'){
        $binary,$test = $item.Split(' ')
        $output = & "probes/$binary.exe" $test --ignored --nocapture --test-threads=1 2>&1
        $output | ForEach-Object {Write-Host $_}
        if ($LASTEXITCODE -or !($output -match '1 passed') -or ($test -eq 'real_window_geometry' -and !($output -match 'controls=[1-9]'))) { $failed+=$test }
    }
    function Test-WindowGeometry([string]$Name) {
        Start-Sleep -Seconds 4
        if ($Name -eq 'chrome') {
            for ($attempt=0;$attempt -lt 20;$attempt++) {
                if (Get-Process -Name chrome -ErrorAction SilentlyContinue | Where-Object MainWindowHandle -ne 0) { break }
                Start-Sleep -Seconds 1
            }
            Start-Sleep -Seconds 3
        }
        Get-Process -Name $Name -ErrorAction SilentlyContinue | Select-Object Id,SessionId,MainWindowHandle | Format-Table
        $ids = @(Get-Process -Name $Name -ErrorAction SilentlyContinue | ForEach-Object Id)
        if (!$ids.Count) { throw "$Name did not start" }
        $env:OXPIN_PROBE_PID = $ids -join ','
        "UIA sample $Name"
        $output = & "probes/oxpin_system.exe" real_window_geometry --ignored --nocapture --test-threads=1 2>&1
        $output | ForEach-Object {Write-Host $_}
        if ($LASTEXITCODE -or !($output -match 'controls=[1-9]')) {throw "No UIA controls sampled for $Name"}
    }
    # Only display these test targets inside the disposable GitHub-hosted guest.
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
    if ($env:LAB_IDLE -ne 'auto') {
        $folder = Join-Path $env:APPDATA 'OxPin'
        [void][IO.Directory]::CreateDirectory($folder)
        @{idleOcr=($env:LAB_IDLE -eq '1')} | ConvertTo-Json | Set-Content (Join-Path $folder 'config.json') -Encoding utf8NoBOM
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
    & $hostPath scenes explorer $window.HWND
    $explorerResult=$LASTEXITCODE
    # Use fresh Chromium processes and rotate which tool encounters a cold page.
    $browserErrors = 0
    $lastProfile = if ($App -eq 'Outline') {9} else {2}
    foreach ($profileIndex in 0..$lastProfile) {
        $page = Join-Path $dir "fixture-$profileIndex.html"
        $ink = '#{0:x6}' -f (0x1362b7 + $profileIndex)
        @"
<!doctype html><meta charset="utf-8"><title>Review tasks</title>
<style>body{font:18px Segoe UI;margin:45px;background:#edf3fa}
button{width:200px;height:90px;border:0;padding:0;background:$ink;color:white;font:18px Segoe UI}</style>
<h1>Quarterly report</h1><p>12 items ready to review</p><button>Review</button>
"@ | Set-Content $page -Encoding utf8NoBOM
        $browser = Join-Path $env:ProgramFiles 'Google/Chrome/Application/chrome.exe'
        $browserArgs = @('--no-first-run','--no-default-browser-check','--disable-sync','--disable-background-networking',"--user-data-dir=$dir/temporary-profile-$profileIndex",'--new-window',([uri]::new($page).AbsoluteUri))
        Write-Host "Testing Chrome $((Get-Item $browser).VersionInfo.ProductVersion)"
        $previous = @(Get-Process -Name chrome -ErrorAction SilentlyContinue | ForEach-Object Id)
        Start-Process -FilePath $browser -ArgumentList $browserArgs -WindowStyle Normal
        foreach ($i in 1..25) {
            Start-Sleep -Seconds 1
            $chrome = Get-Process -Name chrome -ErrorAction SilentlyContinue |
                Where-Object { $_.MainWindowHandle -ne 0 -and $_.Id -notin $previous } | Select-Object -First 1
            if ($chrome) {break}
        }
        if (!$chrome) {throw "Missing browser window"}
        Start-Sleep -Seconds 4
        & $hostPath scenes "chrome-$profileIndex" $chrome.MainWindowHandle.ToInt64()
        if ($LASTEXITCODE) { $browserErrors++ }
        [void]$chrome.CloseMainWindow()
    }
    if ($App -eq 'Outline') { Get-Content "$dir/OxPin.err" -Tail 120 }
    if ($browserErrors -or $explorerResult) {throw "Fixture errors explorer=$explorerResult browser=$browserErrors"}
    exit 0
}
$results = & $hostPath $App $Rounds | ForEach-Object {Write-Host $_; $_}
if ($App -eq 'OxPin') {Get-Content "$dir/$App.err" -Tail 32}
if ($LASTEXITCODE) { throw "Test harness failed with $LASTEXITCODE" }
$samples = @($results | Where-Object {$_ -like 'SAMPLE *'} | ForEach-Object {$_.Substring(7)} |
    ConvertFrom-Csv -Header app,index,mode,open,hover,copy,total,width,height,different)
foreach ($tool in $tools) {
    if($env:LAB_MODES -eq 'actions'){
        $rows=@($samples | Where-Object { $_.app -eq $tool -and [int]$_.index -gt 0 })
        if ($rows.Count -ne $Rounds) {throw "Incomplete interaction samples $tool"}
        foreach($mode in 'snap','stationary','cancel'){
            $matched=@($rows | Where-Object { $_.mode -eq $mode -and [double]$_.total -ge 0 -and ($mode -eq 'cancel' -or [int]$_.different -eq 0) })
            "$tool exact $mode $($matched.Count)"
        }
        continue
    }
    $good = @($samples | Where-Object { $_.app -eq $tool -and $_.mode -eq 'drag' -and [int]$_.index -gt 0 -and [int]$_.different -eq 0 })
    "$tool pixel-exact drags $($good.Count) / $Rounds"
    if ($tool -eq 'OxPin' -and ($good.Count -ne $Rounds -or ($good | Where-Object { [int]$_.width -ne 551 -or [int]$_.height -ne 341 }))) {throw 'OxPin drag size or color regression'}
    if (!$good.Count) {throw "No matching clipboard samples for $tool"}
}
