# Compares two folders of screenshots pixel by pixel. Tooling for checking a
# refactor; lives in tools/ beside the sources.
#
#   powershell -ExecutionPolicy Bypass -File tools/diffshots.ps1 [-Before dir] [-After dir]
param(
    [string]$Before = "target/shots-before",
    [string]$After = "target/screenshots"
)

Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @"
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;

public static class ShotDiff {
    // {differing pixels, minX, minY, maxX, maxY}; -1 when the sizes differ.
    public static int[] Compare(string a, string b) {
        using (var x = new Bitmap(a))
        using (var y = new Bitmap(b)) {
            if (x.Width != y.Width || x.Height != y.Height)
                return new int[] { -1, x.Width, x.Height, y.Width, y.Height };
            var rect = new Rectangle(0, 0, x.Width, x.Height);
            var dx = x.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            var dy = y.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            int stride = Math.Abs(dx.Stride);
            int n = stride * x.Height;
            var bx = new byte[n];
            var by = new byte[n];
            Marshal.Copy(dx.Scan0, bx, 0, n);
            Marshal.Copy(dy.Scan0, by, 0, n);
            x.UnlockBits(dx);
            y.UnlockBits(dy);
            int count = 0, minX = Int32.MaxValue, minY = Int32.MaxValue, maxX = -1, maxY = -1;
            for (int j = 0; j < x.Height; j++) {
                int row = j * stride;
                for (int i = 0; i < x.Width; i++) {
                    int k = row + i * 4;
                    if (bx[k] != by[k] || bx[k + 1] != by[k + 1] || bx[k + 2] != by[k + 2]) {
                        count++;
                        if (i < minX) minX = i;
                        if (i > maxX) maxX = i;
                        if (j < minY) minY = j;
                        if (j > maxY) maxY = j;
                    }
                }
            }
            return new int[] { count, minX, minY, maxX, maxY };
        }
    }
}
"@

$identical = 0
Get-ChildItem $After -Filter *.png | Sort-Object Name | ForEach-Object {
    $other = Join-Path $Before $_.Name
    if (-not (Test-Path $other)) {
        "{0}: no picture to compare with" -f $_.Name
        return
    }
    $r = [ShotDiff]::Compare((Resolve-Path $other).Path, $_.FullName)
    if ($r[0] -eq 0) {
        $identical++
    } elseif ($r[0] -eq -1) {
        "{0}: SIZE {1}x{2} against {3}x{4}" -f $_.Name, $r[1], $r[2], $r[3], $r[4]
    } else {
        "{0}: {1} px differ, x {2}..{3}, y {4}..{5}" -f $_.Name, $r[0], $r[1], $r[3], $r[2], $r[4]
    }
}
$total = (Get-ChildItem $After -Filter *.png).Count
"{0} of {1} pictures identical" -f $identical, $total
