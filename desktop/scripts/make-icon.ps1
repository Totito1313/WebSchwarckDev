# Hace el icono de Windows del escritorio (`schwarck.ico`) a partir del icono del estudio, el mismo
# de la app del teléfono (`mobile/assets/images/icon.png`, la «S» con degradado sobre fondo oscuro).
#
# Lleva diez tamaños, de 16 a 256 px, en un cuadrado con las esquinas redondeadas. En los pequeños
# la «S» se acerca un poco para que se lea en la barra de tareas y en el Explorador. Hasta 64 px van
# como mapa de bits de 32 bits y los grandes en PNG, como pide Windows.
#
# Solo hace falta volver a ejecutarlo si cambia el icono del estudio:
#   & ".\desktop\scripts\make-icon.ps1"

$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$src = Join-Path $root "mobile\assets\images\icon.png"
$dest = Join-Path $root "desktop\crates\schwarck-desktop\resources\schwarck.ico"

Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Runtime.InteropServices;

public static class SchwarckIcon {
    // Cuánto se recorta del borde del original en cada tamaño (la «S» ocupa la mitad del cuadrado).
    static float Crop(int size) {
        if (size <= 24) return 0.15f;
        if (size <= 48) return 0.10f;
        return 0.06f;
    }

    static Bitmap Render(Bitmap source, int size) {
        var bmp = new Bitmap(size, size, PixelFormat.Format32bppArgb);
        float crop = Crop(size) * source.Width;
        var from = new RectangleF(crop, crop, source.Width - 2 * crop, source.Height - 2 * crop);
        using (var scaled = new Bitmap(size, size, PixelFormat.Format32bppArgb)) {
            using (var g = Graphics.FromImage(scaled)) {
                g.InterpolationMode = InterpolationMode.HighQualityBicubic;
                g.PixelOffsetMode = PixelOffsetMode.HighQuality;
                g.CompositingQuality = CompositingQuality.HighQuality;
                using (var attrs = new ImageAttributes()) {
                    attrs.SetWrapMode(WrapMode.TileFlipXY);
                    g.DrawImage(source, new Rectangle(0, 0, size, size), from.X, from.Y, from.Width, from.Height, GraphicsUnit.Pixel, attrs);
                }
            }
            // Esquinas redondeadas con el borde suavizado: se pinta el cuadrado como textura.
            using (var g = Graphics.FromImage(bmp))
            using (var brush = new TextureBrush(scaled))
            using (var path = new GraphicsPath()) {
                g.SmoothingMode = SmoothingMode.AntiAlias;
                g.PixelOffsetMode = PixelOffsetMode.HighQuality;
                float r = Math.Max(2f, size * 0.2f);
                float d = r * 2f;
                path.AddArc(0, 0, d, d, 180, 90);
                path.AddArc(size - d, 0, d, d, 270, 90);
                path.AddArc(size - d, size - d, d, d, 0, 90);
                path.AddArc(0, size - d, d, d, 90, 90);
                path.CloseFigure();
                g.FillPath(brush, path);
            }
        }
        return bmp;
    }

    static byte[] Png(Bitmap bmp) {
        using (var ms = new MemoryStream()) {
            bmp.Save(ms, ImageFormat.Png);
            return ms.ToArray();
        }
    }

    // Un icono clásico: cabecera BITMAPINFOHEADER, los píxeles BGRA de abajo arriba y la máscara AND vacía.
    static byte[] Dib(Bitmap bmp) {
        int s = bmp.Width;
        var data = bmp.LockBits(new Rectangle(0, 0, s, s), ImageLockMode.ReadOnly, PixelFormat.Format32bppArgb);
        var rows = new byte[s * s * 4];
        try {
            for (int y = 0; y < s; y++) Marshal.Copy(data.Scan0 + y * data.Stride, rows, (s - 1 - y) * s * 4, s * 4);
        } finally {
            bmp.UnlockBits(data);
        }
        int maskRow = ((s + 31) / 32) * 4;
        using (var ms = new MemoryStream())
        using (var w = new BinaryWriter(ms)) {
            w.Write(40); w.Write(s); w.Write(s * 2); w.Write((short)1); w.Write((short)32);
            w.Write(0); w.Write(rows.Length + maskRow * s); w.Write(0); w.Write(0); w.Write(0); w.Write(0);
            w.Write(rows);
            w.Write(new byte[maskRow * s]);
            return ms.ToArray();
        }
    }

    public static void Make(string src, string dest, int[] sizes) {
        var images = new List<byte[]>();
        using (var source = new Bitmap(src)) {
            foreach (int size in sizes) {
                using (var bmp = Render(source, size)) images.Add(size >= 128 ? Png(bmp) : Dib(bmp));
            }
        }
        using (var fs = File.Create(dest))
        using (var w = new BinaryWriter(fs)) {
            w.Write((short)0); w.Write((short)1); w.Write((short)sizes.Length);
            int offset = 6 + 16 * sizes.Length;
            for (int i = 0; i < sizes.Length; i++) {
                byte side = (byte)(sizes[i] >= 256 ? 0 : sizes[i]);
                w.Write(side); w.Write(side); w.Write((byte)0); w.Write((byte)0);
                w.Write((short)1); w.Write((short)32); w.Write(images[i].Length); w.Write(offset);
                offset += images[i].Length;
            }
            foreach (var img in images) w.Write(img);
        }
    }
}
"@

New-Item -ItemType Directory -Force (Split-Path $dest) | Out-Null
[SchwarckIcon]::Make($src, $dest, [int[]](16, 20, 24, 32, 40, 48, 64, 96, 128, 256))
$fi = Get-Item $dest
Write-Output "Icono OK: $($fi.FullName) ($([math]::Round($fi.Length / 1KB, 1)) KB)"
