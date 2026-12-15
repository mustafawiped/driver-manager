<#
.SYNOPSIS
  Writes latest.json, the file the app's updater reads from the newest GitHub release.

.DESCRIPTION
  The CI build signs the MSI with the updater key and writes `<msi>.sig` beside it (see
  .github/workflows/ci.yml). Upload the MSI and the latest.json this writes to the release
  `v<Version>`; the app reads
  https://github.com/mustafawiped/driver-manager/releases/latest/download/latest.json
  and installs the MSI only if its signature matches the public key in tauri.conf.json.

.EXAMPLE
  ./scripts/latest-json.ps1 -Version 0.1.2 -Msi DriverManager_0.1.2_x64.msi -Notes "Fixes"
#>
param(
    [Parameter(Mandatory = $true)][string]$Version,
    # The MSI as it is uploaded to the release; its .sig must be beside it.
    [Parameter(Mandatory = $true)][string]$Msi,
    [string]$Notes = '',
    [string]$Repo = 'mustafawiped/driver-manager',
    [string]$Out = 'latest.json'
)
$ErrorActionPreference = 'Stop'

$sigPath = "$Msi.sig"
if (-not (Test-Path $sigPath)) { Write-Error "No updater signature beside the MSI: $sigPath" }
$name = Split-Path $Msi -Leaf
$manifest = [ordered]@{
    version   = $Version
    notes     = $Notes
    pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    platforms = [ordered]@{
        'windows-x86_64' = [ordered]@{
            signature = (Get-Content $sigPath -Raw).Trim()
            url       = "https://github.com/$Repo/releases/download/v$Version/$([uri]::EscapeDataString($name))"
        }
    }
}
$manifest | ConvertTo-Json -Depth 4 | Set-Content -Path $Out -Encoding utf8NoBOM
Write-Output "Wrote $Out for $name"
