# Bands of a screenshot strip: where the dark things are, row by row.
# Tooling for placing the checks of the screenshot scenes; lives under
# part of the project sources
#
#   powershell -ExecutionPolicy Bypass -File tools/rows.ps1 <png> <x0> <x1> <y0> <y1>
#
# Prints one line per run of rows that has something darker than #e0e0e0:
# "first-last  darkest-row: count  x-extent", so that text lines and boxes
# can be told apart.
param(
    [string]$Png,
    [int]$X0,
    [int]$X1,
    [int]$Y0,
    [int]$Y1
)

Add-Type -AssemblyName System.Drawing
$path = (Resolve-Path $Png).Path
$bmp = [System.Drawing.Bitmap]::FromFile($path)
$bands = New-Object System.Collections.ArrayList
$open = $false
for ($y = $Y0; $y -lt $Y1; $y++) {
    $dark = 0
    $first = -1
    $last = -1
    for ($x = $X0; $x -lt $X1; $x++) {
        $p = $bmp.GetPixel($x, $y)
        $sum = [int]$p.R + [int]$p.G + [int]$p.B
        if ($sum -lt 672) {
            $dark++
            if ($first -lt 0) { $first = $x }
            $last = $x
        }
    }
    if ($dark -gt 0) {
        if ($open) {
            $band = $bands[$bands.Count - 1]
            $band[1] = $y
            if ($dark -gt $band[2]) { $band[2] = $dark; $band[3] = $first; $band[4] = $last }
            if ($first -lt $band[5]) { $band[5] = $first }
            if ($last -gt $band[6]) { $band[6] = $last }
        } else {
            [void]$bands.Add(@($y, $y, $dark, $first, $last, $first, $last))
            $open = $true
        }
    } else {
        $open = $false
    }
}
$bmp.Dispose()
foreach ($band in $bands) {
    Write-Output ("{0}-{1}  darkest {2} x {3}..{4}   extent {5}..{6}" -f $band[0], $band[1], $band[2], $band[3], $band[4], $band[5], $band[6])
}
