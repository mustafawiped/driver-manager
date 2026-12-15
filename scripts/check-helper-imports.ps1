<#
.SYNOPSIS
  Fails if dm-helper.exe imports a C runtime DLL (ARCHITECTURE.md 4.3).

.DESCRIPTION
  The helper runs elevated from Program Files; a VCRUNTIME*.dll or api-ms-win-crt-* import
  could be resolved from a planted DLL. .cargo/config.toml links the CRT statically, and this
  check proves it on the built binary with dumpbin /dependents.
#>
param([string]$Exe = (Join-Path $PSScriptRoot '..\src-tauri\binaries\dm-helper-x86_64-pc-windows-msvc.exe'))
$ErrorActionPreference = 'Stop'

if (-not (Test-Path $Exe)) { Write-Error "Not found: $Exe (run scripts/build-helper.ps1 first)" }

$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (-not $vs) { Write-Error 'Visual Studio with the C++ tools was not found (vswhere).' }
$dumpbin = Get-ChildItem -Path (Join-Path $vs 'VC\Tools\MSVC') -Filter dumpbin.exe -Recurse |
    Where-Object { $_.FullName -match '\\Hostx64\\x64\\' } | Select-Object -First 1
if (-not $dumpbin) { Write-Error 'dumpbin.exe not found.' }

$deps = & $dumpbin.FullName /nologo /dependents $Exe | ForEach-Object { $_.Trim() } | Where-Object { $_ -match '\.dll$' }
$bad = $deps | Where-Object { $_ -match '^(vcruntime|msvcp|ucrtbase|api-ms-win-crt-)' }
Write-Host "dm-helper imports: $($deps -join ', ')"
if ($bad) { Write-Error "dm-helper.exe imports C runtime DLLs: $($bad -join ', ')" }
Write-Host 'OK: no C runtime DLL imports.'
