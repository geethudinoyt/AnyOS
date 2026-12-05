param([string]$Out = "D:\games\anyos\spike\logs\vm.png", [int]$Port = 4444)
$ppm = [System.IO.Path]::ChangeExtension($Out, ".ppm")
$c = New-Object System.Net.Sockets.TcpClient
$c.Connect("127.0.0.1", $Port)
$s = $c.GetStream()
$w = New-Object System.IO.StreamWriter($s)
$w.AutoFlush = $true
Start-Sleep -Milliseconds 300
$w.WriteLine("screendump " + ($ppm -replace '\\', '/'))
Start-Sleep -Milliseconds 1200
$c.Close()
if (-not (Test-Path $ppm)) { "no screendump"; exit 1 }
python -c "from PIL import Image; Image.open(r'$ppm').save(r'$Out')"
"captured $Out"
