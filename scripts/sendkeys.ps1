param([string]$Text, [string]$Raw = "", [int]$Port = 4444)
# Sends literal text to a QEMU guest through the HMP monitor's sendkey.
$map = @{
  ' '='spc'; '-'='minus'; '.'='dot'; '/'='slash'; '_'='shift-minus'; ':'='shift-semicolon'
  '='='equal'; '@'='shift-2'; '|'='shift-backslash'
}
$c = New-Object System.Net.Sockets.TcpClient
$c.Connect("127.0.0.1", $Port)
$s = $c.GetStream()
$w = New-Object System.IO.StreamWriter($s)
$w.AutoFlush = $true
Start-Sleep -Milliseconds 300
$w.WriteLine("")
if ($Raw) {
  $w.WriteLine($Raw)
  Start-Sleep -Milliseconds 400
  $c.Close()
  "raw: $Raw"
  exit 0
}
foreach ($ch in $Text.ToCharArray()) {
  $k = [string]$ch
  if ($map.ContainsKey($k)) { $key = $map[$k] }
  elseif ($ch -cmatch '[A-Z]') { $key = "shift-" + $ch.ToString().ToLower() }
  else { $key = $k }
  $w.WriteLine("sendkey $key")
  Start-Sleep -Milliseconds 45
}
$w.WriteLine("sendkey ret")
Start-Sleep -Milliseconds 400
$c.Close()
"sent: $Text"
