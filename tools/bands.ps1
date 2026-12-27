# Differing pixels between two pictures inside row bands, for a list of files.
#   powershell -ExecutionPolicy Bypass -File tools/bands.ps1 <before-dir> <after-dir> <y0,y1;y0,y1;...> <file names...>
param([string]$Before, [string]$After, [string]$Bands, [string]$Names)
Add-Type -AssemblyName System.Drawing
$ranges = $Bands.Split(';') | ForEach-Object { ,($_.Split(',') | ForEach-Object { [int]$_ }) }
foreach ($name in $Names.Split(",")) {
  $a = [System.Drawing.Bitmap]::FromFile((Resolve-Path (Join-Path $Before $name)).Path)
  $b = [System.Drawing.Bitmap]::FromFile((Resolve-Path (Join-Path $After $name)).Path)
  $out = @()
  foreach ($r in $ranges) {
    $count = 0
    for ($y = $r[0]; $y -lt $r[1]; $y++) { for ($x = 0; $x -lt $a.Width; $x += 1) {
      $p = $a.GetPixel($x, $y); $q = $b.GetPixel($x, $y)
      if ($p.R -ne $q.R -or $p.G -ne $q.G -or $p.B -ne $q.B) { $count++ }
    } }
    $out += ("y {0}-{1}: {2}" -f $r[0], ($r[1] - 1), $count)
  }
  "{0,-34} {1}" -f $name, ($out -join '   ')
}
