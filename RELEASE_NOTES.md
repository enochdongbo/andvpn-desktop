## AndVPN Desktop 0.1.17

**Production — Windows / macOS / Linux**

- **OpenVPN (Windows):** prefer reachable public TCP `9443` when the probe succeeds; require a post-ready stability window before Connected; abort flapping tunnels with clear failure + **V2Ray** fallback (no Connected black-hole).
- Localhost TCP-forward / optional SSH assist only when direct OpenVPN TCP is unreachable (still off by default; no hardcoded hosts/keys).
- Profile remotes + TCP `9443` last-resort when public TCP is closed; never inject nginx `:443`.
- Live WireGuard, OpenVPN, OpenConnect, and V2Ray tunnels on macOS and Linux.
- Residual limits: one-time admin on macOS/Linux for WG/OpenVPN/OpenConnect; Gatekeeper until Apple notarization secrets exist; IKEv2/SoftEther remain Windows-ready / planned elsewhere.
