//! Best-effort teardown of **AndVPN Desktop-owned** tunnels only.
//!
//! Never touch Enoch's intentional Desktop strip (`Desktop\AndVPN`,
//! `D:\Downloads\andvpn-fix\`, SSH+OpenVPN lifeline). Matching is strict:
//! WireGuard services named `andvpn-wg-*`, RAS `AndVPN-IKEv2`, and processes
//! whose command line references AndVPN Desktop session paths under Temp /
//! LocalAppData `\AndVPN\`.

#[cfg(windows)]
use crate::vpn::win_process::silent_command;

const IKEV2_NAME: &str = "AndVPN-IKEv2";

/// Markers that identify AndVPN Desktop session artifacts (not the Desktop strip).
const OWNED_CMDLINE_MARKERS: &[&str] = &[
    r"\Temp\AndVPN\",
    r"\AndVPN\OpenVPN\andvpn-",
    r"\AndVPN\Xray\andvpn-",
    r"\AndVPN\OpenConnect\andvpn-",
    r"\AndVPN\SoftEther\andvpn-",
    "andvpn-wg-",
    "andvpn-xray-",
];

/// Paths that must **never** be treated as Desktop-owned (connectivity strip).
const FORBIDDEN_CMDLINE_MARKERS: &[&str] = &[
    r"\Desktop\AndVPN\",
    r"\andvpn-fix\",
    r"Downloads\andvpn-fix",
];

/// Tear down any AndVPN Desktop orphans left after quit / failed disconnect.
/// Safe to call repeatedly. Never kills arbitrary `openvpn.exe`.
pub fn cleanup_owned_orphans() {
    #[cfg(windows)]
    {
        uninstall_owned_wireguard_services();
        kill_owned_engine_processes();
        crate::vpn::backend::restore_owned_proxy_best_effort();
        disconnect_owned_ikev2();
    }
}

/// Heal any Windows system proxy state left behind by an ungraceful V2Ray exit.
pub fn recover_stale_v2ray_proxy() {
    #[cfg(windows)]
    {
        kill_owned_xray_processes();
        crate::vpn::backend::restore_owned_proxy_best_effort();
    }
}

#[cfg(windows)]
fn kill_owned_xray_processes() {
    let script = r#"
$ErrorActionPreference='SilentlyContinue'
$markers = @('\Temp\AndVPN\', '\AndVPN\Xray\andvpn-', 'andvpn-xray-')
Get-CimInstance Win32_Process | Where-Object {
  $n = $_.Name
  if (-not $n) { return $false }
  $base = ($n -replace '\.exe$','').ToLowerInvariant()
  if (@('xray','v2ray') -notcontains $base) { return $false }
  $cmd = [string]$_.CommandLine
  if ([string]::IsNullOrWhiteSpace($cmd)) { return $false }
  foreach ($m in $markers) {
    if ($cmd -like ('*' + $m + '*')) { return $true }
  }
  return $false
} | ForEach-Object {
  try { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue } catch {}
}
"#;
    let _ = silent_command("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ])
        .output();
}

#[cfg(windows)]
fn uninstall_owned_wireguard_services() {
    let Ok(output) = silent_command("sc.exe")
        .args(["query", "type=", "service", "state=", "all"])
        .output()
    else {
        return;
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let mut names = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        let rest = trimmed
            .strip_prefix("SERVICE_NAME:")
            .or_else(|| trimmed.strip_prefix("SERVICE_NAME :"));
        if let Some(rest) = rest {
            let name = rest.trim();
            if name.to_ascii_lowercase().starts_with("andvpn-wg-") {
                names.push(name.to_string());
            }
        }
    }
    if names.is_empty() {
        return;
    }

    if let Some(exe) = crate::vpn::engines::find_wireguard_exe() {
        for name in &names {
            let args = format!("/uninstalltunnelservice \"{name}\"");
            let _ = crate::vpn::backend::run_elevated_wait(&exe, &args);
        }
    } else {
        for name in &names {
            let _ = silent_command("sc.exe").args(["stop", name]).output();
            let _ = silent_command("sc.exe").args(["delete", name]).output();
        }
    }
}

#[cfg(windows)]
fn kill_owned_engine_processes() {
    // PowerShell filters by AndVPN Desktop session markers only.
    // One-shot cleanup — not a poll loop. Still CREATE_NO_WINDOW.
    let script = r#"
$ErrorActionPreference='SilentlyContinue'
$markers = @(
  '\Temp\AndVPN\',
  '\AndVPN\OpenVPN\andvpn-',
  '\AndVPN\Xray\andvpn-',
  '\AndVPN\OpenConnect\andvpn-',
  '\AndVPN\SoftEther\andvpn-',
  'andvpn-wg-',
  'andvpn-xray-'
)
$forbidden = @(
  '\Desktop\AndVPN\',
  '\andvpn-fix\',
  'Downloads\andvpn-fix'
)
$names = @('openvpn','xray','v2ray','openconnect','vpncmd','wireguard','wg')
Get-CimInstance Win32_Process | Where-Object {
  $n = $_.Name
  if (-not $n) { return $false }
  $base = ($n -replace '\.exe$','').ToLowerInvariant()
  if ($names -notcontains $base) { return $false }
  $cmd = [string]$_.CommandLine
  if ([string]::IsNullOrWhiteSpace($cmd)) { return $false }
  foreach ($f in $forbidden) {
    if ($cmd -like ('*' + $f + '*')) { return $false }
  }
  foreach ($m in $markers) {
    if ($cmd -like ('*' + $m + '*')) { return $true }
  }
  return $false
} | ForEach-Object {
  try { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue } catch {}
}
"#;
    let _ = silent_command("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ])
        .output();
}

#[cfg(windows)]
fn disconnect_owned_ikev2() {
    let name = IKEV2_NAME.replace('\'', "''");
    let script = format!(
        "rasdial.exe '{name}' /disconnect 2>$null; \
         Remove-VpnConnection -Name '{name}' -Force -ErrorAction SilentlyContinue"
    );
    let _ = silent_command("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ])
        .output();
}

/// True when a command line looks like AndVPN Desktop's (unit-tested).
pub fn is_owned_cmdline(cmd: &str) -> bool {
    let lower = cmd.to_ascii_lowercase();
    if FORBIDDEN_CMDLINE_MARKERS
        .iter()
        .any(|m| lower.contains(&m.to_ascii_lowercase()))
    {
        return false;
    }
    OWNED_CMDLINE_MARKERS
        .iter()
        .any(|m| lower.contains(&m.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owns_desktop_temp_sessions_only() {
        assert!(is_owned_cmdline(
            r"C:\Windows\Temp\AndVPN\OpenVPN\andvpn-abc.ovpn"
        ));
        assert!(is_owned_cmdline(
            r"xray.exe run -c C:\Users\x\AppData\Local\Temp\AndVPN\Xray\andvpn-1.json"
        ));
        assert!(is_owned_cmdline(
            r"wireguard.exe /installtunnelservice andvpn-wg-deadbeef"
        ));
    }

    #[test]
    fn never_owns_desktop_strip_or_fix() {
        assert!(!is_owned_cmdline(
            r"openvpn.exe --config D:\Downloads\andvpn-fix\002-tcp-via-ssh.ovpn"
        ));
        assert!(!is_owned_cmdline(
            r"C:\Users\HetawkObg\Desktop\AndVPN\1-Connect.bat"
        ));
        assert!(!is_owned_cmdline(
            r"C:\Program Files\OpenVPN\bin\openvpn.exe --config client.ovpn"
        ));
    }
}
