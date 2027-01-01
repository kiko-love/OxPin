#Requires -Version 7
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LAB_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'kiko-love/OxPin' -or $env:GITHUB_REF -ne 'refs/heads/preview/desktop-platforms' -or
    !$IsWindows -or ![Environment]::UserInteractive -or (Get-Process -Id $PID).SessionId -eq 0) {
    throw 'Requires the isolated preview desktop'
}
$dir = Join-Path $env:RUNNER_TEMP 'desktop-lab'
[void][IO.Directory]::CreateDirectory($dir)
$hostPath = Join-Path $dir 'DesktopLab.exe'
$wpf = "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\WPF"
$entry=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../windows/PreviewLab.cs')).ProviderPath
$compiler=& "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products '*' -find 'MSBuild\**\Roslyn\csc.exe' | Select-Object -First 1
if (!$compiler) { throw 'Missing Roslyn compiler' }
& $compiler /utf8output /nologo /codepage:65001 /target:exe /main:PreviewLab $entry /optimize+ /reference:System.Drawing.dll /reference:System.Windows.Forms.dll "/reference:$wpf\UIAutomationClient.dll" "/reference:$wpf\UIAutomationTypes.dll" "/reference:$wpf\WindowsBase.dll" "/out:$hostPath" "$PWD\fixtures\scripts\lab\DesktopLab.cs" "$PWD\fixtures\scripts\lab\Scenes.cs" "$PWD\fixtures\scripts\lab\Quick.cs" "$PWD\fixtures\scripts\lab\Studio.cs"
if ($LASTEXITCODE) { throw 'Lab build failed' }
./scripts/New-OcrSamples.ps1
./scripts/New-MixedSamples.ps1
./scripts/New-FormSamples.ps1
./scripts/New-FormSamples.ps1 -CjkFont -Output target/form-cjk
./scripts/New-FormSamples.ps1 -Bilingual -Output target/form-inline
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
# Integration tests link the normal library (no cfg(test) model override).
# Use the same verified files next to the executable as in the installer.
$models=Join-Path (Split-Path -Parent $bins['forms']) 'models/ppocrv5'
[void][IO.Directory]::CreateDirectory($models)
foreach($file in 'inference.yml','inference.onnx'){
    Copy-Item (Join-Path $env:OXPIN_OCR_MODEL_DIR $file) $models -Force
}
./scripts/Get-OcrModel.ps1 -Output $models
$fixtureApp=Start-Process -FilePath $hostPath -ArgumentList 'Fixture' -WindowStyle Hidden -PassThru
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
    foreach($dataset in 'form-corpus','form-cjk','form-inline') {
        foreach($i in 4,9){
            Copy-Item "target/$dataset/$i.png" "dist/probes/$dataset-$i.png"
        }
    }
    Write-Host 'Explicit CJK font alongside the original fallback-font samples'
    $env:OXPIN_FORMS=(Resolve-Path target/form-cjk).Path
    & $bins['forms'] --ignored --exact forms --test-threads=1 --nocapture
    if($LASTEXITCODE){$failures+='CJK forms'}
    Write-Host 'Bilingual labels, alphanumeric codes, monetary values'
    $env:OXPIN_MIXED_ONLY='1'
    $env:OXPIN_FORMS=(Resolve-Path target/form-inline).Path
    & $bins['forms'] --ignored --exact forms --test-threads=1 --nocapture
    if($LASTEXITCODE){$failures+='Bilingual labels'}
    Write-Host "Opt-in tests executed $total, failed $($failures.Count)"
    if($failures.Count -or $total -lt 18){throw "Probe failures $failures"}
} finally {
    if(!$fixtureApp.HasExited){$fixtureApp.Kill();$fixtureApp.WaitForExit()}
    $fixtureApp.Dispose()
}
