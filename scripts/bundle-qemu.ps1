# Copies a QEMU installation into src-tauri/resources/qemu so release builds
# ship it inside AnyOS and work on a PC with no QEMU installed.
#
#   powershell -ExecutionPolicy Bypass -File scripts\bundle-qemu.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\bundle-qemu.ps1 -Source "D:\qemu"
#
# QEMU is GPLv2: redistributing it inside AnyOS is covered by the NOTICE file.
[CmdletBinding()]
param(
    [string]$Source = "",
    [switch]$Clean
)

$ErrorActionPreference = "Stop"

$dest = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot "..\src-tauri\resources\qemu"))

if (-not $Source) {
    $candidates = @(
        "$env:ProgramFiles\qemu",
        "${env:ProgramFiles(x86)}\qemu",
        "$env:LOCALAPPDATA\Programs\qemu"
    )
    $Source = $candidates | Where-Object { Test-Path (Join-Path $_ "qemu-system-x86_64.exe") } | Select-Object -First 1
}

if (-not $Source -or -not (Test-Path (Join-Path $Source "qemu-system-x86_64.exe"))) {
    Write-Error "No QEMU found. Pass -Source with a folder that contains qemu-system-x86_64.exe (install it from Settings in AnyOS, or from https://qemu.weilnetz.de/w64/)."
    exit 1
}

Write-Host "QEMU source: $Source"
Write-Host "Destination: $dest"
New-Item -ItemType Directory -Force -Path $dest | Out-Null

if ($Clean) {
    Get-ChildItem -Path $dest -Force | Where-Object { $_.Name -ne "README.md" } | Remove-Item -Recurse -Force
}

# The runtime pieces QEMU needs: the emulators, their DLLs, and share/ (BIOS,
# EDK2 firmware, keymaps). Docs and uninstallers are left behind.
Copy-Item (Join-Path $Source "*.exe") $dest -Force
Copy-Item (Join-Path $Source "*.dll") $dest -Force
if (Test-Path (Join-Path $Source "share")) {
    Copy-Item (Join-Path $Source "share") $dest -Recurse -Force
}

$size = (Get-ChildItem -Path $dest -Recurse -File | Measure-Object -Property Length -Sum).Sum
Write-Host ("Bundled QEMU: {0:N0} MB" -f ($size / 1MB))
Write-Host "Now run: npm run tauri build"
