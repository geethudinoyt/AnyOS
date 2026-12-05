param(
  [int]$X,
  [int]$Y,
  [string]$Process = "anyos",
  [int]$Wait = 700
)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class W32Click {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
[W32Click]::SetProcessDPIAware() | Out-Null
$p = Get-Process $Process -ErrorAction Stop
[W32Click]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
Start-Sleep -Milliseconds 250
$r = New-Object W32Click+RECT
[W32Click]::GetWindowRect($p.MainWindowHandle, [ref]$r) | Out-Null
$px = $r.Left + $X
$py = $r.Top + $Y
[W32Click]::SetCursorPos($px, $py) | Out-Null
Start-Sleep -Milliseconds 120
[W32Click]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
Start-Sleep -Milliseconds 60
[W32Click]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
Start-Sleep -Milliseconds $Wait
"clicked $X,$Y -> $px,$py"
