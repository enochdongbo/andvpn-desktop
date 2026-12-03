//! Map raw engine / OS / PowerShell noise into short AndVPN-branded copy.
//! Never surface wireguard.exe paths, Start-Process dumps, or OpenVPN brand UAC text.

/// Public EN string used when the user cancels the one-time AndVPN Helper UAC.
pub const HELPER_PERMISSION_NEEDED_EN: &str =
    "AndVPN needs one-time permission to install its network helper. \
     Approve AndVPN when Windows asks, then tap Connect again.";

/// Public zh string (kept ASCII-safe in Rust; UI i18n can override by code).
pub const HELPER_PERMISSION_NEEDED_ZH: &str =
    "AndVPN 需要一次性权限以安装网络助手。请在 Windows 提示时批准 AndVPN，然后再次点击连接。";

const HELPER_CODE: &str = "andvpn_helper_permission_needed";

/// Stable machine code the UI can map to EN+zh.
pub fn helper_permission_code() -> &'static str {
    HELPER_CODE
}

pub fn is_helper_permission_error(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    lower.contains(HELPER_CODE)
        || lower.contains("one-time permission")
        || lower.contains("network helper")
        || lower.contains("一次性权限")
        || lower.contains("网络助手")
}

/// Collapse raw stderr / stack traces into a short user-facing sentence.
pub fn sanitize_user_error(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Connection failed. Try again.".into();
    }

    let lower = trimmed.to_ascii_lowercase();

    // UAC cancel / elevation refused → AndVPN helper framing (never WireGuard/OpenVPN).
    if lower.contains("canceled by the user")
        || lower.contains("cancelled by the user")
        || lower.contains("operation was canceled")
        || lower.contains("operation was cancelled")
        || lower.contains("uac cancelled")
        || lower.contains("uac canceled")
        || lower.contains("1223")
        || lower.contains("administrator approval was cancelled")
        || lower.contains("administrator approval was canceled")
        || lower.contains("start-process returned no process")
        || lower.contains("helper_permission")
        || lower.contains(HELPER_CODE)
        || (lower.contains("runas") && (lower.contains("cancel") || lower.contains("denied")))
    {
        return format!("{HELPER_CODE}: {HELPER_PERMISSION_NEEDED_EN}");
    }

    if lower.contains("helper is not running")
        || lower.contains("could not start andvpn helper")
        || lower.contains("helper did not become ready")
    {
        return format!("{HELPER_CODE}: {HELPER_PERMISSION_NEEDED_EN}");
    }

    // Strip PowerShell / CategoryInfo dumps and path leaks.
    if lower.contains("categoryinfo")
        || lower.contains("fullyqualifiederrorid")
        || lower.contains("start-process")
        || lower.contains("powershell")
        || lower.contains("wireguard.exe")
        || lower.contains(r"program files\wireguard")
        || lower.contains("openvpn.exe")
        || lower.contains("run manually:")
    {
        if lower.contains("cancel") || lower.contains("denied") || lower.contains("elevat") {
            return format!("{HELPER_CODE}: {HELPER_PERMISSION_NEEDED_EN}");
        }
        return "AndVPN could not configure the network tunnel. Open Settings to check \
                AndVPN Helper status, then try Connect again."
            .into();
    }

    // Soften leftover product names in short messages.
    let mut out = trimmed.to_string();
    for (from, to) in [
        ("WireGuard", "AndVPN"),
        ("wireguard", "AndVPN"),
        ("OpenVPN", "AndVPN"),
        ("openvpn", "AndVPN"),
        ("PowerShell", "system"),
        ("powershell", "system"),
    ] {
        out = out.replace(from, to);
    }

    // Cap length — Connect card must stay readable.
    const MAX: usize = 220;
    if out.chars().count() > MAX {
        let shortened: String = out.chars().take(MAX).collect();
        format!("{shortened}…")
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uac_cancel_becomes_andvpn_helper_copy() {
        let raw = "Could not start elevated WireGuard (elevated process exited exit code: 1: \
                   Start-Process : This command cannot be run due to the error: \
                   The operation was canceled by the user.\n\
                   + CategoryInfo : InvalidOperation\n\
                   Run manually: \"C:\\Program Files\\WireGuard\\wireguard.exe\" /installtunnelservice";
        let s = sanitize_user_error(raw);
        assert!(s.contains("AndVPN"));
        assert!(!s.to_ascii_lowercase().contains("wireguard.exe"));
        assert!(!s.contains("Start-Process"));
        assert!(!s.contains(r"Program Files"));
        assert!(is_helper_permission_error(&s));
    }

    #[test]
    fn openvpn_cancel_sanitized() {
        let raw =
            "Administrator approval was cancelled. OpenVPN needs permission to configure the Windows tunnel adapter.";
        let s = sanitize_user_error(raw);
        assert!(s.contains("AndVPN"));
        assert!(!s.contains("OpenVPN"));
    }

    #[test]
    fn short_clean_message_passes() {
        let s = sanitize_user_error("No config blob — import a profile first.");
        assert!(s.contains("import"));
    }
}
