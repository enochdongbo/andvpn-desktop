# Bundle Xray + OpenVPN into src-tauri/engines/ for the Windows NSIS installer.
# Usage: powershell -File scripts/windows/bundle-engines.ps1
$ErrorActionPreference = 'Stop'

$Root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$Engines = Join-Path $Root 'src-tauri\engines'
$XrayDst = Join-Path $Engines 'xray'
$OvpnDst = Join-Path $Engines 'openvpn'
$Tmp = Join-Path $env:TEMP ("andvpn-bundle-engines-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force -Path $XrayDst, $OvpnDst, $Tmp | Out-Null

try {
  Write-Host '== Bundling Xray (windows-64) =='
  $xrayUrl = 'https://github.com/XTLS/Xray-core/releases/download/v25.3.6/Xray-windows-64.zip'
  $xrayZip = Join-Path $Tmp 'xray.zip'
  $xrayExt = Join-Path $Tmp 'xray-extract'
  Invoke-WebRequest -Uri $xrayUrl -OutFile $xrayZip -UseBasicParsing
  Expand-Archive -LiteralPath $xrayZip -DestinationPath $xrayExt -Force
  $xray = Get-ChildItem -Path $xrayExt -Filter 'xray.exe' -Recurse | Select-Object -First 1
  if (-not $xray) { throw 'xray.exe not found inside Xray-windows-64.zip' }
  Copy-Item $xray.FullName (Join-Path $XrayDst 'xray.exe') -Force
  Write-Host "Bundled xray.exe ($((Get-Item (Join-Path $XrayDst 'xray.exe')).Length) bytes)"

  Write-Host '== Bundling OpenVPN (Windows MSI extract) =='
  $ovpnUrl = 'https://swupdate.openvpn.org/community/releases/OpenVPN-2.6.12-I001-amd64.msi'
  $msi = Join-Path $Tmp 'openvpn.msi'
  $extract = Join-Path $Tmp 'openvpn-extract'
  New-Item -ItemType Directory -Force -Path $extract | Out-Null
  Invoke-WebRequest -Uri $ovpnUrl -OutFile $msi -UseBasicParsing
  $msiArgs = @('/a', $msi, '/qn', "TARGETDIR=$extract")
  $p = Start-Process -FilePath 'msiexec.exe' -ArgumentList $msiArgs -Wait -PassThru -WindowStyle Hidden
  if ($p.ExitCode -ne 0) {
    throw "msiexec administrative extract failed with exit $($p.ExitCode)"
  }
  $ovpn = Get-ChildItem -Path $extract -Filter 'openvpn.exe' -Recurse | Select-Object -First 1
  if (-not $ovpn) { throw 'openvpn.exe not found after MSI extract' }
  # Copy openvpn.exe + sibling DLLs from the same bin folder.
  $binDir = $ovpn.Directory.FullName
  Get-ChildItem -Path $binDir -File | ForEach-Object {
    Copy-Item $_.FullName (Join-Path $OvpnDst $_.Name) -Force
  }
  Write-Host "Bundled openvpn.exe ($((Get-Item (Join-Path $OvpnDst 'openvpn.exe')).Length) bytes) + libs"
}
finally {
  Remove-Item $Tmp -Recurse -Force -ErrorAction SilentlyContinue
}
