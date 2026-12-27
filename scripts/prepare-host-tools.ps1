# Downloads a pinned portable Win32-OpenSSH build and places the client tools
# in src-tauri\resources\bin so AnyOS does not depend on OpenSSH already being
# installed on the PC. Run before `npm run tauri build` (CI does this too).
#
#   powershell -ExecutionPolicy Bypass -File scripts\prepare-host-tools.ps1
[CmdletBinding()]
param(
    [string]$Version = "10.4.0.0p1-Preview",
    [string]$Sha256 = "b67ff8becd203502190ec42ac7787c24c2cd3325ed7700485fe7a1c83d2a7957"
)

$ErrorActionPreference = "Stop"
$url = "https://github.com/PowerShell/Win32-OpenSSH/releases/download/$Version/OpenSSH-Win64.zip"
$root = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
$dest = Join-Path $root "src-tauri\resources\bin"
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("anyos-openssh-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $work, $dest | Out-Null

try {
    $zip = Join-Path $work "OpenSSH-Win64.zip"
    Write-Host "Downloading Win32-OpenSSH $Version..."
    Invoke-WebRequest -Uri $url -OutFile $zip -UseBasicParsing
    $actual = (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $Sha256.ToLowerInvariant()) {
        throw "Win32-OpenSSH checksum mismatch: expected $Sha256, got $actual"
    }
    Expand-Archive -LiteralPath $zip -DestinationPath $work -Force
    $bin = Join-Path $work "OpenSSH-Win64"
    if (-not (Test-Path $bin)) { $bin = $work }

    # Get-ChildItem handles the extra nested folder some release zips use.
    $files = Get-ChildItem -LiteralPath $bin -Recurse -File
    foreach ($name in @("ssh.exe", "scp.exe", "ssh-keygen.exe", "sftp.exe")) {
        $found = $files | Where-Object { $_.Name -ieq $name } | Select-Object -First 1
        if (-not $found) { throw "$name was not found in the Win32-OpenSSH archive." }
        Copy-Item -LiteralPath $found.FullName -Destination (Join-Path $dest $name) -Force
    }
    foreach ($dll in ($files | Where-Object { $_.Extension -ieq ".dll" })) {
        Copy-Item -LiteralPath $dll.FullName -Destination (Join-Path $dest $dll.Name) -Force
    }
    foreach ($extra in @("LICENSE.txt", "ThirdPartyNotices.txt")) {
        $found = $files | Where-Object { $_.Name -ieq $extra } | Select-Object -First 1
        if ($found) { Copy-Item -LiteralPath $found.FullName -Destination (Join-Path $dest $found.Name) -Force }
    }

    $notice = @"
Win32-OpenSSH $Version
Source: https://github.com/PowerShell/Win32-OpenSSH
License: BSD-style (see LICENSE.txt in this folder)
Downloaded from $url
SHA-256: $Sha256
"@
    [System.IO.File]::WriteAllText((Join-Path $dest "SOURCE.txt"), $notice + "`n", (New-Object System.Text.UTF8Encoding($false)))
    Write-Host "Portable OpenSSH ready in $dest"
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
