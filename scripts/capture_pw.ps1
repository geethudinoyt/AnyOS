param(
  [string]$Out = "D:\games\anyos\spike\logs\app.png",
  [string]$Process = "anyos"
)
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
using System.Collections.Generic;
public class PW {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  public delegate bool EnumProc(IntPtr h, IntPtr l);

  public static List<IntPtr> ByPid(uint want) {
    var found = new List<IntPtr>();
    EnumWindows((h, l) => {
      uint pid; GetWindowThreadProcessId(h, out pid);
      if (pid == want && IsWindowVisible(h)) found.Add(h);
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
"@
[PW]::SetProcessDPIAware() | Out-Null
$p = Get-Process $Process -ErrorAction Stop

# The app window is not necessarily MainWindowHandle (Tauri may own several
# top-level windows). Pick the largest visible window owned by the process.
$best = [IntPtr]::Zero; $bestArea = 0
foreach ($h in [PW]::ByPid([uint32]$p.Id)) {
  $r0 = New-Object PW+RECT
  [PW]::GetWindowRect($h, [ref]$r0) | Out-Null
  $area = ($r0.Right - $r0.Left) * ($r0.Bottom - $r0.Top)
  if ($area -gt $bestArea) { $bestArea = $area; $best = $h }
}
if ($best -eq [IntPtr]::Zero) { throw "no visible window for $Process" }

# A minimized window cannot be captured by PrintWindow.
if ([PW]::IsIconic($best)) {
  [PW]::ShowWindow($best, 9) | Out-Null   # SW_RESTORE
  Start-Sleep -Milliseconds 700
}

$r = New-Object PW+RECT
[PW]::GetWindowRect($best, [ref]$r) | Out-Null
$w = $r.Right - $r.Left
$ht = $r.Bottom - $r.Top
$bmp = New-Object System.Drawing.Bitmap $w, $ht
$g = [System.Drawing.Graphics]::FromImage($bmp)
$hdc = $g.GetHdc()
$ok = [PW]::PrintWindow($best, $hdc, 2)
$g.ReleaseHdc($hdc)
$g.Dispose()
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
"printwindow=$ok ${w}x${ht} hwnd=$best"
