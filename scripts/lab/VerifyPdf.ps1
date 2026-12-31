# Run with Windows PowerShell inside the disposable guest. Parse the exported file independently.
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LAB_RUNNER -ne 'github-hosted' -or
    $env:GITHUB_REPOSITORY -ne 'kiko-love/OxPin' -or $env:GITHUB_REF -ne 'refs/heads/bench/desktop-v030') {
    throw 'Requires the hosted guest'
}
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null=[Windows.Storage.StorageFile, Windows.Storage, ContentType=WindowsRuntime]
$null=[Windows.Data.Pdf.PdfDocument, Windows.Data.Pdf, ContentType=WindowsRuntime]
function Wait-WinRT($Operation, [Type]$Result) {
    $convert=[System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
        $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.IsGenericMethod -and
        $_.GetGenericArguments().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
    } | Select-Object -First 1
    $task=$convert.MakeGenericMethod(@($Result)).Invoke($null,@($Operation))
    $task.GetAwaiter().GetResult()
}
$path=(Get-ChildItem -LiteralPath $env:LAB_EXPORT -Filter *.pdf).FullName
$file=Wait-WinRT ([Windows.Storage.StorageFile]::GetFileFromPathAsync($path)) ([Windows.Storage.StorageFile])
$pdf=Wait-WinRT ([Windows.Data.Pdf.PdfDocument]::LoadFromFileAsync($file)) ([Windows.Data.Pdf.PdfDocument])
if ($pdf.PageCount -ne 1) {throw 'Invalid PDF pages'}
$page=$pdf.GetPage(0)
try {
    if ([Math]::Abs($page.Size.Width/$page.Size.Height - 551.0/341) -gt 0.01) {throw 'Incorrect page ratio'}
    "Windows PDF parser accepted page $($page.Size.Width) x $($page.Size.Height)"
} finally { $page.Dispose() }
