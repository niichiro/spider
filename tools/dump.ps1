# Prints a region of a screenshot as characters: "#" for ink, "+" for the color asked for, "." for the rest.
#   powershell -ExecutionPolicy Bypass -File tools/dump.ps1 <png> <x0> <y0> <w> <h> <RRGGBB>
param([string]$Png, [int]$X0, [int]$Y0, [int]$W, [int]$H, [string]$Color)
Add-Type -AssemblyName System.Drawing
$bmp = [System.Drawing.Bitmap]::FromFile((Resolve-Path $Png).Path)
$r = [Convert]::ToInt32($Color.Substring(0,2),16); $g = [Convert]::ToInt32($Color.Substring(2,2),16); $b = [Convert]::ToInt32($Color.Substring(4,2),16)
for ($y = $Y0; $y -lt ($Y0 + $H); $y++) {
  $line = ""
  for ($x = $X0; $x -lt ($X0 + $W); $x++) {
    $p = $bmp.GetPixel($x, $y)
    if ([Math]::Abs([int]$p.R - $r) -le 3 -and [Math]::Abs([int]$p.G - $g) -le 3 -and [Math]::Abs([int]$p.B - $b) -le 3) { $line += "+" }
    elseif (([int]$p.R + [int]$p.G + [int]$p.B) -lt 700) { $line += "#" }
    else { $line += "." }
  }
  "{0,4} {1}" -f $y, $line
}
