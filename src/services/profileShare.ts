/**
 * Pure helpers for sharing a stored AndVPN profile (URI / JSON / filename).
 * Mirrors server `encodeAndVPNUri` / `toAndVPNFile` for desktop export.
 */

import { preferredProtocolEntry } from "./profiles";
import type { AndVpnConfig } from "../types/andvpn";
import { URI_SCHEME } from "../types/andvpn";

const SHARE_URI_RE =
  /^(vmess|vless|ss|ssr|trojan|hysteria2?|hy2|tuic|wireguard|wg|socks|http|https|andvpn):\/\//i;

/** Soft limit — denser QRs still render but are harder to scan. */
export const QR_SOFT_MAX_CHARS = 1800;

function base64UrlEncode(text: string): string {
  const bytes = new TextEncoder().encode(text);
  let binary = "";
  const chunk = 0x8000;
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

/** Full-profile deep link: `andvpn://<base64url(JSON)>`. */
export function encodeAndVpnUri(config: AndVpnConfig): string {
  return `${URI_SCHEME}://${base64UrlEncode(JSON.stringify(config))}`;
}

/**
 * Prefer a compact protocol share link (vmess:// …) when the stored blob is already
 * a URI — matches V2Box node share. Otherwise encode the full AndVPN profile.
 */
export function profileShareUri(config: AndVpnConfig): string {
  const blob = preferredProtocolEntry(config)?.config?.trim() ?? "";
  if (blob && SHARE_URI_RE.test(blob)) return blob;
  return encodeAndVpnUri(config);
}

/** Pretty `.andvpn` JSON body. */
export function profileShareJson(config: AndVpnConfig): string {
  return JSON.stringify(config, null, 2);
}

/**
 * V2Box “Copy v2ray json”: prefer the V2Ray (or preferred) protocol config blob
 * when it is real JSON/text; otherwise the full AndVPN profile JSON.
 */
export function profileShareConfigText(config: AndVpnConfig): string {
  const entries = (config.protocols ?? []).filter((p) => Boolean(p.config?.trim()));
  const v2 =
    entries.find((p) => p.protocol.toUpperCase() === "V2RAY") ?? preferredProtocolEntry(config);
  const blob = v2?.config?.trim() ?? "";
  if (!blob || SHARE_URI_RE.test(blob)) return profileShareJson(config);
  if (blob.startsWith("{") || blob.startsWith("[")) {
    try {
      return JSON.stringify(JSON.parse(blob), null, 2);
    } catch {
      return blob;
    }
  }
  return blob;
}

export function profileShareFilename(config: AndVpnConfig): string {
  const raw = (config.deviceName || config.deviceId || "andvpn-profile").trim();
  const safe = raw.replace(/[^a-zA-Z0-9_-]+/g, "_").replace(/^_+|_+$/g, "").slice(0, 64);
  return `${safe || "andvpn-profile"}.andvpn`;
}

export function profileSharePayload(config: AndVpnConfig) {
  const uri = profileShareUri(config);
  return {
    uri,
    json: profileShareJson(config),
    configText: profileShareConfigText(config),
    filename: profileShareFilename(config),
    qrCrowded: uri.length > QR_SOFT_MAX_CHARS,
  };
}

export async function copyText(text: string): Promise<void> {
  if (navigator.clipboard?.writeText) {
    await navigator.clipboard.writeText(text);
    return;
  }
  const ta = document.createElement("textarea");
  ta.value = text;
  ta.setAttribute("readonly", "");
  ta.style.position = "fixed";
  ta.style.left = "-9999px";
  document.body.appendChild(ta);
  ta.select();
  const ok = document.execCommand("copy");
  document.body.removeChild(ta);
  if (!ok) throw new Error("clipboard unavailable");
}

export function downloadTextFile(filename: string, contents: string, mime = "application/x-andvpn+json"): void {
  const blob = new Blob([contents], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.rel = "noopener";
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}
