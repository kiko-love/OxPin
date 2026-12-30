#Requires -Version 7
# Synthetic UI strings, rendered into memory. No desktop capture or clipboard.
[CmdletBinding()]
param([string]$Output = (Join-Path $PSScriptRoot '../target/ocr-fixtures'))
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
[void][IO.Directory]::CreateDirectory($Output)
$lines = @(
    '保存后自动复制到剪贴板','开始截图  Ctrl+Alt+O','订单号 AX-7845  数量 32',
    'Release 2.6.1 (x64)','2026-03-18  09:45','开发文档与代码审查',
    'Ctrl+Shift+C','https://example.org/docs','修复窗口缩放和贴图穿透',
    'Build ID: 50491','立即同步并检查更新','延迟 120 ms',
    '预算审批已通过','项目进度  76%','Open file  Ctrl+N',
    'QA-4137  18:30','会议记录与任务分配','support@example.net',
    '取消操作  Esc','Price: $149.50','截图识别与提取文字',
    'F1  F3  Ctrl+S','v0.2.0 Windows x64','待确认  12 月 30 日'
)
$manifest = @()
foreach ($i in 0..($lines.Count-1)) {
    $text=$lines[$i]
    foreach ($variant in 0..3) {
        $size=@(12,14,16,20)[$variant]
        $weight=if($i%5 -eq 0){[Drawing.FontStyle]::Bold}else{[Drawing.FontStyle]::Regular}
        $family=if($text -match '[\u4e00-\u9fff]'){'Microsoft YaHei UI'}elseif($i%2){'Segoe UI'}else{'Consolas'}
        $font=[Drawing.Font]::new($family,$size,$weight,[Drawing.GraphicsUnit]::Pixel)
        $background=@('#FCFDFE','#202530','#F0F4F9','#191D27')[$variant]
        $ink=@('#2C3849','#F3F6FB','#738299','#CFDAEC')[$variant]
        $base=[Drawing.Bitmap]::new(520,70)
        $g=[Drawing.Graphics]::FromImage($base)
        $g.Clear([Drawing.ColorTranslator]::FromHtml($background))
        $g.TextRenderingHint=[Drawing.Text.TextRenderingHint]::ClearTypeGridFit
        $brush=[Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml($ink))
        $bounds=$g.MeasureString($text,$font)
        $g.DrawString($text,$font,$brush,6,6)
        $g.Dispose();$font.Dispose();$brush.Dispose()
        $region=[Drawing.Rectangle]::new(0,0,[int]$bounds.Width+13,[int]$bounds.Height+13)
        $image=$base.Clone($region,$base.PixelFormat)
        $name="sample-$i-$variant.png"
        $image.Save((Join-Path $Output $name),[Drawing.Imaging.ImageFormat]::Png)
        $image.Dispose();$base.Dispose()
        $manifest+="$name|$size|$text"
    }
}
$manifest|Set-Content -Encoding utf8NoBOM -LiteralPath (Join-Path $Output 'labels.txt')
"Generated $($manifest.Count) samples in $Output"
