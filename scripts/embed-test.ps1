# Can a QEMU GL window be embedded inside the AnyOS window?
# Boots the VM with -display sdl,gl=on, reparents that window into the app,
# captures the screen, then restores and stops everything.
param([int]$BootSeconds = 55)

$ErrorActionPreference = "Continue"
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class W {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern IntPtr SetParent(IntPtr child, IntPtr parent);
  [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr h);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int t, bool repaint);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  public static IntPtr FindByTitle(string title) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      var sb = new StringBuilder(256);
      GetWindowText(h, sb, 256);
      if (sb.ToString().Contains(title)) { found = h; return false; }
      return true;
    }, IntPtr.Zero);
    return found;
  }
}
"@

$qemu = "C:\Program Files\qemu\qemu-system-x86_64.exe"
$vmDir = (Get-ChildItem "$env:APPDATA\AnyOS\vms" | Select-Object -First 1).FullName
$disk = Join-Path $vmDir "disk.qcow2"
$log = Join-Path $vmDir "embed.log"
$err = Join-Path $vmDir "embed.err"

$qargs = @(
  "-accel", "whpx,kernel-irqchip=on",
  "-cpu", "Skylake-Client-v4,hv-relaxed=on,hv-vapic=on,hv-spinlocks=0x1fff,hv-time=on",
  "-smp", "4,sockets=1,cores=4,threads=1",
  "-m", "4096", "-machine", "q35", "-drive",
  "file=$disk,if=virtio,format=qcow2,cache=writeback",
  "-device", "virtio-net-pci,netdev=n0",
  "-netdev", "user,id=n0",
  "-device", "virtio-vga-gl",
  "-display", "sdl,gl=on",
  "-serial", "file:$log",
  "-name", "AnyOSEmbed"
)

Write-Output "=== starting GL VM"
$proc = Start-Process -FilePath $qemu -ArgumentList $qargs -RedirectStandardError $err -PassThru
Start-Sleep $BootSeconds
if ($proc.HasExited) { Write-Output "QEMU exited: $($proc.ExitCode)"; Get-Content $err | Select-Object -Last 5; exit 1 }

$guest = [W]::FindByTitle("AnyOSEmbed")
Write-Output "=== guest window: $guest"
if ($guest -eq [IntPtr]::Zero) { Write-Output "no guest window"; Stop-Process -Id $proc.Id -Force; exit 1 }

$app = Get-Process anyos -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $app) { Write-Output "AnyOS window not found"; Stop-Process -Id $proc.Id -Force; exit 1 }
$hostHwnd = $app.MainWindowHandle
Write-Output "=== AnyOS window: $hostHwnd"

[void][W]::SetForegroundWindow($hostHwnd)
Start-Sleep 1
$cr = New-Object W+RECT
[void][W]::GetClientRect($hostHwnd, [ref]$cr)
$w = $cr.R - $cr.L
$h = $cr.B - $cr.T
Write-Output "app client: ${w}x${h}"

$before = [W]::GetParent($guest)
[void][W]::SetParent($guest, $hostHwnd)
Start-Sleep 1
[void][W]::MoveWindow($guest, 0, 44, $w, ($h - 44), $true)
Start-Sleep 2

$parent = [W]::GetParent($guest)
$vis = [W]::IsWindowVisible($guest)
$gr = New-Object W+RECT
[void][W]::GetWindowRect($guest, [ref]$gr)
Write-Output "=== parent before: $before  after: $parent  (host: $hostHwnd)"
Write-Output "=== child visible: $vis  rect: $($gr.L),$($gr.T) $($gr.R - $gr.L)x$($gr.B - $gr.T)"

# Whole-screen capture: the child window is native, so a webview screenshot
# would not show it.
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
$bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$bmp = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
$out = "D:\games\anyos\spike\logs\embed.png"
$bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $bmp.Dispose()
Write-Output "=== screenshot: $out"

# Give the child back to the desktop before killing it, so a failure cannot
# leave a window attached to a dead process.
[void][W]::SetParent($guest, [IntPtr]::Zero)
Start-Sleep 1
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
Write-Output "=== done"
