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
    stubBanner: "Tunnel helpers not wired yet — status is a desktop stub.",
    protocol: "Protocol",
    subscription: "Subscription",
    noConfig: "Import a .andvpn config to unlock your devices.",
    duration: "Duration",
  },
  servers: {
    title: "Locations",
    subtitle: "Pick a region. Endpoint rewrite lands with real tunnel helpers.",
    load: "Load",
    current: "Current",
    empty: "No servers yet",
  },
  settings: {
    title: "Settings",
    language: "Language",
    languageHint: "English first; Chinese strings are ready when needed.",
    about: "About",
    aboutBody:
      "Cross-platform desktop rebuild (Tauri + Rust + Vue). Replaces separate Windows C# and macOS Swift shells.",
    privileges: "Privileges",
    privilegesBody:
      "Real tunnels need elevation: WireGuard/Wintun or OpenVPN on Windows; Network Extension companions on macOS.",
    baseUrl: "API host",
    version: "Version",
  },
} as const;
