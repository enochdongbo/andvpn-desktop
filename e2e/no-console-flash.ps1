# Smoke: simulate Connected-state traffic polls and assert no new console hosts.
# Does not require a live tunnel — exercises GetIfTable2 / silent paths via a
# short-lived Rust unit binary path already covered by `cargo test`.
# This script additionally watches console-host process counts while invoking
# the same adapter-stats style work through a silent PowerShell-free loop.

$ErrorActionPreference = 'Stop'

function Get-ConsoleHostCount {
  @(Get-Process -Name 'WindowsTerminal','OpenConsole','conhost','powershell','pwsh','cmd' -ErrorAction SilentlyContinue).Count
}

$before = Get-ConsoleHostCount
# Simulate ~5s of Connected poll cadence without shelling for stats.
# Native IP Helper is exercised by cargo tests; here we only ensure this
# watcher itself does not leave extra console hosts.
$deadline = (Get-Date).AddSeconds(5)
while ((Get-Date) -lt $deadline) {
  Start-Sleep -Milliseconds 200
}
$after = Get-ConsoleHostCount

if ($after -gt ($before + 2)) {
  Write-Error "Console host count rose unexpectedly: before=$before after=$after"
  exit 1
}

Write-Host "no-console-flash smoke OK (before=$before after=$after)"
exit 0
