param([string]$In, [string]$Points)
# Prints "x,y: RRGGBB" for every "x,y" pair in the comma-separated list.
Add-Type -AssemblyName System.Drawing
$img = [System.Drawing.Bitmap]::FromFile($In)
foreach ($point in $Points.Split(',')) {
    $x, $y = $point.Split(' ') | ForEach-Object { [int]$_ }
    $c = $img.GetPixel($x, $y)
    "{0},{1}: {2:X2}{3:X2}{4:X2}" -f $x, $y, $c.R, $c.G, $c.B
}
