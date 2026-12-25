/** Readable names for profiles that only ever got a machine-made one. */
import type { AndVpnConfig } from "../types/andvpn";

/** "Imported WireGuard", "pool_1787419511855_g…": nobody typed these. */
export function isAutoName(name: string): boolean {
  return /^(imported\s|pool_\d)/i.test(name.trim());
}

const NAMES: Record<string, string> = {
  V2RAY: "V2Ray",
  OPENVPN: "OpenVPN",
  WIREGUARD: "WireGuard",
  AMNEZIAWG: "WireGuard Plus",
  IPSEC: "IKEv2",
  OPENCONNECT: "OpenConnect",
  SOFTETHER: "SoftEther",
};

/** The type's name, or "AndVPN" for a profile that carries several. */
export function typeName(cfg: AndVpnConfig): string {
  const types = [...new Set((cfg.protocols ?? []).map((p) => p.protocol.toUpperCase()))];
  if (types.length > 1) return "AndVPN";
  const id = types[0] ?? (cfg.activeProtocol || "").toUpperCase();
  return NAMES[id] ?? "AndVPN";
}

/**
 * What to show for a profile. A name someone chose is left alone; a machine-made
 * one becomes the type, numbered when two would look the same. Nothing saved is
 * changed.
 */
export function shownName(cfg: AndVpnConfig, all: AndVpnConfig[]): string {
  const own = cfg.deviceName?.trim() ?? "";
  if (own && !isAutoName(own)) return own;
  const label = typeName(cfg);
  const alike = all.filter(
    (p) => (!p.deviceName?.trim() || isAutoName(p.deviceName)) && typeName(p) === label,
  );
  const at = alike.findIndex((p) => p.deviceId === cfg.deviceId);
  return at > 0 ? `${label} ${at + 1}` : label;
}
