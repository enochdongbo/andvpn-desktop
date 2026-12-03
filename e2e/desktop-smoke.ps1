# AndVPN Desktop 0.1.9 process-level E2E (helper headless + single-instance).
# Never touches Desktop\AndVPN strip. Writes JSON + log under e2e/results.

$ErrorActionPreference = "Stop"
$ResultsDir = Join-Path $PSScriptRoot "results"
New-Item -ItemType Directory -Force -Path $ResultsDir | Out-Null
$Log = Join-Path $ResultsDir "desktop-smoke.log"
$Json = Join-Path $ResultsDir "desktop-smoke.json"
function Log([string]$m) {
  $line = "[{0}] {1}" -f (Get-Date -Format "o"), $m
  Add-Content -Path $Log -Value $line
  Write-Host $line
}

$Exe = "D:\Apps\AndVPN\andvpn-desktop.exe"
if (-not (Test-Path $Exe)) { throw "Missing installed exe: $Exe" }

# Kill product AndVPN only (not Desktop strip openvpn/ssh).
Get-CimInstance Win32_Process | Where-Object {
  $_.Name -match '^(andvpn-desktop|andvpn-helper|AndVPN)\.exe$' -or
  ($_.Name -match 'openvpn' -and $_.CommandLine -match '\\AndVPN\\OpenVPN\\andvpn-')
} | ForEach-Object {
  Log "Stopping pid=$($_.ProcessId) $($_.Name)"
  Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue
}
Start-Sleep -Seconds 1

$report = [ordered]@{
  version = (Get-Item $Exe).VersionInfo.ProductVersion
  exe = $Exe
  helper_no_window = $false
  helper_exited_or_headless = $false
  single_instance_second_exits = $false
  gui_window_title = $null
  orphans_after = @()
  desktop_strip_intact = $false
  passed = $false
  errors = @()
}

try {
  # --- A. Helper must not open a Tauri window ---
  $helperCopy = Join-Path $env:LOCALAPPDATA "AndVPN\andvpn-helper.exe"
  New-Item -ItemType Directory -Force -Path (Split-Path $helperCopy) | Out-Null
  Copy-Item $Exe $helperCopy -Force
  Log "Launching helper copy (unelevated → expect quick exit, no window)"
  $hp = Start-Process -FilePath $helperCopy -ArgumentList "--andvpn-helper" -PassThru -WindowStyle Hidden
  Start-Sleep -Seconds 2
  if ($hp.HasExited) {
    Log "Helper exited code=$($hp.ExitCode) (unelevated expected)"
    $report.helper_exited_or_headless = $true
    $report.helper_no_window = $true
  } else {
    $proc = Get-Process -Id $hp.Id -ErrorAction SilentlyContinue
    $title = $proc.MainWindowTitle
    $hwnd = $proc.MainWindowHandle
    Log "Helper still running hwnd=$hwnd title='$title'"
    if ($hwnd -eq 0 -and [string]::IsNullOrEmpty($title)) {
      $report.helper_no_window = $true
      $report.helper_exited_or_headless = $true
    } else {
      $report.errors += "Helper showed a window: hwnd=$hwnd title=$title"
    }
    Stop-Process -Id $hp.Id -Force -ErrorAction SilentlyContinue
  }

  # Also: main exe with --andvpn-helper must not leave a titled AndVPN window
  Log "Launching main exe --andvpn-helper"
  $hp2 = Start-Process -FilePath $Exe -ArgumentList "--andvpn-helper" -PassThru -WindowStyle Hidden
  Start-Sleep -Seconds 2
  if (-not $hp2.HasExited) {
    $p2 = Get-Process -Id $hp2.Id -ErrorAction SilentlyContinue
    if ($p2 -and $p2.MainWindowHandle -ne 0) {
      $report.errors += "Main --andvpn-helper created window '$($p2.MainWindowTitle)'"
      $report.helper_no_window = $false
    }
    Stop-Process -Id $hp2.Id -Force -ErrorAction SilentlyContinue
  } else {
    Log "Main-as-helper exited code=$($hp2.ExitCode)"
  }

  # --- B. Single-instance: second launch exits; one titled window ---
  Log "Launching GUI #1"
  $g1 = Start-Process -FilePath $Exe -PassThru
  $deadline = (Get-Date).AddSeconds(20)
  $title = $null
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 400
    $p = Get-Process -Id $g1.Id -ErrorAction SilentlyContinue
    if ($p -and $p.MainWindowTitle) { $title = $p.MainWindowTitle; break }
  }
  $report.gui_window_title = $title
  Log "GUI #1 title='$title'"
  if ($title -ne "AndVPN") {
    $report.errors += "Expected MainWindowTitle AndVPN, got '$title'"
  }

  Log "Launching GUI #2 (should exit via single-instance)"
  $g2 = Start-Process -FilePath $Exe -PassThru
  Start-Sleep -Seconds 4
  if ($g2.HasExited) {
    $report.single_instance_second_exits = $true
    Log "GUI #2 exited (single-instance OK)"
  } else {
    $report.errors += "Second GUI still running pid=$($g2.Id)"
    Stop-Process -Id $g2.Id -Force -ErrorAction SilentlyContinue
  }

  $guis = @(Get-Process -Name "andvpn-desktop" -ErrorAction SilentlyContinue)
  if ($guis.Count -ne 1) {
    $report.errors += "Expected exactly 1 GUI process, found $($guis.Count)"
  }

  # --- C. Desktop strip untouched ---
  $strip = Join-Path $env:USERPROFILE "Desktop\AndVPN"
  $report.desktop_strip_intact = (Test-Path $strip)
  if (-not $report.desktop_strip_intact) {
    $report.errors += "Desktop\AndVPN strip missing"
  }

  # Cleanup GUI
  Get-Process -Name "andvpn-desktop","andvpn-helper" -ErrorAction SilentlyContinue |
    Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep 1

  # Orphans: AndVPN Desktop openvpn sessions only
  $orphans = Get-CimInstance Win32_Process | Where-Object {
    $_.Name -match 'openvpn' -and $_.CommandLine -match '\\AndVPN\\OpenVPN\\andvpn-'
  }
  $report.orphans_after = @($orphans | ForEach-Object { $_.ProcessId })
  if ($report.orphans_after.Count -gt 0) {
    $report.errors += "Orphan AndVPN OpenVPN pids: $($report.orphans_after -join ',')"
    $orphans | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  }

  $report.passed = (
    $report.helper_no_window -and
    $report.helper_exited_or_headless -and
    $report.single_instance_second_exits -and
    $report.desktop_strip_intact -and
    $report.errors.Count -eq 0
  )
} catch {
  $report.errors += $_.Exception.Message
  $report.passed = $false
  Log "FAIL: $_"
}

$report | ConvertTo-Json -Depth 5 | Set-Content -Path $Json -Encoding utf8
Log "RESULT passed=$($report.passed) → $Json"
if (-not $report.passed) { exit 1 }
exit 0
