<#
.SYNOPSIS
  Signs one file for the Tauri bundler (bundle.windows.signCommand, ARCHITECTURE.md D11).

.DESCRIPTION
  Tauri calls this for the app, the helper and the MSI. With DM_SIGN_THUMBPRINT set to the
  SHA-1 thumbprint of an Authenticode code-signing certificate in the current user's or the
  machine's certificate store, it signs with SHA-256 and an RFC 3161 timestamp. Without it,
  the build stays unsigned and for development only: it prints a warning and succeeds.
  DM_SIGN_REQUIRED=1 turns the missing thumbprint into an error (release pipelines).
#>
param([Parameter(Mandatory = $true)][string]$Path)
$ErrorActionPreference = 'Stop'

$thumbprint = $env:DM_SIGN_THUMBPRINT
if ([string]::IsNullOrWhiteSpace($thumbprint)) {
    if ($env:DM_SIGN_REQUIRED -eq '1') {
        Write-Error "DM_SIGN_REQUIRED=1 but DM_SIGN_THUMBPRINT is not set; cannot sign $Path"
    }
    Write-Warning "Not signed (DM_SIGN_THUMBPRINT is not set): $Path"
    exit 0
}

$timestamp = if ($env:DM_SIGN_TIMESTAMP_URL) { $env:DM_SIGN_TIMESTAMP_URL } else { 'http://timestamp.digicert.com' }

# signtool ships with the Windows SDK; take the newest x64 copy.
$kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
$signtool = Get-ChildItem -Path $kits -Filter signtool.exe -Recurse -ErrorAction SilentlyContinue |
    Where-Object { $_.Directory.Name -eq 'x64' } |
    Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
    Select-Object -First 1
if (-not $signtool) { Write-Error "signtool.exe not found under $kits (install the Windows SDK)" }

& $signtool.FullName sign /sha1 $thumbprint /fd SHA256 /tr $timestamp /td SHA256 /d 'Driver Manager' $Path
if ($LASTEXITCODE -ne 0) { Write-Error "signtool failed with exit code $LASTEXITCODE for $Path" }
