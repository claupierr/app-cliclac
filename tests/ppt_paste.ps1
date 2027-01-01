# Pastes each pilot variant into PowerPoint and shows what the .pptx contains.
param([Parameter(Mandatory)][string]$Out, [string[]]$Variants = @(
  'jpg-jfif','jpg-jfif_444','jpg-jfif-dib','jpg-dib-jfif','jpg-drop','jpg-jfif-drop','jpg-jfif-dib-drop',
  'jpg-drop-dib','png24-png','png8-png','png8-png-dib','webp-mime','webp-drop','webp-drop-dib'),
  [int[]]$Region = @(200,100,1600,900))
if ($Variants.Count -eq 1) { $Variants = $Variants[0] -split ',' }
Add-Type -AssemblyName System.IO.Compression.FileSystem
if (Get-Process POWERPNT -ErrorAction SilentlyContinue) { throw 'PowerPoint is open: close it before running this test.' }
New-Item -ItemType Directory -Force $Out | Out-Null
$pilot = Join-Path $PSScriptRoot '..\target\release\examples\pilot.exe'
$pp = New-Object -ComObject PowerPoint.Application
$pp.Visible = -1
try {
  foreach ($v in $Variants) {
    $info = & $pilot $v $Region[0] $Region[1] $Region[2] $Region[3] $Out
    $pres = $pp.Presentations.Add(-1)
    try {
      $null = $pres.Slides.Add(1, 12)
      $pp.ActiveWindow.View.GotoSlide(1)
      try { $pp.ActiveWindow.View.Paste() } catch { "{0,-20} PASTE REJECTED" -f $v; continue }
      $f = Join-Path $Out "$v.pptx"
      $pres.SaveAs($f)
    } finally { $pres.Saved = -1; $pres.Close() }
    $z = [IO.Compression.ZipFile]::OpenRead($f)
    $m = ($z.Entries | Where-Object FullName -like 'ppt/media/*' | ForEach-Object { "$($_.Name)=$($_.Length)" }) -join ' '
    $z.Dispose()
    "{0,-20} source: {1,-22} pptx: {2}" -f $v, $info, $m
  }
} finally { $pp.Quit(); $null = [Runtime.InteropServices.Marshal]::ReleaseComObject($pp) }
