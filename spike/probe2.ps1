$qemu = 'C:\Program Files\qemu\qemu-system-x86_64.exe'
$disk = 'D:\games\anyos\spike\images\noble.qcow2'
$seed = 'D:\games\anyos\spike\images\seed.iso'

Get-Process qemu-system-x86_64 -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 1

function Test-Cfg($name, $accel, $cpu) {
  $log = "D:\games\anyos\spike\logs\p2-$name.log"
  $errf = "D:\games\anyos\spike\logs\p2-$name.err"
  Remove-Item $log, $errf -ErrorAction SilentlyContinue
  $qa = @(
    '-accel', $accel, '-cpu', $cpu, '-smp', '2', '-m', '2048', '-machine', 'q35',
    '-drive', "file=$disk,if=virtio,format=qcow2,cache=writeback",
    '-drive', "file=$seed,format=raw,media=cdrom",
    '-netdev', 'user,id=n0', '-device', 'virtio-net-pci,netdev=n0',
    '-display', 'none', '-serial', "file:$log", '-monitor', 'none'
  )
  $p = Start-Process -FilePath $qemu -ArgumentList $qa -PassThru -WindowStyle Hidden -RedirectStandardError $errf
  Start-Sleep -Seconds 20
  $size = if (Test-Path $log) { (Get-Item $log).Length } else { 0 }
  $err = [string](Get-Content $errf -Raw -ErrorAction SilentlyContinue)
  Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue
  Start-Sleep -Milliseconds 700
  $short = ($err -replace "`r?`n", ' | ')
  if ($short.Length -gt 90) { $short = $short.Substring(0, 90) }
  $ok = if ($err -match 'Unexpected VP exit') { 'FAIL' } else { 'ok  ' }
  "{0} {1,-20} serial={2,6}  {3}" -f $ok, $name, $size, $short
}

Test-Cfg 'sapphire-v2'  'whpx' 'SapphireRapids-v2'
Test-Cfg 'icelake-v5'   'whpx' 'Icelake-Server-v5'
Test-Cfg 'cascade-v5'   'whpx' 'Cascadelake-Server-v5'
Test-Cfg 'skylake-v4'   'whpx' 'Skylake-Client-v4'
Test-Cfg 'haswell'      'whpx' 'Haswell'
