param([string]$Before, [string]$After, [int]$X, [int]$Y, [int]$W, [int]$H, [int]$Scale = 4, [string]$Out)
# The same rectangle of two pictures side by side, scaled up by whole pixels
# with a red line between them: before | after.
Add-Type -AssemblyName System.Drawing
$gap = 6
$bmp = New-Object System.Drawing.Bitmap (($W * $Scale) * 2 + $gap), ($H * $Scale)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
$g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
$g.Clear([System.Drawing.Color]::Red)
$dst = New-Object System.Drawing.Rectangle 0, 0, ($W * $Scale), ($H * $Scale)
$src = New-Object System.Drawing.Rectangle $X, $Y, $W, $H
$i = 0
foreach ($in in @($Before, $After)) {
    $img = [System.Drawing.Bitmap]::FromFile($in)
    $dst.X = $i * (($W * $Scale) + $gap)
    $g.DrawImage($img, $dst, $src, [System.Drawing.GraphicsUnit]::Pixel)
    $img.Dispose()
    $i++
}
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
"saved $Out"
