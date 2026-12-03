export default {
  brand: "AndVPN",
  tagline: "One client. Every protocol.",
  nav: {
    connect: "Connect",
    servers: "Servers",
    settings: "Settings",
  },
  connect: {
    ready: "Ready to connect",
    connected: "Connected",
    connecting: "Connecting…",
    disconnecting: "Disconnecting…",
    failed: "Connection failed",
    actionConnect: "Connect",
    actionDisconnect: "Disconnect",
    stubBanner:
      "AndVPN is a meta-client: import a multi-protocol .andvpn, then pick WireGuard / OpenVPN / V2Ray / IKEv2 / SoftEther / OpenConnect.",
    plannedBanner:
      "{protocol} helper is planned on this OS — connect will explain what’s missing (system engine / NE companion).",
    engineMissingBanner:
      "{protocol} is wired — install the system engine (or optional sidecar) if connect reports it missing.",
    liveBanner: "Live OS tunnel is up.",
    needConfig: "Import a .andvpn config first (Settings) so the selected protocol has a profile.",
    protocol: "Protocol",
    server: "Server",
    subscription: "Subscription",
    noConfig: "Import a .andvpn or protocol profile to unlock connect.",
    duration: "Duration",
  },
  protocol: {
    choose: "Choose protocol",
    done: "Done",
    ready: "Ready",
    planned: "Planned",
    unavailable: "Unavailable",
    inConfig: "In config",
    missingConfig: "No profile",
  },
  servers: {
    title: "Locations",
    subtitle:
      "Servers come from your imported .andvpn (dashboard bundle). Until then: live API if public, else a primary-host placeholder.",
    load: "Load",
    current: "Current",
    empty: "No servers yet — import a config in Settings.",
  },
  settings: {
    title: "Settings",
    language: "Language",
    languageHint: "English first; Chinese strings are ready when needed.",
    protocols: "Protocol backends",
    protocolsHint:
      "Slim install: engines stay system-installed or optional sidecars. Base app only orchestrates.",
    about: "About",
    aboutBody:
      "Cross-platform desktop (Tauri + Rust + Vue) for Windows, macOS, and Linux. Meta-protocol over the AndVPN API — not WireGuard-only.",
    privileges: "Privileges",
    privilegesBody:
      "Windows elevates system helpers; macOS uses a Network Extension companion; Linux shells out to wg-quick / openvpn / nmcli / xray.",
    baseUrl: "API host",
    version: "Version",
  },
  import: {
    title: "Config import",
    hint: "Paste or choose a multi-protocol .andvpn (v1 JSON or v2 manifest), andvpn:// link, or a single WireGuard .conf.",
    chooseFile: "Choose file",
    pasteLabel: "Paste config",
    pastePlaceholder: "{ … } or [Interface] / [Peer] …",
    apply: "Import paste",
    loaded: "Loaded: {name}",
    clear: "Clear",
  },
} as const;
