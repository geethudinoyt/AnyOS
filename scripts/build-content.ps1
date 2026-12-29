# Packages the downloadable content packs and writes the setup manifest.
#
#   powershell -ExecutionPolicy Bypass -File scripts\build-content.ps1 `
#       -Version 0.8.0 -EngineDir "C:\Program Files\qemu" `
#       -WorkbenchImage "D:\images\anyos-workbench.qcow2"
#
# Outputs into dist\content by default:
#   anyos-engine-<version>.zip
#   anyos-workbench-<version>.qcow2
#   bootstrap.json
#
# The manifest URLs point at GitHub Releases for v<version> by default; pass
# -BaseUrl and -FallbackBaseUrl for another host or mirror. -InstallManifest
# copies bootstrap.json into src-tauri\resources so the next tauri build bakes
# it into the app.
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][string]$EngineDir,
    [Parameter(Mandatory = $true)][string]$WorkbenchImage,
    [string]$OutDir = "",
    [string]$BaseUrl = "",
    [string]$FallbackBaseUrl = "",
    [switch]$InstallManifest
)

$ErrorActionPreference = "Stop"

function Get-Sha256([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

$root = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot ".."))
if (-not $OutDir) { $OutDir = Join-Path $root "dist\content" }
$OutDir = [System.IO.Path]::GetFullPath($OutDir)
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

if (-not (Test-Path (Join-Path $EngineDir "qemu-system-x86_64.exe"))) {
    throw "EngineDir does not contain qemu-system-x86_64.exe: $EngineDir"
}
if (-not (Test-Path (Join-Path $EngineDir "qemu-img.exe"))) {
    throw "EngineDir does not contain qemu-img.exe: $EngineDir"
}
if (-not (Test-Path $WorkbenchImage)) {
    throw "Workbench image not found: $WorkbenchImage"
}
if (-not $BaseUrl) {
    $BaseUrl = "https://github.com/geethudinoyt/AnyOS/releases/download/v$Version"
}
$BaseUrl = $BaseUrl.TrimEnd("/")
if ($FallbackBaseUrl) { $FallbackBaseUrl = $FallbackBaseUrl.TrimEnd("/") }

# --- Engine pack -----------------------------------------------------------
$engineZip = Join-Path $OutDir "anyos-engine-$Version.zip"
if (Test-Path $engineZip) { Remove-Item -LiteralPath $engineZip -Force }
Write-Host "Packing the portable engine runtime..."

# A full QEMU distribution also carries emulators for a dozen other CPU
# architectures (hundreds of MB). AnyOS only runs x86_64 guests, so stage the
# runtime pieces that are actually needed before zipping.
$stage = Join-Path $OutDir "engine-stage"
if (Test-Path $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
try {
    foreach ($name in @("qemu-system-x86_64.exe", "qemu-img.exe")) {
        Copy-Item -LiteralPath (Join-Path $EngineDir $name) -Destination (Join-Path $stage $name) -Force
    }
    Get-ChildItem -LiteralPath $EngineDir -Filter "*.dll" -File | Copy-Item -Destination $stage -Force
    foreach ($pattern in @("COPYING*", "LICENSE*", "README*", "VERSION")) {
        Get-ChildItem -LiteralPath $EngineDir -Filter $pattern -File -ErrorAction SilentlyContinue |
            Copy-Item -Destination $stage -Force
    }
    foreach ($dir in @("share", "lib")) {
        $src = Join-Path $EngineDir $dir
        if (Test-Path $src) {
            Copy-Item -LiteralPath $src -Destination (Join-Path $stage $dir) -Recurse -Force
        }
    }
    $engineExtract = [int64]((Get-ChildItem -LiteralPath $stage -Recurse -File | Measure-Object -Property Length -Sum).Sum)
    Compress-Archive -Path (Join-Path $stage "*") -DestinationPath $engineZip -CompressionLevel Optimal -Force
} finally {
    if (Test-Path $stage) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
}

# --- Workbench pack --------------------------------------------------------
$workbenchOut = Join-Path $OutDir "anyos-workbench-$Version.qcow2"
if ([System.IO.Path]::GetFullPath($WorkbenchImage) -ne [System.IO.Path]::GetFullPath($workbenchOut)) {
    Write-Host "Copying the Workbench image..."
    Copy-Item -LiteralPath $WorkbenchImage -Destination $workbenchOut -Force
}

$engineSize = (Get-Item -LiteralPath $engineZip).Length
$engineHash = Get-Sha256 $engineZip
$workbenchSize = (Get-Item -LiteralPath $workbenchOut).Length
$workbenchHash = Get-Sha256 $workbenchOut

$engineUrls = @("$BaseUrl/anyos-engine-$Version.zip")
$workbenchUrls = @("$BaseUrl/anyos-workbench-$Version.qcow2")
if ($FallbackBaseUrl) {
    $engineUrls += "$FallbackBaseUrl/anyos-engine-$Version.zip"
    $workbenchUrls += "$FallbackBaseUrl/anyos-workbench-$Version.qcow2"
}

$manifest = [ordered]@{
    schema     = 1
    version    = $Version
    components = @(
        [ordered]@{
            id            = "engine"
            name          = "AnyOS Engine"
            description   = "Portable QEMU runtime for running Linux machines safely on Windows."
            version       = $Version
            kind          = "zip"
            size_bytes    = [int64]$engineSize
            extract_bytes = $engineExtract
            sha256        = $engineHash
            urls          = $engineUrls
            dest          = "runtime/qemu"
            required      = $true
        },
        [ordered]@{
            id            = "workbench"
            name          = "AnyOS Workbench"
            description   = "A complete Linux desktop with curated tools, documentation and shared folders."
            version       = $Version
            kind          = "file"
            size_bytes    = [int64]$workbenchSize
            extract_bytes = 0
            sha256        = $workbenchHash
            urls          = $workbenchUrls
            dest          = "images/workbench-$Version.qcow2"
            required      = $true
        }
    )
}

$manifestPath = Join-Path $OutDir "bootstrap.json"
$json = $manifest | ConvertTo-Json -Depth 8
# UTF-8 without BOM: the Rust parser is strict and BOMs in manifests have
# broken builds before.
[System.IO.File]::WriteAllText($manifestPath, $json + "`n", (New-Object System.Text.UTF8Encoding($false)))

if ($InstallManifest) {
    $target = Join-Path $root "src-tauri\resources\bootstrap.json"
    Copy-Item -LiteralPath $manifestPath -Destination $target -Force
    Write-Host "Installed manifest into $target"
}

Write-Host ""
Write-Host ("Engine    {0,8:N1} MB  sha256 {1}" -f ($engineSize / 1MB), $engineHash)
Write-Host ("Workbench {0,8:N1} MB  sha256 {1}" -f ($workbenchSize / 1MB), $workbenchHash)
Write-Host "Manifest  $manifestPath"
