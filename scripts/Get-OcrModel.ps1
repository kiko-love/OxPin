#Requires -Version 7
# Explicit packaging/development step only. The application never downloads files.
[CmdletBinding()]
param([string]$Output = (Join-Path $PSScriptRoot '../target/release/models/ppocrv5'))
$ErrorActionPreference='Stop'
$revision='ed152b8b495f84de93cda5709d768548a9127622'
$base="https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_rec_onnx/resolve/$revision"
$hashes=@{
    'inference.yml'='5dfeb2777f6d0db8177d8128a8acfcf6e6276dc4ac73ea3bf0dc06d6a5e85d8e'
    'inference.onnx'='da72dc72ca4dc220df0dfde68c1dedc31c58d3e76a25871122e5056227d50092'
}
[void][IO.Directory]::CreateDirectory($Output)
foreach ($entry in $hashes.GetEnumerator()) {
    $target=Join-Path $Output $entry.Key
    if (Test-Path -LiteralPath $target) {
        if ((Get-FileHash -LiteralPath $target).Hash -ne $entry.Value) {
            throw "Unexpected existing model file at $target"
        }
        continue
    }
    $temp=Join-Path $Output ([guid]::NewGuid().ToString('N')+'.tmp')
    try {
        curl.exe -fsSL --proto '=https' --proto-redir '=https' --connect-timeout 30 --max-time 240 --retry 2 --retry-all-errors -o $temp "$base/$($entry.Key)"
        if ($LASTEXITCODE -or (Get-FileHash -LiteralPath $temp).Hash -ne $entry.Value) {throw "Could not verify $($entry.Key)"}
        [IO.File]::Move($temp,$target)
    } finally {
        if (Test-Path -LiteralPath $temp) {Remove-Item -LiteralPath $temp}
    }
}
Write-Host "Verified PP-OCRv5 mobile recognition files in $Output"
