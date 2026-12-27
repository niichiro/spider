# Where two pictures differ: per band of rows, how many pixels and between which x.
#   powershell -ExecutionPolicy Bypass -File tools/diffrows.ps1 <before.png> <after.png> [min-count]
param([string]$Before, [string]$After, [int]$Min = 1)
Add-Type -AssemblyName System.Drawing
$a = [System.Drawing.Bitmap]::FromFile((Resolve-Path $Before).Path)
$b = [System.Drawing.Bitmap]::FromFile((Resolve-Path $After).Path)
if ($a.Width -ne $b.Width -or $a.Height -ne $b.Height) { "sizes: $($a.Width)x$($a.Height) vs $($b.Width)x$($b.Height)"; exit }
$open = $false; $first = 0; $sum = 0; $left = 99999; $right = -1
for ($y = 0; $y -lt $a.Height; $y++) {
  $count = 0; $f = -1; $l = -1
  for ($x = 0; $x -lt $a.Width; $x++) {
    $p = $a.GetPixel($x, $y); $q = $b.GetPixel($x, $y)
    if ($p.R -ne $q.R -or $p.G -ne $q.G -or $p.B -ne $q.B) { $count++; if ($f -lt 0) { $f = $x }; $l = $x }
  }
  if ($count -ge $Min) {
    if (-not $open) { $open = $true; $first = $y; $sum = 0; $left = 99999; $right = -1 }
    $sum += $count; if ($f -lt $left) { $left = $f }; if ($l -gt $right) { $right = $l }
  } elseif ($open) { "y {0}-{1}: {2} px, x {3}-{4}" -f $first, ($y - 1), $sum, $left, $right; $open = $false }
}
if ($open) { "y {0}-{1}: {2} px, x {3}-{4}" -f $first, ($a.Height - 1), $sum, $left, $right }
