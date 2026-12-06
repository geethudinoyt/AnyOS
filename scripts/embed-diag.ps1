# Diagnose why SetParent fails: list QEMU's windows, classes, DPI contexts.
param([int]$BootSeconds = 45)

$ErrorActionPreference = "Continue"
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class D {
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetParent(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr SetParent(IntPtr c, IntPtr p);
  [DllImport("user32.dll")] public static extern IntPtr GetWindowDpiAwarenessContext(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetAwarenessFromDpiAwarenessContext(IntPtr c);
  [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("kernel32.dll")] public static extern uint GetLastError();
  public static string Describe(IntPtr h) {
    var t = new StringBuilder(256); GetWindowText(h, t, 256);
    var c = new StringBuilder(256); GetClassName(h, c, 256);
    uint pid; GetWindowThreadProcessId(h, out pid);
    var ctx = GetWindowDpiAwarenessContext(h);
    return string.Format("hwnd={0} pid={1} class={2} title={3} visible={4} parent={5} awareness={6} dpi={7}",
      h, pid, c, t, IsWindowVisible(h), GetParent(h), GetAwarenessFromDpiAwarenessContext(ctx), GetDpiForWindow(h));
  }
}
"@

$qemu = "C:\Program Files\qemu\qemu-system-x86_64.exe"
$vmDir = (Get-ChildItem "$env:APPDATA\AnyOS\vms" | Select-Object -First 1).FullName
$disk = Join-Path $vmDir "disk.qcow2"
$qargs = @("-accel","whpx,kernel-irqchip=on","-cpu","Skylake-Client-v4","-smp","2","-m","2048",
  "-machine","q35","-drive","file=$disk,if=virtio,format=qcow2,cache=writeback",
  "-device","virtio-vga-gl","-display","sdl,gl=on","-name","AnyOSEmbed",
  "-monitor","none")
$env:__COMPAT_LAYER = "PER_MONITOR_V2"
$env:SDL_WINDOWS_DPI_AWARENESS = "permonitorv2"
$proc = Start-Process -FilePath $qemu -ArgumentList $qargs -PassThru
Start-Sleep $BootSeconds
$qpid = $proc.Id
$script:rows = @()
$cb = [D+EnumProc]{
  param($h, $l)
  $pid2 = 0
  [void][D]::GetWindowThreadProcessId($h, [ref]$pid2)
  if ($pid2 -eq $qpid) { $script:rows += [D]::Describe($h) }
  return $true
}
[void][D]::EnumWindows($cb, [IntPtr]::Zero)
Write-Output "=== QEMU windows"
$script:rows | ForEach-Object { Write-Output $_ }

$app = Get-Process anyos | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
Write-Output "=== AnyOS"
Write-Output ([D]::Describe($app.MainWindowHandle))

# Try each of QEMU's windows as a child of the app and report the error.
foreach ($row in $script:rows) {
  if ($row -match "hwnd=(\d+)") {
    $h = [IntPtr][int64]$matches[1]
    [void][D]::SetParent($h, $app.MainWindowHandle)
    $err = [D]::GetLastError()
    Write-Output "SetParent($h) -> parent=$([D]::GetParent($h)) err=$err"
    [void][D]::SetParent($h, [IntPtr]::Zero)
  }
}
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
