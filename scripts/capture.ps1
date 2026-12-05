param(
  [string]$Title = "AnyOS",
  [string]$Out = "D:\games\anyos\spike\logs\app.png",
  [string]$Process = "anyos"
)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class W32Cap {
  [DllImport("user32.dll")] public static extern IntPtr FindWindow(string c, string n);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
[W32Cap]::SetProcessDPIAware() | Out-Null
$h = [W32Cap]::FindWindow($null, $Title)
if ($h -eq [IntPtr]::Zero) {
  $p = Get-Process $Process -ErrorAction SilentlyContinue
  if ($p) { $h = $p.MainWindowHandle }
}
if ($h -eq [IntPtr]::Zero) { Write-Output "window not found"; exit 1 }

# Raise above every other window (foreground lock can block SetForegroundWindow).
$TOPMOST = [IntPtr](-1)
$NOTOPMOST = [IntPtr](-2)
$flags = 0x0001 -bor 0x0002 -bor 0x0040   # NOSIZE | NOMOVE | SHOWWINDOW
[W32Cap]::ShowWindow($h, 9) | Out-Null
[W32Cap]::SetWindowPos($h, $TOPMOST, 0, 0, 0, 0, $flags) | Out-Null
[W32Cap]::SetForegroundWindow($h) | Out-Null
Start-Sleep -Milliseconds 900

$r = New-Object W32Cap+RECT
[W32Cap]::GetWindowRect($h, [ref]$r) | Out-Null
$w = $r.Right - $r.Left
$ht = $r.Bottom - $r.Top
$bmp = New-Object System.Drawing.Bitmap $w, $ht
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($r.Left, $r.Top, 0, 0, $bmp.Size)
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()

[W32Cap]::SetWindowPos($h, $NOTOPMOST, 0, 0, 0, 0, $flags) | Out-Null
Write-Output "captured ${w}x${ht} -> $Out"
