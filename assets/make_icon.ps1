# Dessine cliclac.ico d'apres l'icone Material "photo_camera" (Google, Apache 2.0).
Add-Type -AssemblyName System.Drawing
$sizes = 16,20,24,32,40,48,64,256
$pngs = foreach ($s in $sizes) {
  $b = New-Object Drawing.Bitmap $s,$s
  $g = [Drawing.Graphics]::FromImage($b); $g.SmoothingMode='AntiAlias'; $g.PixelOffsetMode='HighQuality'
  # Trace sur une grille de 24 ; la zone utile (2..22) remplit l'icone.
  $g.ScaleTransform($s/21, $s/21); $g.TranslateTransform(-1.5, -1.5)
  $p = New-Object Drawing.Drawing2D.GraphicsPath; $p.FillMode='Alternate'
  $p.AddLine(9,2,7.17,4); $p.AddLine(7.17,4,4,4); $p.AddArc(2,4,4,4,270,-90)
  $p.AddArc(2,16,4,4,180,-90); $p.AddArc(18,16,4,4,90,-90); $p.AddArc(18,4,4,4,0,-90)
  $p.AddLine(20,4,16.83,4); $p.AddLine(16.83,4,15,2); $p.CloseFigure()
  $p.AddEllipse(7,7,10,10); $p.AddEllipse(8.8,8.8,6.4,6.4)
  $g.FillPath((New-Object Drawing.SolidBrush ([Drawing.Color]::FromArgb(0x42,0xA5,0xF5))), $p)
  $m = New-Object IO.MemoryStream; $b.Save($m,[Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $b.Dispose()
  ,$m.ToArray()
}
$w = New-Object IO.BinaryWriter ([IO.File]::Create("$PSScriptRoot\cliclac.ico"))
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count); $o = 6+16*$sizes.Count
for ($i=0; $i -lt $sizes.Count; $i++) {
  $d = [byte]($sizes[$i] % 256); $w.Write($d); $w.Write($d); $w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]32)
  $w.Write([uint32]$pngs[$i].Length); $w.Write([uint32]$o); $o += $pngs[$i].Length }
$pngs | ForEach-Object { $w.Write([byte[]]$_) }; $w.Close()
