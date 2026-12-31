#Requires -Version 7
# Draw only these strings for pixel-identical tests on hosts without CJK fonts.
[CmdletBinding()]
param([string]$Output = (Join-Path $PSScriptRoot '../target/ocr-mixed'),[switch]$Additional)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
[void][IO.Directory]::CreateDirectory($Output)
$cases = @(
    '构建成功 Build 8061','同步至 Cloud Drive','可用空间 43.8 GB',
    '支付金额 CNY 128.60','通知中心 Inbox (8)','切换标签 Ctrl+Tab',
    'USB 连接已断开','会议室 B-12 已预订','工单状态 P1 Critical',
    '更新日志 v3.8.12','导出为 report_07.pdf','色值 HEX #26A98E',
    '上传进度 87% 完成','刷新 F5 继续','管理员 QA-Team',
    '联系人 dev@example.org','当前分支 feature/login','请求耗时 85 ms',
    '网络 Wi-Fi 6E','接口返回 HTTP 204','按 Alt+Enter 全屏',
    '日历 Tue 08:45','开启 GPU 加速','导入 CSV 表格',
    '运行环境 Windows 11~应用版本 2.3.8~状态 Ready',
    '订单编号 DK-5130~总计 USD 37.20~已发送至 user@example.org',
    '本地模式 Offline~下载队列 5 items~缓存大小 283 MB',
    '代码审查 Review~合并分支 develop~测试通过 42/42'
)
if ($Additional) {
    $cases=@(
        '余额 USD 920.05','费用 EUR 1,240.00','预估 CNY 94.80','实付 HKD 0.99',
        '退款 USD 16.02','合计 CNY 602.50','价格 GBP 70.30','运费 CNY 7.00',
        '批次 A0128','编号 RK-0042','订单 ID000726','编号 QA73918',
        '工单 PR-008','版本 v1.07.4','预订 R02104','物流 SF502917',
        '窗口Window12','试用Pro版','任务DevTools','连接USB3',
        '恢复WiFi网络','导出PNG图片','开发者API入口','本机OCR识别'
    )
}
$sheet=[Drawing.Bitmap]::new(560,8600)
$g=[Drawing.Graphics]::FromImage($sheet)
$g.Clear([Drawing.Color]::White)
$meta=@()
$y=0
foreach ($label in $cases) {
    $text=$label.Replace([char]'~',[char]10)
    $index=[int]($meta.Count/4)
    foreach ($variant in 0..3) {
        $size=@(12,14,16,20)[$variant]
        $weight=if($index%4 -eq 0){[Drawing.FontStyle]::Bold}else{[Drawing.FontStyle]::Regular}
        $face=@('Microsoft YaHei UI','Microsoft YaHei','Microsoft YaHei UI','Microsoft YaHei')[$variant]
        $font=[Drawing.Font]::new($face,$size,$weight,[Drawing.GraphicsUnit]::Pixel)
        if ($font.FontFamily.GetName(1033) -ne $face) { throw "Missing typeface $face" }
        $g.TextRenderingHint=if ($variant -eq 2) {[Drawing.Text.TextRenderingHint]::AntiAliasGridFit} else {[Drawing.Text.TextRenderingHint]::ClearTypeGridFit}
        $bounds=$g.MeasureString($text,$font)
        $w=[int]$bounds.Width+18
        $h=[int]$bounds.Height+16
        if ($w -gt $sheet.Width -or $y+$h -gt $sheet.Height) { throw 'Sheet overflow' }
        $paper=[Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml(@('#FFFFFF','#131920','#F1F4F9','#2B3142')[$variant]))
        $brush=[Drawing.SolidBrush]::new([Drawing.ColorTranslator]::FromHtml(@('#122639','#E1E7F6','#77829A','#DBECFF')[$variant]))
        $g.FillRectangle($paper,0,$y,$w,$h)
        $g.DrawString($text,$font,$brush,8,$y+8)
        $font.Dispose();$brush.Dispose();$paper.Dispose()
        $meta+="$size|$y|$w|$h|$label"
        $y+=$h
    }
}
$g.Dispose()
$crop=$sheet.Clone([Drawing.Rectangle]::new(0,0,$sheet.Width,$y),$sheet.PixelFormat)
$crop.Save((Join-Path $Output 'mixed.png'),[Drawing.Imaging.ImageFormat]::Png)
$crop.Dispose();$sheet.Dispose()
$meta|Set-Content -Encoding utf8NoBOM -LiteralPath (Join-Path $Output 'mixed.txt')
"Rendered $($meta.Count) synthetic cases"
