import { invoke } from "@tauri-apps/api/core";
import type {
  AndVpnServerInfo,
  ConnectRequest,
  ConnectResult,
  VpnStatusSnapshot,
} from "../types/andvpn";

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
    protocols: ["WIREGUARD", "OPENVPN", "V2RAY"],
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
    protocols: ["WIREGUARD", "OPENVPN"],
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
    protocols: ["WIREGUARD", "IPSEC"],
    isCurrent: false,
  },
];

let browserStub: VpnStatusSnapshot = {
  state: "disconnected",
  message: "Browser preview — tunnel stubs only",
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

export async function connect(request: ConnectRequest): Promise<ConnectResult> {
  if (!isTauri()) {
    browserStub = {
      state: "connected",
      protocol: request.protocol,
      message: `Stub connected via ${request.protocol}`,
      connectedSinceMs: Date.now(),
      stub: true,
    };
    return { ok: true, message: browserStub.message ?? "", status: browserStub };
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
