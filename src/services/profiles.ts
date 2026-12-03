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
