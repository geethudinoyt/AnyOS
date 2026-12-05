# AnyOS spike launcher
param(
  [string]$Disk   = "D:\games\anyos\spike\images\noble.qcow2",
  [string]$Seed   = "D:\games\anyos\spike\images\seed.iso",
  [int]$MemMB     = 4096,
  [int]$Cpus      = 4,
  [int]$VncPort   = 1,
  [string]$Serial = "D:\games\anyos\spike\logs\serial.log",
  [string]$Cpu    = "",
  [string]$Accel  = "",
  [switch]$Tcg
)

$qemu = "C:\Program Files\qemu\qemu-system-x86_64.exe"
if (-not (Test-Path $qemu)) { throw "QEMU not found at $qemu" }

$accel = if ($Accel) { $Accel } elseif ($Tcg) { "tcg,thread=multi" } else { "whpx" }
$cpu   = if ($Cpu) { $Cpu } elseif ($Tcg) { "max" } else { "Skylake-Client-v4" }

$qargs = @(
  "-accel", $accel,
  "-cpu", $cpu,
  "-smp", "$Cpus",
  "-m", "$MemMB",
  "-machine", "q35",
  "-drive", "file=$Disk,if=virtio,format=qcow2,cache=writeback",
  "-drive", "file=$Seed,format=raw,media=cdrom",
  "-netdev", "user,id=n0,hostfwd=tcp::2222-:22",
  "-device", "virtio-net-pci,netdev=n0",
  "-device", "virtio-rng-pci",
  "-vnc", "127.0.0.1:$VncPort",
  "-display", "none",
  "-serial", "file:$Serial",
  "-monitor", "tcp:127.0.0.1:4444,server,nowait",
  "-name", "anyos-spike"
)

Write-Host "Starting QEMU ($accel / $cpu) ..." -ForegroundColor Cyan
& $qemu @qargs
