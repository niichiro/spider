# Bands of rows where two pictures differ. For each band: how many pixels,
# between which x, and how many of them lie in the zones unexplained.ps1
# masks (the sidebar, the time labels of the log, the right edge).
#   powershell -ExecutionPolicy Bypass -File diffbands.ps1 <before-dir> <after-dir>
param([string]$Before, [string]$After)
Add-Type -AssemblyName System.Drawing
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @"
using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Text;
public static class DiffBands {
    public static string Compare(string a, string b) {
        using (var x = new Bitmap(a))
        using (var y = new Bitmap(b)) {
            if (x.Width != y.Width || x.Height != y.Height) return "sizes differ";
            var w = x.Width; var h = x.Height;
            var rect = new Rectangle(0, 0, w, h);
            var dx = x.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            var dy = y.LockBits(rect, ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
            int stride = Math.Abs(dx.Stride);
            var bx = new byte[stride * h]; var by = new byte[stride * h];
            Marshal.Copy(dx.Scan0, bx, 0, bx.Length); Marshal.Copy(dy.Scan0, by, 0, by.Length);
            x.UnlockBits(dx); y.UnlockBits(dy);
            int right = w - 44;
            var sb = new StringBuilder();
            int first = -1, sum = 0, hidden = 0, left = w, rightmost = -1, lastRow = -1;
            for (int yy = 0; yy <= h; yy++) {
                int count = 0, inMask = 0, f = -1, l = -1;
                if (yy < h) {
                    int o = yy * stride;
                    for (int xx = 0; xx < w; xx++) {
                        int p = o + xx * 4;
                        if (bx[p] != by[p] || bx[p + 1] != by[p + 1] || bx[p + 2] != by[p + 2]) {
                            count++;
                            if (xx < 240 || (xx >= 326 && xx < 402) || xx >= right) inMask++;
                            if (f < 0) f = xx;
                            l = xx;
                        }
                    }
                }
                if (count > 0) {
                    if (first < 0) { first = yy; sum = 0; hidden = 0; left = w; rightmost = -1; }
                    sum += count; hidden += inMask;
                    if (f < left) left = f;
                    if (l > rightmost) rightmost = l;
                    lastRow = yy;
                } else if (first >= 0) {
                    sb.AppendLine(string.Format("y {0}-{1}: {2} px (masked {3}), x {4}-{5}", first, lastRow, sum, hidden, left, rightmost));
                    first = -1;
                }
            }
            return sb.ToString();
        }
    }
}
"@
Get-ChildItem $Before -Filter *.png | Sort-Object Name | ForEach-Object {
    $other = Join-Path $After $_.Name
    if (Test-Path $other) {
        $bands = [DiffBands]::Compare($_.FullName, (Resolve-Path $other).Path)
        $name = $_.Name.Substring(0, $_.Name.Length - 4)
        if ($bands -eq "") { "{0,-44} same" -f $name }
        else { $bands -split "`r?`n" | Where-Object { $_ -ne "" } | ForEach-Object { "{0,-44} {1}" -f $name, $_ } }
    }
}
