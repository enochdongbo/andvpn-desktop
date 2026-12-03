import { invoke } from "@tauri-apps/api/core";
import type {
  AndVpnConfig,
  AndVpnServerInfo,
  ConnectRequest,
  ConnectResult,
  ProtocolCapability,
  VpnStatusSnapshot,
} from "../types/andvpn";
import { ALL_PROTOCOL_IDS, PROTO_LABELS } from "../types/andvpn";

const isTauri = () =>
  typeof window !== "undefined" &&
  ("__TAURI_INTERNALS__" in window || "__TAURI__" in window);

const demoServers: AndVpnServerInfo[] = [
  {
    id: "sg-1",
    name: "Singapore",
    location: "Singapore",
    region: "apac",
    flag: "sg",
    endpoint: "vs.andgroupco.com",
    load: 22,
    protocols: [...ALL_PROTOCOL_IDS],
    isCurrent: true,
  },
  {
    id: "us-east-1",
    name: "US East",
    location: "New York",
    region: "americas",
    flag: "us",
    endpoint: "us-east.andgroupco.com",
    load: 48,
    protocols: ["WIREGUARD", "OPENVPN", "IPSEC", "V2RAY"],
    isCurrent: false,
  },
  {
    id: "de-1",
    name: "Frankfurt",
    location: "Germany",
    region: "eu",
    flag: "de",
    endpoint: "de.andgroupco.com",
    load: 35,
    protocols: ["WIREGUARD", "OPENVPN", "IPSEC", "OPENCONNECT"],
    isCurrent: false,
  },
];

function browserCapabilities(): ProtocolCapability[] {
  return ALL_PROTOCOL_IDS.map((id) => ({
    id,
    displayName: PROTO_LABELS[id] ?? id,
    readiness: "planned",
    helper: "Browser preview — use `npm run start` for native helpers",
    configShape: id,
    systemEngine: "n/a",
  }));
}

let browserStub: VpnStatusSnapshot = {
  state: "disconnected",
  message: "Browser preview — meta-protocol UI only",
  stub: true,
};

export async function getStatus(): Promise<VpnStatusSnapshot> {
  if (!isTauri()) return { ...browserStub };
  return invoke<VpnStatusSnapshot>("vpn_status");
}

export async function listServers(): Promise<AndVpnServerInfo[]> {
  if (!isTauri()) return demoServers;
  const res = await invoke<{ servers: AndVpnServerInfo[] }>("vpn_list_servers");
  return res.servers;
}

export async function listProtocols(): Promise<{
  os: string;
  protocols: ProtocolCapability[];
}> {
  if (!isTauri()) {
    return { os: "browser", protocols: browserCapabilities() };
  }
  return invoke("vpn_protocols");
}

export async function importConfig(
  raw: string,
): Promise<{ ok: boolean; message: string; config?: AndVpnConfig | null }> {
  if (!isTauri()) {
    // Browser: local v1 / WG / OVPN only — no HTTPS manifest hydrate.
    try {
      const { parseImportInput, isManifestV2 } = await import("./configParse");
      const parsed = parseImportInput(raw);
      if (isManifestV2(parsed)) {
        return {
          ok: false,
          message:
            "Manifest v2 needs HTTPS hydration — use `npm run start` (Tauri) or paste a full v1 .andvpn.",
        };
      }
      return {
        ok: true,
        message: `Browser-parsed ${parsed.protocols?.length ?? 0} protocol(s).`,
        config: parsed,
      };
    } catch (err) {
      return {
        ok: false,
        message: err instanceof Error ? err.message : String(err),
      };
    }
  }
  return invoke("vpn_import_config", { request: { raw } });
}

export async function connect(request: ConnectRequest): Promise<ConnectResult> {
  if (!isTauri()) {
    browserStub = {
      state: "failed",
      protocol: request.protocol,
      message: `${request.protocol}: browser preview cannot open OS tunnels. Use Tauri.`,
      stub: true,
    };
    return { ok: false, message: browserStub.message ?? "", status: browserStub };
  }
  return invoke<ConnectResult>("vpn_connect", { request });
}

export async function disconnect(): Promise<ConnectResult> {
  if (!isTauri()) {
    browserStub = {
      state: "disconnected",
      message: "Disconnected",
      stub: true,
    };
    return { ok: true, message: "Disconnected", status: browserStub };
  }
  return invoke<ConnectResult>("vpn_disconnect");
}
