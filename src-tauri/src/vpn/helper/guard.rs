//! What the elevated helper accepts: its password, and which programs it runs.

use std::fmt::Write as _;

/// 32 random bytes from the system, as 64 hex characters.
pub fn new_token() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    }))
}

/// Earlier versions made the password from the process id and the clock, which
/// another account on the computer could guess. Those are not accepted.
pub fn is_strong_token(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Full path of a Windows tool, so that nothing on PATH can stand in for it.
pub fn system32(relative: &str) -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    format!(r"{root}\System32\{relative}")
}

/// The program to start for a request, or why it is refused. Only the tunnel
/// engines and Windows PowerShell are ever asked for by the app.
pub fn allowed_program(requested: &str) -> Result<String, String> {
    let refused = || format!("AndVPN Helper does not run this program: {requested}");
    let lower = requested.replace('/', "\\").to_ascii_lowercase();
    if lower == "powershell.exe" {
        return Ok(system32(r"WindowsPowerShell\v1.0\powershell.exe"));
    }
    // Windows also writes a drive path as \\?\C:\..., and the app's own folder
    // can come in that form.
    let plain = lower.strip_prefix(r"\\?\").unwrap_or(&lower);
    let parts: Vec<&str> = plain.split('\\').collect();
    let on_a_drive = parts
        .first()
        .is_some_and(|d| d.len() == 2 && d.ends_with(':'));
    if !on_a_drive || parts.iter().any(|p| *p == ".." || *p == ".") {
        return Err(refused());
    }
    if !matches!(parts.last(), Some(&"wireguard.exe" | &"openvpn.exe")) {
        return Err(refused());
    }
    // Where AndVPN keeps its engines, or an installed copy under Program Files.
    let folders = &parts[1..parts.len() - 1];
    let ours = folders.contains(&"engines");
    let installed = folders
        .first()
        .is_some_and(|f| *f == "program files" || *f == "program files (x86)");
    if ours || installed {
        Ok(requested.to_string())
    } else {
        Err(refused())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_random_and_old_ones_are_not_accepted() {
        let a = new_token().unwrap();
        assert!(is_strong_token(&a));
        assert_ne!(a, new_token().unwrap());
        assert!(!is_strong_token("andvpn-1a2b-17f3c9d0a1b2c3d4"));
        assert!(!is_strong_token("andvpn-seed-17f3c9d0a1b2c3d4"));
    }

    #[test]
    fn only_the_engines_and_powershell_run() {
        for ok in [
            r"C:\Users\a\AppData\Local\AndVPN\engines\wireguard\wireguard.exe",
            r"C:\Users\a\AppData\Roaming\app\engines\openvpn\extract\bin\openvpn.exe",
            r"C:\Program Files\OpenVPN\bin\openvpn.exe",
            r"\\?\C:\Users\a\AppData\Local\AndVPN\engines\openvpn\bin\openvpn.exe",
        ] {
            assert_eq!(allowed_program(ok).as_deref(), Ok(ok));
        }
        assert!(allowed_program("powershell.exe")
            .unwrap()
            .contains("System32"));
        for bad in [
            "cmd.exe",
            "openvpn.exe",
            r"C:\Temp\evil.exe",
            r"C:\Temp\openvpn.exe",
            r"C:\Temp\powershell.exe",
            r"C:\x\engines\..\..\Temp\openvpn.exe",
            r"C:\x\engines\openvpn\evil.exe",
            r"\\host\share\engines\openvpn.exe",
            r"\\?\UNC\host\share\engines\openvpn.exe",
        ] {
            assert!(allowed_program(bad).is_err(), "{bad}");
        }
    }
}
