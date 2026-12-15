<#
.SYNOPSIS
  Builds dm-helper (release) and copies it to where Tauri's externalBin expects it.

.DESCRIPTION
  ARCHITECTURE.md 4.3 and 6: dm-helper is its own Cargo package with a requireAdministrator
  manifest, built before the app and bundled as an external binary. Tauri looks for
  `binaries\dm-helper-<target triple>.exe` next to tauri.conf.json.

  This script only builds and copies. It never runs dm-helper.exe (running it starts a UAC
  prompt). Run scripts/check-helper-imports.ps1 afterwards to check its imports.
#>
param(
    [string]$Target = 'x86_64-pc-windows-msvc'
)
$ErrorActionPreference = 'Stop'

$root = Resolve-Path (Join-Path $PSScriptRoot '..')
Push-Location $root
try {
    cargo build --release --locked -p dm-helper --target $Target
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }

    $built = Join-Path $root "target\$Target\release\dm-helper.exe"
    if (-not (Test-Path $built)) { throw "Not found after the build: $built" }

    $binaries = Join-Path $root 'src-tauri\binaries'
    New-Item -ItemType Directory -Force -Path $binaries | Out-Null
    $dest = Join-Path $binaries "dm-helper-$Target.exe"
    Copy-Item -LiteralPath $built -Destination $dest -Force

    # .NET directly, not Get-FileHash: started from PowerShell 7, Windows PowerShell can
    # inherit a PSModulePath that hides its own Microsoft.PowerShell.Utility module.
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $stream = [System.IO.File]::OpenRead($dest)
    try { $hash = -join ($sha.ComputeHash($stream) | ForEach-Object { $_.ToString('x2') }) }
    finally { $stream.Dispose(); $sha.Dispose() }
    $size = (Get-Item -LiteralPath $dest).Length
    Write-Host "dm-helper: $dest ($size bytes, SHA-256 $hash)"
}
finally {
    Pop-Location
}
