# GL presenter spike: boot the real VM, install a benchmark, run it, report.
# Everything happens inside one process so QEMU is not killed between steps.
param(
  [ValidateSet("gl", "vnc")]
  [string]$Mode = "gl",
  [int]$Seconds = 240
)

$ErrorActionPreference = "Continue"
$qemu = "C:\Program Files\qemu\qemu-system-x86_64.exe"
$vmDir = (Get-ChildItem "$env:APPDATA\AnyOS\vms" | Select-Object -First 1).FullName
$disk = Join-Path $vmDir "disk.qcow2"
$key = "$env:APPDATA\AnyOS\keys\id_ed25519"
$log = Join-Path $vmDir "spike-$Mode.log"
$err = Join-Path $vmDir "spike-$Mode.err"
Remove-Item $err, $log -ErrorAction SilentlyContinue

$gpu = if ($Mode -eq "gl") { "virtio-vga-gl" } else { "virtio-vga,xres=1704,yres=1064,edid=on" }
$qargs = @(
  "-accel", "whpx,kernel-irqchip=on",
  "-cpu", "Skylake-Client-v4,hv-relaxed=on,hv-vapic=on,hv-spinlocks=0x1fff,hv-time=on",
  "-smp", "4,sockets=1,cores=4,threads=1",
  "-m", "4096", "-machine", "q35", "-rtc", "base=utc",
  "-drive", "file=$disk,if=virtio,format=qcow2,cache=writeback,discard=unmap,detect-zeroes=unmap",
  "-netdev", "user,id=n0,hostfwd=tcp::5380-:22",
  "-device", "virtio-net-pci,netdev=n0",
  "-device", "virtio-rng-pci", "-device", "qemu-xhci", "-device", "usb-tablet",
  "-device", $gpu, "-serial", "file:$log",
  "-monitor", "tcp:127.0.0.1:5381,server,nowait",
  "-name", "AnyOSSpike"
)

if ($Mode -eq "gl") {
  $qargs += @("-display", "gtk,gl=on")
} else {
  $qargs += @("-vnc", "127.0.0.1:10", "-display", "none")
}

Write-Output "=== starting QEMU ($Mode)"
$proc = Start-Process -FilePath $qemu -ArgumentList $qargs -RedirectStandardError $err -PassThru
Start-Sleep 3
if ($proc.HasExited) {
  Write-Output "QEMU exited early: $($proc.ExitCode)"
  Get-Content $err | Select-Object -Last 6
  exit 1
}

# Wait for sshd through the port forward.
$up = $false
for ($i = 0; $i -lt 60; $i++) {
  Start-Sleep 2
  if ($proc.HasExited) { break }
  $tcp = New-Object System.Net.Sockets.TcpClient
  try {
    $tcp.Connect("127.0.0.1", 5380)
    $up = $true
    $tcp.Close()
    break
  } catch { }
}
Write-Output "=== ssh reachable: $up (qemu alive: $(-not $proc.HasExited))"
if (-not $up) {
  Get-Content $log -ErrorAction SilentlyContinue | Select-Object -Last 5
  Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
  exit 1
}

# The port opens before the user session exists; wait for a real login and the
# Wayland socket the benchmark needs.
$ready = $false
for ($i = 0; $i -lt 40; $i++) {
  Start-Sleep 3
  if ($proc.HasExited) { break }
  $probe = ssh -i $key -p 5380 -o IdentitiesOnly=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=NUL -o ConnectTimeout=8 -o BatchMode=yes anyos@127.0.0.1 "test -S /run/user/1000/wayland-0 && echo READY" 2>$null
  if ($probe -match "READY") { $ready = $true; break }
}
Write-Output "=== desktop ready: $ready (qemu alive: $(-not $proc.HasExited))"
if (-not $ready) {
  Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
  exit 1
}

$remote = @'
set -e
echo "== kernel gpu"
sudo dmesg | grep -i "features:.*virgl" | head -1 || true
echo "== renderer"
sudo DEBIAN_FRONTEND=noninteractive apt-get -qq -y install glmark2-es2-wayland >/dev/null 2>&1 || true
which glmark2-es2-wayland || echo "benchmark missing"
echo "== glmark2"
XDG_RUNTIME_DIR=/run/user/1000 WAYLAND_DISPLAY=wayland-0 timeout __SECONDS__ glmark2-es2-wayland --size 1024x768 2>&1 | tail -12 || true
echo "== stability"
sudo dmesg | grep -ci "segfault" || true
'@

$remote = $remote.Replace("__SECONDS__", "$Seconds")
Write-Output "=== running benchmark inside the guest"
$remote | ssh -i $key -p 5380 -o IdentitiesOnly=yes -o StrictHostKeyChecking=no -o UserKnownHostsFile=NUL -o ConnectTimeout=10 anyos@127.0.0.1 "bash -s" 2>&1 | ForEach-Object { $_ -replace "\r$", "" }

$panics = (Get-Content $log -ErrorAction SilentlyContinue | Select-String -Pattern "Kernel panic" | Measure-Object).Count
Write-Output "=== guest panics: $panics"
Write-Output "=== qemu alive at end: $(-not $proc.HasExited)"
Get-Content $err -ErrorAction SilentlyContinue | Select-Object -Last 4
Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
Start-Sleep 2
