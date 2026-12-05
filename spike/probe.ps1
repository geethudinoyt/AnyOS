$qemu = 'C:\Program Files\qemu\qemu-system-x86_64.exe'
$disk = 'D:\games\anyos\spike\images\noble.qcow2'
$seed = 'D:\games\anyos\spike\images\seed.iso'

Get-Process qemu-system-x86_64 -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 1

function Test-Cfg($name, $accel, $cpu) {
  $log = "D:\games\anyos\spike\logs\probe-$name.log"
  $errf = "D:\games\anyos\spike\logs\probe-$name.err"
  Remove-Item $log, $errf -ErrorAction SilentlyContinue
  $qa = @(
    '-accel', $accel, '-cpu', $cpu, '-smp', '2', '-m', '2048', '-machine', 'q35',
    '-drive', "file=$disk,if=virtio,format=qcow2,cache=writeback",
    '-drive', "file=$seed,format=raw,media=cdrom",
    '-netdev', 'user,id=n0', '-device', 'virtio-net-pci,netdev=n0',
    '-display', 'none', '-serial', "file:$log", '-monitor', 'none'
  )
  $p = Start-Process -FilePath $qemu -ArgumentList $qa -PassThru -WindowStyle Hidden -RedirectStandardError $errf
  Start-Sleep -Seconds 18
  $size = if (Test-Path $log) { (Get-Item $log).Length } else { 0 }
  $err = (Get-Content $errf -Raw -ErrorAction SilentlyContinue)
  Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 700
  $short = ($err -replace "`r?`n", ' | ').Trim()
  if ($short.Length -gt 110) { $short = $short.Substring(0, 110) }
  "{0,-18} serial={1,6}  {2}" -f $name, $size, $short
}

Test-Cfg 'whpx-qemu64'    'whpx' 'qemu64'
Test-Cfg 'whpx-nehalem'   'whpx' 'Nehalem'
Test-Cfg 'whpx-skylake'   'whpx' 'Skylake-Client'
Test-Cfg 'whpx-noirqchip' 'whpx,kernel-irqchip=off' 'qemu64'
Test-Cfg 'tcg-max'        'tcg,thread=multi' 'max'
