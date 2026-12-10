# Regenerate the Windows icon and the RGBA pixels used by egui.
Add-Type -AssemblyName System.Drawing
$dir=Join-Path $PSScriptRoot '../assets'
[IO.Directory]::CreateDirectory($dir) | Out-Null
$b=[Drawing.Bitmap]::new(512,512)
$g=[Drawing.Graphics]::FromImage($b)
$g.SmoothingMode='AntiAlias'
function color($hex){[Drawing.ColorTranslator]::FromHtml("#$hex")}
function poly($hex,[int[]]$xy){
    $pts=for($i=0;$i -lt $xy.Length;$i+=2){[Drawing.Point]::new($xy[$i],$xy[$i+1])}
    $brush=[Drawing.SolidBrush]::new((color $hex))
    $g.FillPolygon($brush,[Drawing.Point[]]$pts)
    $brush.Dispose()
}
foreach($layer in @(@(4,'23180F'),@(12,'EDC477'),@(23,'75502C'),@(34,'D8A75B'),@(39,'171417'))){
    $a=[int]$layer[0];$z=512-$a;$c=94+[int]($a/2);$d=512-$c
    poly $layer[1] @($c,$a,$d,$a,$z,$c,$z,$d,$d,$z,$c,$z,$a,$d,$a,$c)
}
foreach($y in 70,442){
    poly 'BC8949' @(98,$y,256,($y-9),414,$y,256,($y+9))
    poly 'F3CD80' @(206,$y,256,($y-39),306,$y,256,($y+39))
    poly '821A18' @(215,$y,256,($y-31),297,$y,256,($y+31))
    poly 'F34A29' @(215,$y,256,($y-31),256,$y)
    poly 'BE271A' @(256,$y,297,$y,256,($y+31))
}
$path=[Drawing.Drawing2D.GraphicsPath]::new()
$font=[Drawing.FontFamily]::new('Times New Roman')
$path.AddString('PC',$font,1,300,[Drawing.PointF]::new(0,0),[Drawing.StringFormat]::GenericTypographic)
$r=$path.GetBounds()
$m=[Drawing.Drawing2D.Matrix]::new()
$m.Translate(62,137);$m.Scale((388/$r.Width),(238/$r.Height));$m.Translate(-$r.X,-$r.Y)
$path.Transform($m)
$g.DrawPath([Drawing.Pen]::new((color '593416'),9),$path)
$gold=[Drawing.Drawing2D.LinearGradientBrush]::new([Drawing.Point]::new(0,136),[Drawing.Point]::new(0,378),(color 'FFF0BA'),(color 'CE8739'))
$g.FillPath($gold,$path)
$g.DrawPath([Drawing.Pen]::new((color 'FFDA8C'),2),$path)
$g.Dispose()
$sizes=16,20,24,32,40,48,64,128,256
$images=foreach($n in $sizes){
    $img=[Drawing.Bitmap]::new($n,$n)
    $gfx=[Drawing.Graphics]::FromImage($img)
    $gfx.InterpolationMode='HighQualityBicubic'
    $gfx.PixelOffsetMode='HighQuality'
    $gfx.DrawImage($b,0,0,$n,$n)
    $gfx.Dispose()
    if($n -eq 64){
        $bytes=foreach($y in 0..63){foreach($x in 0..63){$p=$img.GetPixel($x,$y);$p.R;$p.G;$p.B;$p.A}}
        [IO.File]::WriteAllBytes((Join-Path $dir pc.rgba),[byte[]]$bytes)
    }
    $ms=[IO.MemoryStream]::new()
    $img.Save($ms,[Drawing.Imaging.ImageFormat]::Png)
    ,$ms.ToArray()
    $ms.Dispose();$img.Dispose()
}
$b.Dispose()
$w=[IO.BinaryWriter]::new([IO.File]::Create((Join-Path $dir pc.ico)))
try{
    $w.Write([uint16]0);$w.Write([uint16]1);$w.Write([uint16]$sizes.Count)
    $offset=6+16*$sizes.Count
    for($i=0;$i -lt $sizes.Count;$i++){
        $v=[byte]($sizes[$i]%256)
        $w.Write([byte[]]@($v,$v,0,0));$w.Write([uint16]1);$w.Write([uint16]32)
        $w.Write([uint32]$images[$i].Length);$w.Write([uint32]$offset)
        $offset+=$images[$i].Length
    }
    foreach($data in $images){$w.Write([byte[]]$data)}
}finally{$w.Dispose()}
