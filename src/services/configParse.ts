/**
 * Lightweight .andvpn / andvpn:// / protocol-conf parse helpers (browser).
 * Tauri prefers Rust `vpn_import_config` (includes v2 manifest hydration).
 */

import {
  AndVpnConfig,
  AndVpnManifest,
  AndVpnProtocolEntry,
  AndVpnServerInfo,
  CONFIG_VERSION,
  URI_SCHEME,
} from "../types/andvpn";

function base64UrlDecode(input: string): string {
  const padded = input.replace(/-/g, "+").replace(/_/g, "/");
  const pad = padded.length % 4 === 0 ? "" : "=".repeat(4 - (padded.length % 4));
  return atob(padded + pad);
}

export function isManifestV2(value: unknown): value is AndVpnManifest {
  if (!value || typeof value !== "object") return false;
  const v = value as Record<string, unknown>;
  return v.version === 2 || v.format === "andvpn-manifest";
}

export function isWireGuardConf(text: string): boolean {
  const upper = text.toUpperCase();
  return upper.includes("[INTERFACE]") && upper.includes("[PEER]");
}

export function isOpenVpnConf(text: string): boolean {
  const lower = text.toLowerCase();
  return lower.includes("client") && (lower.includes("remote ") || lower.includes("<ca>"));
}

export function parseAndVpnJson(json: string): AndVpnConfig | AndVpnManifest {
  const data = JSON.parse(json) as AndVpnConfig | AndVpnManifest;
  if (isManifestV2(data)) return data;
  const cfg = data as AndVpnConfig;
  if (cfg.version !== CONFIG_VERSION) {
    throw new Error(`Unsupported config version ${cfg.version}`);
  }
  if (!cfg.deviceId || !Array.isArray(cfg.protocols)) {
    throw new Error("Invalid AndVPN config");
  }
  return cfg;
}

function wrapSingle(
  protocol: string,
  displayName: string,
  conf: string,
  endpoint: string,
  port: number,
  fileName?: string,
): AndVpnConfig {
  const label = fileName?.replace(/\.(conf|ovpn|andvpn|json)$/i, "") || displayName;
  const protocolEntry: AndVpnProtocolEntry = {
    protocol,
    displayName,
    config: conf.trim(),
    transport: protocol === "OPENVPN" ? "tcp" : "udp",
    port,
    endpoint,
    supportsQR: false,
    speedRating: 5,
    securityRating: 5,
    bestFor: ["desktop"],
    recommended: true,
  };
  const server: AndVpnServerInfo = {
    id: `imported-${protocol.toLowerCase()}`,
    name: label,
    location: endpoint,
    region: "imported",
    flag: "zz",
    endpoint,
    load: 0,
    protocols: [protocol],
    isCurrent: true,
  };
  return {
    version: CONFIG_VERSION,
    deviceId: `local-${protocol.toLowerCase()}-${Date.now()}`,
    deviceName: label,
    ipAddress: "",
    activeProtocol: protocol,
    protocols: [protocolEntry],
    servers: [server],
    connection: {
      sessionEndpoint: "https://vpn.andgroupco.com/api/vpn/session",
      heartbeatInterval: 60,
      clientType: "andvpn-app",
    },
  };
}

/** AmneziaWG profiles are wg-quick files with a few more values. */
export function isAmneziaWgConf(text: string): boolean {
  return /^\s*(Jc|Jmin|Jmax|S1|S2|H1)\s*=/im.test(text);
}

export function wrapWireGuardConf(conf: string, fileName?: string): AndVpnConfig {
  const endpointMatch = conf.match(/Endpoint\s*=\s*([^:\s\]]+):(\d+)/i);
  const endpoint = endpointMatch?.[1] ?? "wireguard.local";
  const port = endpointMatch ? Number(endpointMatch[2]) : 51820;
  return isAmneziaWgConf(conf)
    ? wrapSingle("AMNEZIAWG", "WireGuard Plus", conf, endpoint, port, fileName)
    : wrapSingle("WIREGUARD", "WireGuard", conf, endpoint, port, fileName);
}

export function wrapOpenVpnConf(conf: string, fileName?: string): AndVpnConfig {
  const remote = conf.match(/remote\s+(\S+)(?:\s+(\d+))?/i);
  const endpoint = remote?.[1] ?? "openvpn.local";
  const port = remote?.[2] ? Number(remote[2]) : 1194;
  return wrapSingle("OPENVPN", "OpenVPN", conf, endpoint, port, fileName);
}

export function parseImportInput(raw: string, fileName?: string): AndVpnConfig | AndVpnManifest {
  const trimmed = raw.trim();
  if (!trimmed) throw new Error("Empty import");

  if (isWireGuardConf(trimmed) && !trimmed.startsWith("{")) {
    return wrapWireGuardConf(trimmed, fileName);
  }
  if (isOpenVpnConf(trimmed) && !trimmed.startsWith("{")) {
    return wrapOpenVpnConf(trimmed, fileName);
  }

  if (trimmed.startsWith("{")) {
    return parseAndVpnJson(trimmed);
  }

  const prefix = `${URI_SCHEME}://`;
  let payload = trimmed;
  if (trimmed.toLowerCase().startsWith(prefix)) {
    payload = trimmed.slice(prefix.length).replace(/\s+/g, "");
  } else {
    payload = trimmed.replace(/\s+/g, "");
  }

  try {
    return parseAndVpnJson(base64UrlDecode(payload));
  } catch {
    throw new Error("Could not decode andvpn:// payload");
  }
}

export function protocolConfigBlob(
  config: AndVpnConfig,
  protocolId: string,
): string | null {
  const entry = config.protocols.find(
    (p) => p.protocol.toUpperCase() === protocolId.toUpperCase(),
  );
  const blob = entry?.config?.trim();
  return blob || null;
}

export function daysRemainingLabel(expiresAt?: string | null): string {
  if (!expiresAt) return "No expiry";
  const exp = Date.parse(expiresAt);
  if (Number.isNaN(exp)) return "No expiry";
  const days = Math.floor((exp - Date.now()) / (24 * 60 * 60 * 1000));
  if (days < 0) return "Expired";
  if (days === 0) return "Expires today";
  if (days === 1) return "1 day left";
  return `${days} days left`;
}
