## AndVPN Desktop 0.1.14

- OpenVPN now tries profile remotes first (same order as standalone OpenVPN Connect), then optional local TCP forwards, then TCP 9443 as a last resort — never nginx :443.
- Failed OpenVPN attempts keep diagnostics under `%LOCALAPPDATA%\AndVPN\OpenVPN\last-failure.log`.
- Release workflow publishes Windows, macOS (x64/arm64), and Linux installers with signed updater bundles.
