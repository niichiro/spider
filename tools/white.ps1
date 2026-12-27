# Rows of a screenshot that hold near-white pixels in a strip, as runs.
#   powershell -ExecutionPolicy Bypass -File tools/white.ps1 <png> <x0> <x1> <y0> <y1>
param([string]$Png, [int]$X0, [int]$X1, [int]$Y0, [int]$Y1)
Add-Type -AssemblyName System.Drawing
$bmp = [System.Drawing.Bitmap]::FromFile((Resolve-Path $Png).Path)
$open = $false; $first = 0; $max = 0; $left = 9999; $right = -1
for ($y = $Y0; $y -lt $Y1; $y++) {
    $count = 0; $f = -1; $l = -1
    for ($x = $X0; $x -lt $X1; $x++) {
        $p = $bmp.GetPixel($x, $y)
        if ([int]$p.R -gt 240 -and [int]$p.G -gt 240 -and [int]$p.B -gt 240) {
            $count++
            if ($f -lt 0) { $f = $x }
            $l = $x
        }
    }
    if ($count -gt 0) {
        if (-not $open) { $open = $true; $first = $y; $max = 0; $left = 9999; $right = -1 }
        if ($count -gt $max) { $max = $count }
        if ($f -lt $left) { $left = $f }
        if ($l -gt $right) { $right = $l }
    } elseif ($open) {
        "{0}-{1}  most:{2}  x:{3}-{4}" -f $first, ($y - 1), $max, $left, $right
        $open = $false
    }
}
if ($open) { "{0}-{1}  most:{2}  x:{3}-{4}" -f $first, ($Y1 - 1), $max, $left, $right }
