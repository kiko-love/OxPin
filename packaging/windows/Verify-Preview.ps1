#Requires -Version 7
param([ValidateSet('Capture','Quick','Studio')][string]$Suite)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LAB_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'kiko-love/OxPin' -or $env:GITHUB_REF -ne 'refs/heads/preview/desktop-platforms') {
    throw 'This lab requires its own GitHub-hosted Windows runner'
}
$dir = Join-Path $env:RUNNER_TEMP 'desktop-lab'
[void][IO.Directory]::CreateDirectory($dir)
$hostPath = Join-Path $dir 'DesktopLab.exe'
$wpf = "$env:WinDir\Microsoft.NET\Framework64\v4.0.30319\WPF"
$entry=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot 'PreviewLab.cs')).ProviderPath
$compiler=& "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products '*' -find 'MSBuild\**\Roslyn\csc.exe' | Select-Object -First 1
if (!$compiler) { throw 'Missing Roslyn compiler' }
& $compiler /utf8output /nologo /codepage:65001 /target:exe /main:PreviewLab $entry /optimize+ /reference:System.Drawing.dll /reference:System.Windows.Forms.dll "/reference:$wpf\UIAutomationClient.dll" "/reference:$wpf\UIAutomationTypes.dll" "/reference:$wpf\WindowsBase.dll" "/out:$hostPath" "$PWD\fixtures\scripts\lab\DesktopLab.cs" "$PWD\fixtures\scripts\lab\Scenes.cs" "$PWD\fixtures\scripts\lab\Quick.cs" "$PWD\fixtures\scripts\lab\Studio.cs"
if ($LASTEXITCODE) { throw 'Lab build failed' }
"UserInteractive=$([Environment]::UserInteractive) session=$((Get-Process -Id $PID).SessionId)"
if (![Environment]::UserInteractive -or (Get-Process -Id $PID).SessionId -eq 0) {throw 'Inactive desktop'}

$zip=Get-Item 'dist/OxPin-0.6.0-windows-x64.zip'
$hash=(Get-FileHash $zip.FullName).Hash.ToLowerInvariant()
if ((Get-Content "$($zip.FullName).sha256" -Raw).Trim() -cne "$hash  $($zip.Name)") {throw 'Preview ZIP integrity'}
Expand-Archive -LiteralPath $zip.FullName -DestinationPath $dir
$root=Join-Path $dir $zip.BaseName
$env:OXPIN_METRICS='1'
if($Suite -eq 'Studio'){
    $env:LAB_EXPORT=Join-Path $dir 'export'
    $folder=Join-Path $env:APPDATA 'OxPin'
    [void][IO.Directory]::CreateDirectory($env:LAB_EXPORT)
    [void][IO.Directory]::CreateDirectory($folder)
    @{saveDir=$env:LAB_EXPORT} | ConvertTo-Json | Set-Content (Join-Path $folder 'config.json') -Encoding utf8NoBOM
}
$app=Start-Process -FilePath "$root/OxPin.exe" -WorkingDirectory $root -PassThru -WindowStyle Hidden -RedirectStandardError "$dir/OxPin.err"
try {
    Start-Sleep -Seconds 7
    if($app.HasExited){throw 'OxPin startup failed'}
    & $hostPath $Suite | Tee-Object -Variable output
    if($LASTEXITCODE){throw "Scenario $Suite failed"}
    if($Suite -eq 'Capture'){
        $rows=@($output | Where-Object {$_ -match '^SAMPLE '} | ForEach-Object {$_ -replace '^SAMPLE ',''} |
            ConvertFrom-Csv -Header app,index,mode,open,hover,copy,total,width,height,different | Where-Object {[int]$_.index -gt 0})
        if($rows.Count -ne 24){throw 'Missing desktop samples'}
        foreach($r in $rows){
            if([double]$r.open -lt 0 -or [double]$r.total -lt 0 -or ($r.mode -ne 'cancel' -and [int]$r.different -ne 0)){
                throw "Desktop regression $r"
            }
        }
    }
} finally {
    if(!$app.HasExited){$app.Kill();$app.WaitForExit()}
    $app.Dispose()
    Get-Content "$dir/OxPin.err" -Tail 20
}
