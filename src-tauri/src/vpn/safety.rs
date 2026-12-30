//! OpenVPN and wg-quick profiles can name programs to run, and the app runs both
//! with administrator rights. A profile that does so is refused: an imported
//! file must never be able to run anything.

/// OpenVPN options that run a program, load code, read another file of options
/// or write a file of the profile's choosing.
const OPENVPN_REFUSED: &[&str] = &[
    "up",
    "down",
    "route-up",
    "route-pre-down",
    "ipchange",
    "client-connect",
    "client-disconnect",
    "client-crresponse",
    "learn-address",
    "auth-user-pass-verify",
    "tls-verify",
    "tls-crypt-v2-verify",
    "tls-export-cert",
    "dns-updown",
    "script-security",
    "plugin",
    "iproute",
    "engine",
    "providers",
    "pkcs11-providers",
    "config",
    "cd",
    "chroot",
    "log",
    "log-append",
    "status",
    "writepid",
    "replay-persist",
    "management",
];

/// wg-quick runs these through a shell, or writes the file back.
const WIREGUARD_REFUSED: &[&str] = &["preup", "postup", "predown", "postdown", "saveconfig"];

/// Blocks holding keys and certificates, not options.
const DATA_BLOCKS: &[&str] = &[
    "ca",
    "cert",
    "key",
    "extra-certs",
    "tls-auth",
    "tls-crypt",
    "tls-crypt-v2",
    "pkcs12",
    "secret",
    "dh",
];

fn refused(what: &str) -> String {
    format!(
        "This profile asks to run \"{what}\", which could take over this computer. \
         Remove that line, or use a profile from your AndVPN account."
    )
}

/// The first word of an OpenVPN line as OpenVPN reads it: quotes, backslashes
/// and a leading "--" do not hide an option.
fn option_name(line: &str) -> String {
    let word = line.split_whitespace().next().unwrap_or("");
    let plain: String = word
        .chars()
        .filter(|c| !matches!(c, '"' | '\'' | '\\'))
        .collect();
    plain.trim_start_matches('-').to_ascii_lowercase()
}

fn check_openvpn(config: &str) -> Result<(), String> {
    let mut data: Option<String> = None;
    for raw in config.split('\n') {
        // OpenVPN reads 255 bytes at a time: a longer line would be cut into
        // pieces that are read as lines of their own.
        if raw.len() > 254 {
            return Err("This profile has a line that is too long to be safe.".into());
        }
        let line = raw.trim().trim_start_matches('\u{feff}').trim();
        if let Some(block) = &data {
            // OpenVPN ends a block on any line that starts with the end tag.
            if line
                .to_ascii_lowercase()
                .starts_with(&format!("</{block}>"))
            {
                data = None;
            }
            continue;
        }
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('<') {
            let tag = line.trim_matches(['<', '>', '/']).to_ascii_lowercase();
            if !line.starts_with("</") && DATA_BLOCKS.contains(&tag.as_str()) {
                data = Some(tag);
            }
            continue;
        }
        let name = option_name(line);
        if OPENVPN_REFUSED.contains(&name.as_str()) {
            return Err(refused(&name));
        }
    }
    Ok(())
}

fn check_wireguard(config: &str) -> Result<(), String> {
    // Only "\n" ends a line for wg-quick: a "\r" is just a space to it.
    for raw in config.split('\n') {
        let line = raw.split('#').next().unwrap_or("");
        let Some((key, _)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        if WIREGUARD_REFUSED.contains(&key.as_str()) {
            return Err(refused(&key));
        }
    }
    Ok(())
}

/// Refuses a profile of `protocol` that could run code. Other types build their
/// own settings from single fields, so there is nothing to check in their text.
pub fn check_profile(protocol: &str, config: &str) -> Result<(), String> {
    match protocol.trim().to_ascii_uppercase().as_str() {
        "OPENVPN" => check_openvpn(config),
        "WIREGUARD" | "AMNEZIAWG" => check_wireguard(config),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::check_profile;

    #[test]
    fn openvpn_commands_are_refused() {
        for bad in [
            "client\nup /tmp/x.sh",
            "client\r\n  script-security 2\r\n",
            "--plugin /tmp/x.so",
            "\"up\" /tmp/x",
            "u\\p /tmp/x",
            "<connection>\nremote a 1\nup /tmp/x\n</connection>",
            "<ca>\nAAAA\n</ca>\nroute-up /tmp/x",
            "log /etc/passwd",
            "<ca>\n</ca>x\nup /tmp/x\n</ca>",
            &format!("# {}up /tmp/x", "a".repeat(253)),
        ] {
            assert!(check_profile("OPENVPN", bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn wireguard_commands_are_refused() {
        assert!(check_profile("WIREGUARD", "PostUp\r= /tmp/x").is_err());
        for key in ["PostUp", "preup", "PreDown", "POSTDOWN", "SaveConfig"] {
            let bad = format!("[Interface]\nPrivateKey = a\n  {key} = rm -rf /\n");
            assert!(check_profile("WIREGUARD", &bad).is_err(), "{key}");
            assert!(check_profile("AMNEZIAWG", &bad).is_err(), "{key}");
        }
    }

    #[test]
    fn ordinary_profiles_pass() {
        let ovpn = "client\ndev tun\nproto udp\nremote vpn.example.com 1194\n\
                    setenv opt block-outside-dns\nverb 3\n<ca>\nup\nlog\n</ca>\n";
        assert_eq!(check_profile("OPENVPN", ovpn), Ok(()));
        let wg = "[Interface]\nPrivateKey = a\nAddress = 10.0.0.2/32\nDNS = 1.1.1.1\n\
                  # PostUp = not used\nJc = 4\n[Peer]\nPublicKey = b\nEndpoint = a:51820\n";
        assert_eq!(check_profile("AMNEZIAWG", wg), Ok(()));
    }
}
