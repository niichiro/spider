# Compares two folders of screenshots and reports the pixels that differ
# OUTSIDE the columns where a difference is expected: the sidebar (badges of
# the chats), the right edge of the window (the status of my own messages)
# and the time labels in bylines of the log.
#   powershell -ExecutionPolicy Bypass -File tools/unexplained.ps1 <before-dir> <after-dir>
param([string]$Before, [string]$After)
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @"
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
public static class Unexplained {
    // {count, minX, minY, maxX, maxY}
    public static int[] Compare(string a, string b) {
        using (var x = new Bitmap(a))
        using (var y = new Bitmap(b)) {
            if (x.Width != y.Width || x.Height != y.Height) return new int[] {-1, x.Width, x.Height, y.Width, y.Height};
            var w = x.Width; var h = x.Height;
            var rect = new Rectangle(0, 0, w, h);
            var dx = x.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            var dy = y.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            int stride = Math.Abs(dx.Stride);
            var bx = new byte[stride * h]; var by = new byte[stride * h];
            Marshal.Copy(dx.Scan0, bx, 0, bx.Length); Marshal.Copy(dy.Scan0, by, 0, by.Length);
            x.UnlockBits(dx); y.UnlockBits(dy);
            int right = w - 44;                 // the status of my own messages
            bool[] mask = new bool[w];
            for (int i = 0; i < 240; i++) mask[i] = true;               // the sidebar
            for (int i = 326; i < 402; i++) mask[i] = true;             // time labels of the log's bylines
            for (int i = right; i < w; i++) mask[i] = true;
            int count = 0, minX = w, minY = h, maxX = -1, maxY = -1;
            for (int yy = 0; yy < h; yy++) {
                int o = yy * stride;
                for (int xx = 0; xx < w; xx++) {
                    if (mask[xx]) continue;
                    int p = o + xx * 4, q = o + xx * 4;
                    if (bx[p] != by[q] || bx[p + 1] != by[q + 1] || bx[p + 2] != by[q + 2]) {
                        count++;
                        if (xx < minX) minX = xx; if (xx > maxX) maxX = xx;
                        if (yy < minY) minY = yy; if (yy > maxY) maxY = yy;
                    }
                }
            }
            if (count == 0) return new int[] {0, -1, -1, -1, -1};
            return new int[] {count, minX, minY, maxX, maxY};
        }
    }
}
"@
Get-ChildItem $Before -Filter *.png | Sort-Object Name | ForEach-Object {
    $other = Join-Path $After $_.Name
    if (Test-Path $other) {
        $r = [Unexplained]::Compare($_.FullName, (Resolve-Path $other).Path)
        "{0,-40} {1,6} px  x {2}..{3}  y {4}..{5}" -f $_.Name, $r[0], $r[1], $r[3], $r[2], $r[4]
    }
}
