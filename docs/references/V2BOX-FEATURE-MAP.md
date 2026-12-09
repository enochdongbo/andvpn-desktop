# V2Box → AndVPN feature map

Reference screenshots: [`v2box-configuration-guide/`](./v2box-configuration-guide/) (35 PNGs). Canonical copy also lives under `py/PUI/network/vpn-networking/vnet-connect/v2box-configuration-guide/` (Hetawk/network, private).

Goal: bring V2Box-class tunnel/DNS/routing/subscription/speed-test controls into AndVPN Desktop without copying Apple-only or provider-specific UX wholesale. Prefer multi-protocol, multi-user, security-first defaults.

**Design rule:** V2Box PNGs are **capability / clarity reference only**. Do **not** clone V2Box layout, skin, iOS list chrome, or purple/cream AI aesthetics. Keep AndVPN Desktop’s existing language (navy gradient shell, Connect orb, protocol/server pills, traffic card, bottom text nav).

| V2Box area | Screenshots | AndVPN target | Status |
|---|---|---|---|
| Config list / headers | `01.01.*` | Profiles + Connect protocol picker | Exists |
| Device / settings sections | `02.01.*` | Settings hub sections | Exists (partial) |
| Appearance / theme / nav | `02.02.01` | Theme + nav polish | Later |
| Tunnel core (sleep, mux) | `03.01.01` | Advanced tunnel options | Later (V2Ray mux) |
| Kill switch | `03.01.02` | Settings → Tunnel: kill switch toggle + reconnect apply | Foundation UI + state |
| Enforce routes / include all nets | `03.01.02`–`03.01.03` | Settings → Tunnel: routing mode toggles | Foundation UI + state |
| DNS overview / FakeDNS / strategy | `04.01`–`04.02` | Settings → DNS panel | Foundation UI + V2Ray merge |
| DNS servers (DoU/DoH) / domestic | `04.02`–`04.03` | DNS server list (user-editable) | Foundation list |
| DNS options | `04.04.01` | Nested DNS options | Scaffold |
| Routing domain strategy | `05.01.*` | Settings → Routing domain strategy | Foundation + V2Ray merge |
| Routing rules (geo/domain/ip) | `05.02.*` | Rule list (geosite/geoip-aware) | Scaffold + model |
| Geo assets | `05.03.*` | Keep bundled/app-data geo; import UI later | Do not break current geo |
| Subscription options | `06.01.*` | Subscription prefs (auto-update, UA, HWID header) | Foundation prefs |
| Speed test methods | `07.01.*` | Settings → Speed test panel | Scaffold UI + state |
| Advanced / proxy share / on-demand | `08.01`–`08.03` | Later (Windows sharing ≠ iOS NE) | Deferred |
| iCloud backup | `08.04.01` | N/A on desktop; use profile export | Out of scope |

## Integration notes

- **Reconnect to apply** for kill switch / DNS / routing when the live session cannot hot-swap safely.
- **No hardcoded secrets** — DNS endpoints and geosite tags are user/config-driven; defaults use public resolvers only.
- **Preserve working V2Ray geo** — rule scaffolding must not strip existing `routing` / geo assets from imported full Xray JSON unless the user opts into AndVPN-managed rules.
- **OpenVPN DNS** — apply only via safe `dhcp-option DNS` paths when the OpenVPN backend accepts options; otherwise keep UI state until wired.
