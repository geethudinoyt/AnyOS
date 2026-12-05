param(
  [string]$Process = "anyos",
  [int]$ClickX = -1,
  [int]$ClickY = -1,
  [string]$Capture = "",
  [int]$Wait = 800
)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class UI {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr SetActiveWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr SetFocus(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int cx, int cy, uint f);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT p);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, IntPtr extra);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool attach);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
}
"@
[UI]::SetProcessDPIAware() | Out-Null
$p = Get-Process $Process -ErrorAction Stop
$h = $p.MainWindowHandle
if ($h -eq [IntPtr]::Zero) { throw "no main window" }

[UI]::ShowWindow($h, 9) | Out-Null
# ALT tap unlocks SetForegroundWindow for a background process.
[UI]::keybd_event(0x12, 0, 0, [IntPtr]::Zero)
[UI]::keybd_event(0x12, 0, 2, [IntPtr]::Zero)
Start-Sleep -Milliseconds 60

$fg = [UI]::GetForegroundWindow()
$fpid = 0
[UI]::GetWindowThreadProcessId($fg, [ref]$fpid) | Out-Null
$myThread = [UI]::GetCurrentThreadId()
$fgThread = [UI]::GetWindowThreadProcessId($fg, [ref]$fpid)
[UI]::AttachThreadInput($myThread, $fgThread, $true) | Out-Null
[UI]::BringWindowToTop($h) | Out-Null
[UI]::SetForegroundWindow($h) | Out-Null
[UI]::SetActiveWindow($h) | Out-Null
[UI]::AttachThreadInput($myThread, $fgThread, $false) | Out-Null
Start-Sleep -Milliseconds 350

$r = New-Object UI+RECT
[UI]::GetWindowRect($h, [ref]$r) | Out-Null
$w = $r.Right - $r.Left
$ht = $r.Bottom - $r.Top

if ($ClickX -ge 0 -and $ClickY -ge 0) {
  $px = $r.Left + $ClickX
  $py = $r.Top + $ClickY
  [UI]::SetCursorPos($px, $py) | Out-Null
  Start-Sleep -Milliseconds 150
  [UI]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 70
  [UI]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds $Wait
}

if ($Capture) {
  $bmp = New-Object System.Drawing.Bitmap $w, $ht
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $hdc = $g.GetHdc()
  [UI]::PrintWindow($h, $hdc, 2) | Out-Null
  $g.ReleaseHdc($hdc)
  $g.Dispose()
  $bmp.Save($Capture, [System.Drawing.Imaging.ImageFormat]::Png)
  $bmp.Dispose()
  "captured -> $Capture"
}

"window=${w}x${ht} fg=" + ([UI]::GetForegroundWindow() -eq $h)
