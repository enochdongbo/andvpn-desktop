/** Mirrors server `proto/andvpn/types.ts` and mobile/Windows clients. */

export type ProtoId =
  | "WIREGUARD"
  | "AMNEZIAWG"
  | "OPENVPN"
  | "IPSEC"
  | "OPENCONNECT"
  | "SOFTETHER"
  | "V2RAY"
  | string;

export interface AndVpnProtocolEntry {
  protocol: ProtoId;
  displayName: string;
  config: string;
  transport: string;
  port: number;
  endpoint: string;
  supportsQR?: boolean;
  supportsQr?: boolean;
  speedRating: number;
  securityRating: number;
  bestFor: string[];
  recommended?: boolean | null;
}

export interface AndVpnServerInfo {
  id: string;
  name: string;
  location: string;
  region: string;
  flag: string;
  endpoint?: string | null;
  load: number;
  protocols: string[];
  isCurrent: boolean;
}

export interface AndVpnConnectionMeta {
  sessionEndpoint: string;
  heartbeatInterval: number;
  clientType: string;
  fetchUrl?: string | null;
  fetchToken?: string | null;
}

export interface AndVpnConfig {
  version: number;
  deviceId: string;
  deviceName: string;
  ipAddress: string;
  createdAt?: string | null;
  expiresAt?: string | null;
  activeProtocol: string;
  protocols: AndVpnProtocolEntry[];
  servers: AndVpnServerInfo[];
  connection: AndVpnConnectionMeta;
}

export interface AndVpnManifest {
  version: number;
  format: string;
  deviceId: string;
  deviceName: string;
  ipAddress: string;
  createdAt?: string | null;
  expiresAt?: string | null;
  activeProtocol: string;
  availableProtocols: string[];
  servers: AndVpnServerInfo[];
  connection: {
    fetchUrl: string;
    fetchToken: string;
    fetchTokenExpires?: string | null;
    sessionEndpoint: string;
    heartbeatInterval: number;
    clientType: string;
  };
}

export type ConnStateId =
  | "disconnected"
  | "connecting"
  | "connected"
  | "disconnecting"
  | "failed";

export interface VpnStatusSnapshot {
  state: ConnStateId | string;
  protocol?: string | null;
  serverId?: string | null;
  message?: string | null;
  connectedSinceMs?: number | null;
  stub: boolean;
  /** Session RX bytes while connected (when the backend can report them). */
  bytesRx?: number | null;
  bytesTx?: number | null;
  /** Live rates in bytes/sec. */
  rxBps?: number | null;
  txBps?: number | null;
  packetsRx?: number | null;
  packetsTx?: number | null;
  /** Daily totals in the computer's local timezone. */
  bytesRxToday?: number | null;
  bytesTxToday?: number | null;
}

export interface ConnectRequest {
  protocol: string;
  endpoint: string;
  port: number;
  deviceId?: string | null;
  deviceToken?: string | null;
  config?: string | null;
}

export interface ConnectResult {
  ok: boolean;
  message: string;
  status: VpnStatusSnapshot;
}

export interface ProtocolCapability {
  id: string;
  displayName: string;
  readiness: "ready" | "untested" | "planned" | "unavailable" | string;
  helper: string;
  configShape: string;
  systemEngine: string;
}

export interface ProfilesState {
  activeId: string | null;
  profiles: AndVpnConfig[];
}

export interface ProfilesResult {
  ok: boolean;
  message: string;
  state: ProfilesState;
}

/** File delivered by a (second) launch, e.g. double-clicked `.andvpn`. */
export interface OpenFilePayload {
  name: string;
  raw: string;
}

export const BASE_URL = "https://vpn.andgroupco.com";
/** Same URL as Android `AndVPN.PRIVACY_POLICY_URL` / iOS `privacyPolicyURL`. */
export const PRIVACY_POLICY_URL = `${BASE_URL}/privacy`;
export const URI_SCHEME = "andvpn";
export const CONFIG_VERSION = 1;

export const ALL_PROTOCOL_IDS = [
  "WIREGUARD",
  "AMNEZIAWG",
  "OPENVPN",
  "IPSEC",
  "OPENCONNECT",
  "SOFTETHER",
  "V2RAY",
] as const;

export const PROTO_LABELS: Record<string, string> = {
  WIREGUARD: "WireGuard",
  AMNEZIAWG: "WireGuard Plus",
  OPENVPN: "OpenVPN",
  IPSEC: "IKEv2/IPSec",
  OPENCONNECT: "OpenConnect",
  SOFTETHER: "SoftEther",
  V2RAY: "V2Ray",
};

export function protoLabel(id: string): string {
  return PROTO_LABELS[id.toUpperCase()] ?? id;
}

export function flagEmoji(flag: string): string {
  if (!flag || flag.length !== 2) return "🏳️";
  const base = 0x1f1e6;
  const a = flag.toUpperCase().charCodeAt(0) - 65 + base;
  const b = flag.toUpperCase().charCodeAt(1) - 65 + base;
  return String.fromCodePoint(a, b);
}

export function loadLabel(load: number): string {
  if (load < 40) return "Low";
  if (load < 75) return "Medium";
  return "High";
}
