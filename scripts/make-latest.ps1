# Builds latest.json for the AnyOS updater from Tauri's bundle output.
#
#   powershell -ExecutionPolicy Bypass -File scripts\make-latest.ps1 `
#       -Version 0.5.0 -BundleDir src-tauri\target\release\bundle -OutFile release\latest.json
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][string]$BundleDir,
    [Parameter(Mandatory = $true)][string]$OutFile,
    [string]$Notes = "",
    [string]$Repo = "geethudinoyt/AnyOS"
)
$ErrorActionPreference = "Stop"
$tag = "v$Version"
$base = "https://github.com/$Repo/releases/download/$tag"

function Find-BundleFile([string]$Pattern) {
    $hits = Get-ChildItem -Path $BundleDir -Recurse -File -Filter $Pattern | Sort-Object LastWriteTime -Descending
    if (-not $hits -or $hits.Count -eq 0) { return $null }
    return $hits[0]
}

$platforms = [ordered]@{}
$nsis = Find-BundleFile "AnyOS_${Version}_x64-setup.exe"
$nsisSig = Find-BundleFile "AnyOS_${Version}_x64-setup.exe.sig"
if ($nsis -and $nsisSig) {
    $platforms["windows-x86_64"] = [ordered]@{
        signature = (Get-Content -LiteralPath $nsisSig.FullName -Raw).Trim()
        url       = "$base/$($nsis.Name)"
    }
}
$msi = Find-BundleFile "AnyOS_${Version}_x64_en-US.msi"
$msiSig = Find-BundleFile "AnyOS_${Version}_x64_en-US.msi.sig"
if ($msi -and $msiSig) {
    $platforms["windows-x86_64-msi"] = [ordered]@{
        signature = (Get-Content -LiteralPath $msiSig.FullName -Raw).Trim()
        url       = "$base/$($msi.Name)"
    }
}
if ($platforms.Count -eq 0) {
    throw "No signed installers found under $BundleDir. Set TAURI_SIGNING_PRIVATE_KEY and build again."
}
if (-not $Notes) {
    $Notes = "AnyOS $Version - automatic low-storage alerts with task-aware live disk extension, plus resource tuning, containers, port forwarding, backups, host CUDA and sync hardening."
}
$latest = [ordered]@{
    version   = $Version
    notes     = $Notes
    pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = $platforms
}
$dir = Split-Path -Parent $OutFile
if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Force -Path $dir | Out-Null }
[System.IO.File]::WriteAllText($OutFile, ($latest | ConvertTo-Json -Depth 6) + "`n", (New-Object System.Text.UTF8Encoding($false)))
Write-Host "Wrote $OutFile"
