# Can a GL window present correctly as a top-level owned window positioned
# over the app? Child windows go black (D3D swap chain), owned windows should
# not. Boots QEMU, moves the window over the app's desktop area, captures.
param([int]$BootSeconds = 30)

$ErrorActionPreference = "Continue"
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class O {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint cmd);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr SetWindowLongPtr(IntPtr h, int index, IntPtr value);
  [DllImport("user32.dll", EntryPoint="GetWindowLongW")] public static extern int GetWindowLong(IntPtr h, int index);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int ht, bool repaint);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X,Y; }
  public static IntPtr Find(uint want) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h,l) => {
      uint pid; GetWindowThreadProcessId(h, out pid);
      if (pid == want) {
        var c = new StringBuilder(128); GetClassName(h, c, 128);
        if (c.ToString() == "SDL_app") { found = h; return false; }
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
"@

$qemu = "C:\Program Files\qemu\qemu-system-x86_64.exe"
$vmDir = (Get-ChildItem "$env:APPDATA\AnyOS\vms" | Where-Object { $_.Name -like "29e9afd4*" } | Select-Object -First 1).FullName
$disk = Join-Path $vmDir "disk.qcow2"
$err = Join-Path $vmDir "overlay.err"
$log = Join-Path $vmDir "overlay.log"
Remove-Item $err, $log -ErrorAction SilentlyContinue

$qargs = @(
  "-accel", "whpx,kernel-irqchip=on",
  "-cpu", "Skylake-Client-v4",
  "-smp", "4", "-m", "4096", "-machine", "q35",
  "-drive", "file=$disk,if=virtio,format=qcow2,cache=writeback",
  "-device", "virtio-rng-pci", "-device", "qemu-xhci", "-device", "usb-tablet",
  "-device", "virtio-vga-gl", "-display", "sdl,gl=on",
  "-serial", "file:$log", "-name", "AnyOSOverlay"
)
$env:SDL_WINDOWS_DPI_AWARENESS = "permonitorv2"
$proc = Start-Process -FilePath $qemu -ArgumentList $qargs -RedirectStandardError $err -PassThru
Write-Output "qemu pid=$($proc.Id)"
Start-Sleep $BootSeconds
if ($proc.HasExited) { Write-Output "qemu exited: $($proc.ExitCode)"; Get-Content $err | Select-Object -Last 5; exit 1 }

$app = Get-Process anyos -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $app) { Write-Output "app not running"; Stop-Process -Id $proc.Id -Force; exit 1 }
$hostHwnd = $app.MainWindowHandle

$guest = [IntPtr]::Zero
for ($i = 0; $i -lt 20; $i++) {
  $guest = [O]::Find($proc.Id)
  if ($guest -ne [IntPtr]::Zero) { break }
  Start-Sleep 1
}
Write-Output "guest=$guest app=$hostHwnd"
if ($guest -eq [IntPtr]::Zero) {
  Get-Content $err -ErrorAction SilentlyContinue | Select-Object -Last 4
  Stop-Process -Id $proc.Id -Force
  exit 1
}

# Owner (not parent) keeps it above the app and out of Alt+Tab while staying a
# top-level window, which is what D3D needs to keep presenting.
[void][O]::SetWindowLongPtr($guest, -8, $hostHwnd)   # GWLP_HWNDPARENT
$ex = [O]::GetWindowLong($guest, -20)                # GWL_EXSTYLE
[void][O]::SetWindowLongPtr($guest, -20, [IntPtr]($ex -bor 0x80))  # WS_EX_TOOLWINDOW

$r = New-Object O+RECT
[void][O]::GetClientRect($hostHwnd, [ref]$r)
$pt = New-Object O+POINT
[void][O]::ClientToScreen($hostHwnd, [ref]$pt)
# 44 CSS px toolbar, measured in physical pixels for a per-monitor window.
$bar = 66
[void][O]::MoveWindow($guest, $pt.X, ($pt.Y + $bar), ($r.R - $r.L), (($r.B - $r.T) - $bar), $true)
[void][O]::ShowWindow($guest, 5)

[O]::keybd_event(0x12,0,0,[UIntPtr]::Zero); [O]::keybd_event(0x12,0,2,[UIntPtr]::Zero)
[void][O]::SetForegroundWindow($hostHwnd)
Start-Sleep 3

Write-Output ("owner={0} parent={1} visible={2}" -f ([O]::GetWindow($guest, 4)), ([O]::GetParent($guest)), ([O]::IsWindowVisible($guest)))

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
$b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
$out = "D:\games\anyos\spike\logs\overlay.png"
$bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
Write-Output "saved $out"

Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
