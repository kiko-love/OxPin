#Requires -Version 7
param([switch]$Fixture)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LAB_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'kiko-love/OxPin' -or $env:GITHUB_REF -ne 'refs/heads/preview/desktop-platforms' -or
    !$IsWindows -or ![Environment]::UserInteractive -or (Get-Process -Id $PID).SessionId -eq 0) {
    throw 'Requires the isolated preview desktop'
}
if ($Fixture) {
    Add-Type -AssemblyName System.Windows.Forms
    $form=[Windows.Forms.Form]::new()
    $form.Text='Harbor | Weekly shipments'
    $form.Width=720
    $form.Height=480
    $form.StartPosition='CenterScreen'
    $group=[Windows.Forms.GroupBox]::new()
    $group.Text='Weekly shipments'
    $group.Dock='Fill'
    $form.Controls.Add($group)
    foreach ($index in 0..39) {
        $button=[Windows.Forms.Button]::new()
        $button.Text="Flight $(285+$index)"
        $button.SetBounds(12+($index%5)*136,22+[math]::Floor($index/5)*50,122,42)
        $group.Controls.Add($button)
    }
    [Windows.Forms.Application]::Run($form)
    return
}
./scripts/New-OcrSamples.ps1
./scripts/New-MixedSamples.ps1
./scripts/New-FormSamples.ps1
./scripts/Get-OcrModel.ps1
$env:OXPIN_OCR_FIXTURES=(Resolve-Path target/ocr-fixtures).Path
$env:OXPIN_OCR_MIXED=(Resolve-Path target/ocr-mixed).Path
$env:OXPIN_FORMS=(Resolve-Path target/form-corpus).Path
$env:OXPIN_OCR_MODEL_DIR=(Resolve-Path target/release/models/ppocrv5).Path
$env:OXPIN_PREVIEW_DIR=Join-Path $PWD 'dist/probes'
$env:OXPIN_PROBE_ALL='1'
$bins=@{}
Get-Content "$env:RUNNER_TEMP/tests.jsonl" | ForEach-Object {
    $msg=$_ | ConvertFrom-Json
    if($msg.executable -and $msg.profile.test){$bins[$msg.target.name]=$msg.executable}
}
$fixtureApp=Start-Process pwsh -ArgumentList @('-NoProfile','-STA','-File',$PSCommandPath,'-Fixture') -PassThru -WindowStyle Hidden
try {
    Start-Sleep -Seconds 3
    if($fixtureApp.HasExited){throw 'Missing accessibility fixture'}
    $env:OXPIN_PROBE_PID="$($fixtureApp.Id)"
    $failures=@()
    $total=0
    # Separate processes are essential for GPUI tests, which each own the main loop.
    # The UI tests produce the light and dark settings images used by OCR.
    foreach($name in 'oxpin_ui','oxpin_capture','oxpin_system','oxpin','oxpin_ocr','forms'){
        $bin=$bins[$name]
        if(!$bin){throw "No test binary for $name"}
        $tests=@(& $bin --ignored --list | Where-Object {$_ -match ': test$'} | ForEach-Object {$_ -replace ': test$',''})
        if(!$tests.Count -or $LASTEXITCODE){throw "Empty suite $name"}
        foreach($test in $tests){
            $total++
            $output=& $bin --ignored --exact $test --test-threads=1 --nocapture 2>&1
            $code=$LASTEXITCODE
            $output | ForEach-Object {Write-Host $_}
            if($code -or !($output -match '1 passed') -or ($test -like '*real_window_geometry' -and !($output -match 'controls=[1-9]'))){
                $failures+=$test
            }
        }
    }
    Write-Host "Opt-in tests executed $total, failed $($failures.Count)"
    if($failures.Count -or $total -lt 18){throw "Probe failures $failures"}
} finally {
    if(!$fixtureApp.HasExited){$fixtureApp.Kill();$fixtureApp.WaitForExit()}
    $fixtureApp.Dispose()
}
