# V2Box → AndVPN feature map

Reference screenshots: [`v2box-configuration-guide/`](./v2box-configuration-guide/) (35 PNGs). Canonical copy also lives under `py/PUI/network/vpn-networking/vnet-connect/v2box-configuration-guide/` (Hetawk/network, private).

Goal: bring V2Box-class tunnel/DNS/routing/subscription/speed-test controls into AndVPN Desktop without copying Apple-only or provider-specific UX wholesale. Prefer multi-protocol, multi-user, security-first defaults.

**Design rule:** V2Box PNGs are **capability / clarity reference only**. Do **not** clone V2Box layout, skin, iOS list chrome, or purple/cream AI aesthetics. Keep AndVPN Desktop’s existing language (navy gradient shell, Connect orb, protocol/server pills, traffic card, bottom text nav).

| V2Box area | Screenshots | AndVPN target | Status |
|---|---|---|---|
| Config list / headers | `01.01.01`–`01.01.02` | Compact Profiles rows + Ping All + Sort by + Connect picker | **Done** (0.1.22–0.1.24) |
| Config share sheet | `01.01.03`–`01.01.04` | Per-profile Share: QR + Copy URI + Copy JSON + Export `.andvpn` | **Done** (0.1.25) |
| Device / settings sections | `02.01.*` | Settings hub sections | **Done** (AndVPN sectioned hub) |
| Appearance / theme / nav | `02.02.01` | Theme + nav polish | Remaining (keep AndVPN chrome) |
| Tunnel core (sleep, mux, memory) | `03.01.01` | Advanced tunnel options | Remaining (mux / sleep later) |
| Kill switch / enforce / include all | `03.01.02` | Settings → Tunnel toggles + reconnect note | **Done** (UI + persistence; OS enforce remaining) |
| Traffic inclusion (local / APNs / cellular) | `03.01.03` | Include local networks (+ Apple-only N/A) | **Done** local; APNs/cellular out of scope on desktop |
| DNS overview / FakeDNS / strategy | `04.01`–`04.02` | Settings → DNS panel | **Done** |
| DNS servers list (DoU/DoH/DoT) | `04.02.01` | Editable server list + transport | **Done** (UI + Xray merge incl. DoH) |
| Query strategy menu | `04.02.02` | UseIP / UseIPv4 / UseIPv6 | **Done** |
| Remote / domestic DNS | `04.03.01` | Split DNS fields + cn geosite hint | **Done** |
| DNS options | `04.04.01` | Log / cache / fallback toggles | **Done** (merged into V2Ray DNS object) |
| Routing domain strategy | `05.01.*` | AsIs / IPIfNonMatch / IPOnDemand | **Done** |
| Routing rules list / reorder / new rule | `05.02.*` | Rule list, ↑↓, editor (domain/IP/geo/port/proto/net) | **Done** (UI + persistence + prepend merge) |
| Geo assets list / import / download | `05.03.*` | Source + file/URL/download hooks | **Done** (hooks + status note; file apply remaining) |
| Subscription options / UA | `06.01.*` | Auto-update, HWID, UA presets + custom | **Done** (prefs; HTTP wire remaining) |
| Speed test methods / endpoints | `07.01.*` | Method, timeout, concurrent, google/cf/baidu | **Done** (prefs + Profiles Ping probe) |
| Advanced / proxy share / on-demand | `08.01`–`08.03` | Settings → Advanced scaffold | **Done** scaffold; LAN bind / NE rules remaining |
| iCloud backup | `08.04.01` | N/A on desktop; use profile export | Out of scope |

## Per-screenshot checklist

| ID | Capability extracted | AndVPN |
|---|---|---|
| `01.01.01`–`01.01.02` | Config list, Sort by Ping, Ping All, ms badges | Compact Profiles — done (0.1.24) |
| `01.01.03`–`01.01.04` | Per-config Share icon + sheet (QR, Copy URI, Copy JSON) | Profiles Share — done (0.1.25); desktop also exports `.andvpn` |
| `02.01.01`–`02.01.02` | Device + settings sections | Settings hub — done |
| `02.02.01` | Theme / nav style | Remaining (preserve AndVPN chrome) |
| `03.01.01` | Persist / TUN / mux / sleep / memory | Remaining |
| `03.01.02` | Kill switch, enforce routes, include all | UI+state done; OS enforce remaining |
| `03.01.03` | Include local / APNs / cellular | Local done; Apple cellular N/A |
| `04.01.01` | FakeDNS, options entry, strategy, servers | Done |
| `04.02.01` | DoU/DoH/DoT server list | Done |
| `04.02.02` | Query strategy menu | Done |
| `04.03.01` | Remote / domestic servers | Done |
| `04.04.01` | DNS log / cache / fallback options | Done |
| `05.01.01`–`05.01.03` | Domain strategy + help | Done |
| `05.02.01`–`05.02.04` | Rules list, reorder, new-rule criteria | Done |
| `05.03.01`–`05.03.03` | Geo source, import, download progress | Hooks done; download I/O remaining |
| `06.01.01`–`06.01.02` | Auto update, HWID, UA Default/Custom | Done prefs |
| `07.01.01`–`07.01.04` | Connection/TCP/ICMP + endpoints | Done prefs |
| `08.01.01` | Advanced hub | Scaffold done |
| `08.02.01`–`08.02.02` | Proxy share interface/port | Scaffold done |
| `08.03.01`–`08.03.02` | On-demand rules / Pro | Scaffold done |
| `08.04.01` | iCloud backup | Out of scope |

## Integration notes

- **Reconnect to apply** for kill switch / DNS / routing when the live session cannot hot-swap safely.
- **No hardcoded secrets** — DNS endpoints and geosite tags are user/config-driven; defaults use public resolvers only.
- **Preserve working V2Ray geo** — rule scaffolding must not strip existing `routing` / geo assets from imported full Xray JSON unless the user opts into AndVPN-managed rules (`manageRules`).
- **OpenVPN DNS** — apply only via safe `dhcp-option DNS` paths when the OpenVPN backend accepts options; otherwise keep UI state until wired.
- **Kill switch / route enforce** — preferences persist and surface on Connect chips; Windows helper / WFP enforcement is the next backend step.
- **Geo download** — Settings queues import/download intent into `geoAssets.statusNote`; actual `.dat` write stays behind a future Tauri command so bundled geo is never clobbered blindly.
