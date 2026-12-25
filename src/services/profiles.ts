/**
 * Pure multi-profile helpers (same rules as Rust `ProfileStore`).
 * Used by the browser-preview fallback; the Tauri app persists via Rust.
 */

import type { AndVpnConfig, ProfilesState } from "../types/andvpn";

export const EMPTY_PROFILES: ProfilesState = { activeId: null, profiles: [] };

export function normalizeProfiles(state: ProfilesState): ProfilesState {
  const valid = state.profiles.some((p) => p.deviceId === state.activeId);
  return valid
    ? state
    : { ...state, activeId: state.profiles[0]?.deviceId ?? null };
}

/** Add or refresh (same `deviceId`) and activate. Never drops other profiles. */
export function upsertProfile(state: ProfilesState, cfg: AndVpnConfig): ProfilesState {
  const exists = state.profiles.some((p) => p.deviceId === cfg.deviceId);
  const profiles = exists
    ? state.profiles.map((p) => (p.deviceId === cfg.deviceId ? cfg : p))
    : [...state.profiles, cfg];
  return { activeId: cfg.deviceId, profiles };
}

export function selectProfile(state: ProfilesState, id: string): ProfilesState {
  if (!state.profiles.some((p) => p.deviceId === id)) return state;
  return { ...state, activeId: id };
}

export function removeProfile(state: ProfilesState, id: string): ProfilesState {
  return normalizeProfiles({
    ...state,
    profiles: state.profiles.filter((p) => p.deviceId !== id),
  });
}

export function activeProfile(state: ProfilesState): AndVpnConfig | null {
  return state.profiles.find((p) => p.deviceId === state.activeId) ?? null;
}

/** Protocols that actually carry a config blob. */
export function configuredProtocols(cfg: AndVpnConfig): string[] {
  return (cfg.protocols ?? [])
    .filter((p) => Boolean(p.config?.trim()))
    .map((p) => p.protocol.toUpperCase());
}

/** Prefer V2Ray, then activeProtocol, then first configured entry. */
export function preferredProtocolEntry(cfg: AndVpnConfig) {
  const entries = (cfg.protocols ?? []).filter((p) => Boolean(p.config?.trim()));
  if (!entries.length) return null;
  const upper = (s: string) => s.toUpperCase();
  return (
    entries.find((p) => upper(p.protocol) === "V2RAY") ??
    entries.find((p) => upper(p.protocol) === upper(cfg.activeProtocol || "")) ??
    entries[0]
  );
}

/** Host + port used for per-profile TCP ping / compact meta line. */
export function profileProbeTarget(cfg: AndVpnConfig): { host: string; port: number } | null {
  const entry = preferredProtocolEntry(cfg);
  const host =
    entry?.endpoint?.trim() ||
    cfg.servers?.find((s) => s.isCurrent)?.endpoint?.trim() ||
    cfg.servers?.[0]?.endpoint?.trim() ||
    "";
  if (!host) return null;
  // Some files write the port into the address as well ("example.com:443").
  const inline = /^(\[[^\]]*\]|[^:]*):(\d{1,5})$/.exec(host);
  const port =
    entry?.port && entry.port > 0 ? entry.port : inline ? Number(inline[2]) : 443;
  return { host: inline ? inline[1] : host, port };
}

/** Short protocol label for the compact row strip (V2Box-style). */
export function profileProtoTag(cfg: AndVpnConfig): string {
  const id = preferredProtocolEntry(cfg)?.protocol?.toUpperCase() ?? cfg.activeProtocol?.toUpperCase();
  switch (id) {
    case "WIREGUARD":
      return "WG";
    case "AMNEZIAWG":
      return "WG+";
    case "OPENVPN":
      return "OVPN";
    case "IPSEC":
      return "IKE";
    case "OPENCONNECT":
      return "OC";
    case "SOFTETHER":
      return "SE";
    case "V2RAY":
      // Brand chrome, not V2Ray/Xray — short AndVPN mark in the proto strip.
      return "AND";
    default:
      return (id || "?").slice(0, 4);
  }
}

export function renameProfile(
  state: ProfilesState,
  id: string,
  name: string,
): ProfilesState {
  const trimmed = name.trim();
  if (!trimmed) return state;
  if (!state.profiles.some((p) => p.deviceId === id)) return state;
  return {
    ...state,
    profiles: state.profiles.map((p) =>
      p.deviceId === id ? { ...p, deviceName: trimmed } : p,
    ),
  };
}

/** Mask middle of host for compact rows (keep ends readable). */
export function maskHost(host: string): string {
  const h = host.trim();
  if (h.length <= 8) return h;
  return `${h.slice(0, 3)}****${h.slice(-4)}`;
}
