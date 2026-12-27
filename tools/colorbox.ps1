# Where the pixels of one color are in a region: "y: x0-x1 (count)" per row that has them.
#   powershell -ExecutionPolicy Bypass -File tools/colorbox.ps1 <png> <x0> <y0> <w> <h> <RRGGBB>
param([string]$Png, [int]$X0, [int]$Y0, [int]$W, [int]$H, [string]$Color)
Add-Type -AssemblyName System.Drawing
$bmp = [System.Drawing.Bitmap]::FromFile((Resolve-Path $Png).Path)
$r = [Convert]::ToInt32($Color.Substring(0,2),16); $g = [Convert]::ToInt32($Color.Substring(2,2),16); $b = [Convert]::ToInt32($Color.Substring(4,2),16)
$total = 0; $first = -1; $last = -1; $left = 99999; $right = -1
for ($y = $Y0; $y -lt ($Y0 + $H); $y++) {
  $row = 0; $f = -1; $l = -1
  for ($x = $X0; $x -lt ($X0 + $W); $x++) {
    $p = $bmp.GetPixel($x, $y)
    if ([Math]::Abs([int]$p.R - $r) -le 3 -and [Math]::Abs([int]$p.G - $g) -le 3 -and [Math]::Abs([int]$p.B - $b) -le 3) {
      $row++; if ($f -lt 0) { $f = $x }; $l = $x
    }
  }
  if ($row -gt 0) {
    "y {0}: x {1}-{2} ({3})" -f $y, $f, $l, $row
    $total += $row; if ($first -lt 0) { $first = $y }; $last = $y; if ($f -lt $left) { $left = $f }; if ($l -gt $right) { $right = $l }
  }
}
"total {0}, rows {1}-{2}, x {3}-{4}" -f $total, $first, $last, $left, $right
