#requires -Version 5.1
<#
.SYNOPSIS
  AndVPN — allow install on Windows without Azure Trusted Signing (interim).

.DESCRIPTION
  Unblocks downloaded AndVPN installer(s) (Zone.Identifier / Mark of the Web)
  and launches the setup EXE. Guides SmartScreen "More info → Run anyway".
  Does NOT Authenticode-sign the installer; paid Azure Trusted Signing later
  removes Publisher: Unknown / most SmartScreen friction.
#>

[CmdletBinding()]
param(
  [string]$InstallerPath
)

$ErrorActionPreference = "Continue"

function Write-Banner {
  Write-Host ""
  Write-Host "  AndVPN — Allow Install (Windows)"
  Write-Host "  ────────────────────────────────"
  Write-Host "  Clears the download block on the installer and starts setup."
  Write-Host "  Azure Trusted Signing (paid) later removes Publisher: Unknown."
  Write-Host ""
}

function Find-Installer {
  param([string]$Hint)

  if ($Hint -and (Test-Path -LiteralPath $Hint)) {
    return (Resolve-Path -LiteralPath $Hint).Path
  }

  $scriptDir = if ($PSScriptRoot) { $PSScriptRoot } else { Split-Path -Parent $MyInvocation.MyCommand.Path }
  $searchRoots = @(
    $scriptDir
    (Join-Path $env:USERPROFILE "Downloads")
    (Join-Path $env:USERPROFILE "Desktop")
    (Get-Location).Path
  ) | Select-Object -Unique

  foreach ($root in $searchRoots) {
    if (-not (Test-Path -LiteralPath $root)) { continue }
    $hit = Get-ChildItem -LiteralPath $root -Filter "AndVPN*_x64-setup.exe" -File -ErrorAction SilentlyContinue |
      Sort-Object LastWriteTime -Descending |
      Select-Object -First 1
    if ($hit) { return $hit.FullName }
  }
  return $null
}

Write-Banner

$exe = Find-Installer -Hint $InstallerPath
if (-not $exe) {
  Write-Host "  Could not find AndVPN_*_x64-setup.exe."
  Write-Host "  Download it from the GitHub Release into Downloads, put this"
  Write-Host "  helper next to it, then double-click Allow-AndVPN-Install.cmd again."
  Write-Host ""
  Read-Host "  Press Enter to open Downloads"
  Start-Process explorer.exe (Join-Path $env:USERPROFILE "Downloads")
  exit 1
}

Write-Host "  Found: $exe"
Write-Host "  Unblocking download mark (Zone.Identifier)…"
try {
  Unblock-File -LiteralPath $exe -ErrorAction Stop
} catch {
  # Fallback: delete MOTW alternate stream if Unblock-File unavailable.
  $zone = "${exe}:Zone.Identifier"
  if (Test-Path -LiteralPath $zone) {
    Remove-Item -LiteralPath $zone -Force -ErrorAction SilentlyContinue
  }
}

Write-Host "  Starting installer…"
Write-Host ""
Write-Host "  If SmartScreen appears:"
Write-Host "    1) Click More info"
Write-Host "    2) Click Run anyway"
Write-Host "  (Publisher may show as Unknown until Azure signing is configured.)"
Write-Host ""

try {
  Start-Process -FilePath $exe
} catch {
  Write-Host "  Could not start installer: $($_.Exception.Message)"
  Read-Host "  Press Enter to close"
  exit 1
}

Start-Sleep -Seconds 1
Read-Host "  Press Enter to close this window"
exit 0
