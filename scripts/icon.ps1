param([Parameter(Mandatory=$true)][string]$Path)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
# Draw the shared R / 中 monogram on the pixel grid at every shell size.
$strokes=Get-Content -LiteralPath "$PSScriptRoot\mark.txt" | Where-Object {$_ -and $_[0] -ne '#'}
$sizes=16,20,24,32,40,48,64,128,256
$images=foreach($s in $sizes) {
    $bmp=[Drawing.Bitmap]::new($s,$s)
    $g=[Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode='AntiAlias'
    $g.PixelOffsetMode='Half'
    $g.ScaleTransform($s/64,$s/64)
    $tile=[Drawing.Drawing2D.GraphicsPath]::new()
    $tile.AddArc(0,0,28,28,180,90)
    $tile.AddArc(36,0,28,28,270,90)
    $tile.AddArc(36,36,28,28,0,90)
    $tile.AddArc(0,36,28,28,90,90)
    $tile.CloseFigure()
    $paper=[Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(27,28,32))
    $g.FillPath($paper,$tile)
    $leg=[Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(255,69,76))
    for($i=0;$i -lt $strokes.Count;$i++) {
        $coords=[int[]]($strokes[$i].Split(' '))
        $stroke=[Drawing.Drawing2D.GraphicsPath]::new()
        for($j=0;$j -lt $coords.Length-2;$j+=6) {
            $stroke.AddBezier($coords[$j],$coords[$j+1],$coords[$j+2],$coords[$j+3],
                $coords[$j+4],$coords[$j+5],$coords[$j+6],$coords[$j+7])
        }
        $ink=if($i -eq $strokes.Count-1){$leg}else{[Drawing.Brushes]::White}
        $g.FillPath($ink,$stroke)
        $stroke.Dispose()
    }
    $stream=[IO.MemoryStream]::new()
    $bmp.Save($stream,[Drawing.Imaging.ImageFormat]::Png)
    ,$stream.ToArray()
    foreach($obj in $stream,$paper,$leg,$tile,$g,$bmp){$obj.Dispose()}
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
