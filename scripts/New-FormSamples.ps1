#Requires -Version 7
# Deterministic, separate from OCR's development labels. No user data.
[CmdletBinding()]
param([string]$Output = (Join-Path $PWD 'target/form-corpus'), [switch]$CjkFont, [switch]$Bilingual)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
$dir=$Output
[void][IO.Directory]::CreateDirectory($dir)
$rand=[Random]::new(850491)
foreach($n in 0..199){
    $kind=$n%5
    $width=166+$rand.Next(0,26)
    $rh=41+$rand.Next(0,9)
    $bmp=[Drawing.Bitmap]::new(3*$width+16,3*$rh+16)
    $g=[Drawing.Graphics]::FromImage($bmp)
    $g.Clear([Drawing.Color]::White)
    $g.TextRenderingHint=[Drawing.Text.TextRenderingHint]::AntiAliasGridFit
    $font=[Drawing.Font]::new(@('Segoe UI','Arial')[$n%2],(17+$rand.Next(0,5)),[Drawing.FontStyle]::Regular,[Drawing.GraphicsUnit]::Pixel)
    $han=$null
    if ($kind -eq 4 -and ($CjkFont -or $Bilingual)) {
        $han=[Drawing.Font]::new('Microsoft YaHei UI',$font.Size,[Drawing.FontStyle]::Regular,[Drawing.GraphicsUnit]::Pixel)
        if ($han.FontFamily.GetName(1033) -ne 'Microsoft YaHei UI') { throw 'Missing Chinese font' }
    }
    $pen=[Drawing.Pen]::new([Drawing.Color]::FromArgb(135,151,169),1)
    if($kind -ne 1){
        foreach($i in 0..3){
            $x=8+$i*$width
            $y=8+$i*$rh
            $from=if($kind -eq 3 -and $i -eq 2){8+$rh}else{8}
            $g.DrawLine($pen,$x,$from,$x,(8+3*$rh))
            $g.DrawLine($pen,8,$y,(8+3*$width),$y)
        }
    }
    $labels=@('Code','Region','Total',('00'+$rand.Next(130,980)), 'North',($rand.Next(10,900).ToString()+'.25'),('00'+$rand.Next(130,980)),'West',($rand.Next(10,900).ToString()+'.80'))
    if($kind -eq 2){$labels[4]=''}
    if($kind -eq 3){$labels[1]='Summary';$labels[2]=''}
    if($kind -eq 4){$labels[1]='地区';$labels[2]='金额';$labels[4]='上海';$labels[7]='北京'}
    if ($Bilingual -and $kind -eq 4) {
        # Same-cell script boundaries, part codes, leading zeros and decimals.
        $i=[int][Math]::Floor($n/5)
        $labels[0]=@('订单 ID','批次 No','项目 Code','商品 SKU')[$i%4]
        $labels[1]=@('仓库','分区','收件地','城市')[$i%4]
        $labels[2]=@('总计 USD','金额 CNY','单价 RMB','总额 EUR')[$i%4]
        $labels[3]='A-'+$labels[3]
        $labels[4]=@('杭州 A3','上海 B2','苏州 K6','成都 D9','武汉 T5')[$i%5]
        $labels[6]='B-'+$labels[6]
        $labels[7]=@('北京 C1','深圳 E4','南京 F7','重庆 G8','广州 P2')[$i%5]
    }
    foreach($j in 0..8){
        $a=20+($j%3)*$width
        $b=15+[Math]::Floor($j/3)*$rh
        $face=if ($han -and $labels[$j] -match '[\u3400-\u9fff]') {$han} else {$font}
        $g.DrawString($labels[$j],$face,[Drawing.Brushes]::Black,[float]$a,[float]$b)
    }
    $bmp.Save("$dir/$n.png",[Drawing.Imaging.ImageFormat]::Png)
    [IO.File]::WriteAllLines("$dir/$n.txt",[string[]]$labels)
    if ($han) {$han.Dispose()}
    $font.Dispose(); $pen.Dispose(); $g.Dispose(); $bmp.Dispose()
}
