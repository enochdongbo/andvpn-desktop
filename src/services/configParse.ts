/**
 * Lightweight .andvpn / andvpn:// parse helpers.
 * Full manifest hydration (HTTPS fetch) will move to Rust next.
 */

import {
  AndVpnConfig,
  AndVpnManifest,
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

export function parseImportInput(raw: string): AndVpnConfig | AndVpnManifest {
  const trimmed = raw.trim();
  if (!trimmed) throw new Error("Empty import");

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
