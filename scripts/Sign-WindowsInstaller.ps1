<#
.SYNOPSIS
  Sign a Windows NSIS installer with a PFX (Authenticode).

.DESCRIPTION
  Prefer Azure Trusted Signing in CI when available. This script is the PFX
  fallback (same pattern as andvpn-windows/scripts/Sign-Package.ps1).
  Do NOT use the development self-signed PFX for public releases — SmartScreen
  will still treat it as untrusted / Unknown publisher.
#>
param(
    [Parameter(Mandatory = $true)][string]$Path,
    [Parameter(Mandatory = $true)][string]$CertificatePath,
    [string]$CertificatePassword = '',
    [string]$TimestampUrl = 'http://timestamp.digicert.com'
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Path)) { throw "Installer not found: $Path" }
if (-not (Test-Path $CertificatePath)) { throw "Certificate not found: $CertificatePath" }

$signtool = Get-ChildItem @(
    "${env:ProgramFiles(x86)}\Windows Kits\10\bin",
    "$env:ProgramFiles\Windows Kits\10\bin"
) -Filter signtool.exe -Recurse -ErrorAction SilentlyContinue |
    Where-Object { $_.FullName -match 'x64\\signtool.exe$' } |
    Sort-Object FullName -Descending |
    Select-Object -First 1

if (-not $signtool) {
    throw 'signtool.exe was not found. Install the Windows 10/11 SDK Signing Tools.'
}

$args = @('sign', '/fd', 'SHA256', '/tr', $TimestampUrl, '/td', 'SHA256', '/f', $CertificatePath)
if ($CertificatePassword) {
    $args += @('/p', $CertificatePassword)
}
$args += $Path

& $signtool.FullName @args
if ($LASTEXITCODE -ne 0) { throw "Signing failed for $Path (exit $LASTEXITCODE)." }

$signature = Get-AuthenticodeSignature $Path
Write-Host "Signed: $Path"
Write-Host "Status: $($signature.Status) Publisher: $($signature.SignerCertificate.Subject)"
if ($signature.Status -ne 'Valid') {
    throw "Authenticode status is $($signature.Status): $($signature.StatusMessage)"
}
