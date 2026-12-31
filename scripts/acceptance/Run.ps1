#Requires -Version 7
param([string]$Suite)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LAB_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'kiko-love/OxPin' -or $env:GITHUB_REF -ne 'refs/heads/bench/desktop-v030' -or
    ![Environment]::UserInteractive -or (Get-Process -Id $PID).SessionId -eq 0) {
    throw 'This lab requires its own GitHub-hosted interactive Windows runner'
}
$dir=Join-Path $env:RUNNER_TEMP 'guest'
[void][IO.Directory]::CreateDirectory($dir)
$harness=Join-Path $dir 'Acceptance.exe'
$wpf="$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\WPF"
$files=@(Get-ChildItem scripts/lab -Filter '*.cs' | ForEach-Object FullName)
& "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /codepage:65001 /target:exe /optimize+ /reference:System.Drawing.dll /reference:System.Windows.Forms.dll "/reference:$wpf\UIAutomationClient.dll" "/reference:$wpf\UIAutomationTypes.dll" "/reference:$wpf\WindowsBase.dll" "/out:$harness" @files "$PSScriptRoot\Acceptance.cs" /main:Acceptance
if ($LASTEXITCODE) {throw 'Harness compile failed'}
$folder=Join-Path $env:APPDATA OxPin
[void][IO.Directory]::CreateDirectory($folder)
$config=@{}
if ($Suite -like 'Cold*') {$config.hotkeyCapture='F9'}
if ($Suite -eq 'Rules') {$config.hotkeyExceptions='Acceptance.exe=F1'}
$config | ConvertTo-Json | Set-Content (Join-Path $folder 'config.json') -Encoding utf8NoBOM
function Start-TestBuild([string]$Version) {
    $path=(Resolve-Path "build/$Version/oxpin.exe").Path
    $proc=Start-Process -FilePath $path -WorkingDirectory (Split-Path $path) -PassThru -WindowStyle Hidden
    Start-Sleep -Seconds 4
    if ($proc.HasExited){throw "Test application failed $Version"}
    "VERSION $Version ready RSS=$($proc.WorkingSet64)" | Write-Host
    return $proc
}
if ($Suite -eq 'Timing') {
    foreach ($version in 'base','new','new','base'){
        $proc=Start-TestBuild $version
        & $harness timing
        $result=$LASTEXITCODE
        if (!$proc.HasExited){$proc.Kill();$proc.WaitForExit()}
        if ($result){throw 'Timing failed'}
        Start-Sleep -Seconds 1
    }
    exit 0
}
$proc=Start-TestBuild new
if ($Suite -like 'Cold*'){
    $shell=New-Object -ComObject Shell.Application
    $errors=0
    foreach($round in 1..10){
        $samples=Join-Path $dir "Reports-$round"
        [void][IO.Directory]::CreateDirectory($samples)
        foreach ($i in 1..120) {"Sample row $i" | Set-Content (Join-Path $samples "report-$i.txt")}
        $shell.Open($samples)
        Start-Sleep -Seconds 3
        $window=$shell.Windows() | Where-Object {$_.Document.Folder.Self.Path -eq $samples} | Select-Object -First 1
        if (!$window) {throw 'No Explorer window'}
        $window.Document.CurrentViewMode=4
        if($round -eq 1){$left=$window.Left;$top=$window.Top;$width=$window.Width;$height=$window.Height}
        $window.Left=$left;$window.Top=$top;$window.Width=$width;$window.Height=$height
        Start-Sleep -Seconds 2
        & $harness cold $window.HWND 290 206
        if($LASTEXITCODE){$errors++}
        $window.Quit()
        Start-Sleep -Milliseconds 600
    }
    if($errors){throw "$errors cold session misses"}
    exit 0
}
if($Suite -like 'Long*'){& $harness long ([int]$Suite.Substring(4)*25)}
elseif($Suite -eq 'Rules'){& $harness rules}
elseif($Suite -eq 'Cancel'){& $harness cancel}
else {throw 'Unknown test'}
if ($LASTEXITCODE){throw "Suite $Suite failed with $LASTEXITCODE"}
