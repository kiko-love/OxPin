#Requires -Version 7
# Draw the OxPin viewfinder mark at each target resolution. No desktop access.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$ico=[IO.BinaryWriter]::new([IO.File]::Create("$PSScriptRoot/OxPin.ico"))
try {
    $sizes=16,24,32,48,64,128,256
    $ico.Write([uint16]0)
    $ico.Write([uint16]1)
    $ico.Write([uint16]$sizes.Count)
    $offset=6+16*$sizes.Count
    $payload=@()
    foreach($size in ($sizes+1024)) {
        $canvas=[Drawing.Bitmap]::new($size,$size)
        $g=[Drawing.Graphics]::FromImage($canvas)
        $g.SmoothingMode='AntiAlias'
        $g.ScaleTransform($size/128.0,$size/128.0)
        $path=[Drawing.Drawing2D.GraphicsPath]::new()
        $path.AddArc(3,3,58,58,180,90)
        $path.AddArc(67,3,58,58,270,90)
        $path.AddArc(67,67,58,58,0,90)
        $path.AddArc(3,67,58,58,90,90)
        $path.CloseFigure()
        $brush=[Drawing.Drawing2D.LinearGradientBrush]::new([Drawing.Rectangle]::new(0,0,128,128),[Drawing.Color]::FromArgb(255,172,56),[Drawing.Color]::FromArgb(255,110,12),60.0)
        $g.FillPath($brush,$path)
        $pen=[Drawing.Pen]::new([Drawing.Color]::White,8)
        $pen.StartCap=$pen.EndCap='Round'
        foreach($x in -1,1){foreach($y in -1,1){
            $g.DrawLine($pen,(64+$x*34),(64+$y*15),(64+$x*34),(64+$y*30))
            $g.DrawLine($pen,(64+$x*34),(64+$y*30),(64+$x*17),(64+$y*30))
        }}
        $g.DrawLine($pen,37,64,91,64)
        $g.Dispose();$pen.Dispose();$brush.Dispose();$path.Dispose()
        $png=[IO.MemoryStream]::new()
        $canvas.Save($png,[Drawing.Imaging.ImageFormat]::Png)
        $canvas.Dispose()
        $data=$png.ToArray();$png.Dispose()
        if($size -eq 1024){[IO.File]::WriteAllBytes("$PSScriptRoot/OxPin.png",$data);continue}
        $ico.Write([byte]($size%256));$ico.Write([byte]($size%256))
        $ico.Write([uint16]0);$ico.Write([uint16]1);$ico.Write([uint16]32)
        $ico.Write([uint32]$data.Length);$ico.Write([uint32]$offset)
        $payload+=,$data
        $offset+=$data.Length
    }
    foreach ($item in $payload) {$ico.Write([byte[]]$item)}
} finally {$ico.Dispose()}
