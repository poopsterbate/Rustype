param([Parameter(Mandatory=$true)][string]$Path)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
# A vector 中 and insertion point on a rounded tile, drawn at each shell size.
$sizes=16,20,24,32,40,48,64,128,256
$images=foreach($s in $sizes) {
    $bmp=[Drawing.Bitmap]::new($s,$s)
    $g=[Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode='AntiAlias'
    $g.ScaleTransform($s/64,$s/64)
    $tile=[Drawing.Drawing2D.GraphicsPath]::new()
    $tile.AddArc(1,1,22,22,180,90)
    $tile.AddArc(41,1,22,22,270,90)
    $tile.AddArc(41,41,22,22,0,90)
    $tile.AddArc(1,41,22,22,90,90)
    $tile.CloseFigure()
    $paint=[Drawing.Drawing2D.LinearGradientBrush]::new([Drawing.Point]::new(0,0),[Drawing.Point]::new(64,64),[Drawing.Color]::FromArgb(28,151,169),[Drawing.Color]::FromArgb(21,80,167))
    $g.FillPath($paint,$tile)
    $line=[Drawing.Pen]::new([Drawing.Color]::White,5.5)
    $line.LineJoin='Round'
    $g.DrawRectangle($line,13,21,38,20)
    $g.DrawLine($line,32,11,32,53)
    $stream=[IO.MemoryStream]::new()
    $bmp.Save($stream,[Drawing.Imaging.ImageFormat]::Png)
    ,$stream.ToArray()
    foreach($obj in $stream,$paint,$line,$tile,$g,$bmp){$obj.Dispose()}
}
$writer=[IO.BinaryWriter]::new([IO.File]::Create($Path))
try {
    $writer.Write([uint16]0)
    $writer.Write([uint16]1)
    $writer.Write([uint16]$sizes.Count)
    $offset=6+16*$sizes.Count
    for($i=0;$i -lt $sizes.Count;$i++) {
        $n=[byte]($sizes[$i]%256)
        $writer.Write($n)
        $writer.Write($n)
        $writer.Write([uint16]0)
        $writer.Write([uint16]1)
        $writer.Write([uint16]32)
        $writer.Write([uint32]$images[$i].Length)
        $writer.Write([uint32]$offset)
        $offset+=$images[$i].Length
    }
    foreach($image in $images){$writer.Write([byte[]]$image)}
}finally{$writer.Dispose()}
