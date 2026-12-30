#Requires -Version 7
param([ValidateSet('PixPin','Snipaste','OxPin','Probes')][string]$App, [int]$Rounds=2)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LAB_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'kiko-love/OxPin' -or $env:GITHUB_REF -ne 'refs/heads/bench/desktop-v020') {
    throw 'This lab requires its own GitHub-hosted Windows runner'
}
$dir = Join-Path $env:RUNNER_TEMP 'desktop-lab'
[void][IO.Directory]::CreateDirectory($dir)
$hostPath = Join-Path $dir 'DesktopLab.exe'
& "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:exe /optimize+ /reference:System.Drawing.dll /reference:System.Windows.Forms.dll "/out:$hostPath" "$PSScriptRoot\DesktopLab.cs"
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
    if ($failed.Count) { throw "Failed probes $failed" }
    exit 0
}
$exe=(Get-ChildItem lab -File -Recurse -Filter "$App.exe" | Select-Object -First 1).FullName
if (!$exe) {throw "Missing test binary"}
"$App $((Get-Item $exe).VersionInfo.ProductVersion)"
$env:OXPIN_METRICS = '1'
$proc=Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe -Parent) -PassThru -WindowStyle Hidden -RedirectStandardError "$dir/$App.err"
Start-Sleep -Seconds $(if ($App -eq 'PixPin'){24}else{6})
if ($proc.HasExited) {Get-Content "$dir/$App.err" -Tail 12;throw "$App exited with $($proc.ExitCode)"}
$results = & $hostPath $App $Rounds | ForEach-Object {Write-Host $_; $_}
if ($App -eq 'OxPin') {Get-Content "$dir/$App.err" -Tail 32}
if ($LASTEXITCODE) { throw "Test harness failed with $LASTEXITCODE" }
$samples = @($results | Where-Object {$_ -like 'SAMPLE *'} | ForEach-Object {$_.Substring(7)} |
    ConvertFrom-Csv -Header app,index,mode,open,hover,copy,total,width,height,different)
$good = @($samples | Where-Object { $_.mode -eq 'drag' -and [int]$_.index -gt 0 -and [int]$_.width -eq 550 -and [int]$_.height -eq 340 })
"Successful drags $($good.Count) / $Rounds"
if (!$good.Count) {throw 'No matching clipboard samples'}
