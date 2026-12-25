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

export type ShareJsonKind = "v2ray" | "andvpn" | "openvpn" | "wireguard" | "config";

/**
 * Which second-button label to show: v2ray JSON only when the copied body is
 * actually a V2Ray blob; AndVPN multiprotocol profiles use “Copy AndVPN JSON”.
 */
export function profileShareJsonKind(config: AndVpnConfig): ShareJsonKind {
  const entries = (config.protocols ?? []).filter((p) => Boolean(p.config?.trim()));
  const preferred = preferredProtocolEntry(config);
  const v2 = entries.find((p) => p.protocol.toUpperCase() === "V2RAY");
  const blob = (v2 ?? preferred)?.config?.trim() ?? "";
  if (v2 && blob && !SHARE_URI_RE.test(blob)) return "v2ray";
  if (!blob || SHARE_URI_RE.test(blob)) return "andvpn";
  const proto = (v2 ?? preferred)?.protocol?.toUpperCase() ?? "";
  if (proto === "OPENVPN") return "openvpn";
  if (proto === "WIREGUARD" || proto === "AMNEZIAWG") return "wireguard";
  if (blob.startsWith("{") || blob.startsWith("[")) {
    // Multiprotocol / full profile fallback already handled above when URI.
    return entries.length > 1 || proto === "V2RAY" ? "v2ray" : "andvpn";
  }
  return "config";
}

/**
 * Prefer a protocol config blob when it is real JSON/text; otherwise the full
 * AndVPN profile JSON. V2Ray wins when present and not a bare share URI.
 */
export function profileShareConfigText(config: AndVpnConfig): string {
  const entries = (config.protocols ?? []).filter((p) => Boolean(p.config?.trim()));
  const preferred = preferredProtocolEntry(config);
  const v2 = entries.find((p) => p.protocol.toUpperCase() === "V2RAY");
  const source = v2 ?? preferred;
  const blob = source?.config?.trim() ?? "";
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

/** i18n key for the copy-JSON action (share.copyJson*). */
export function profileShareCopyJsonI18nKey(config: AndVpnConfig): string {
  switch (profileShareJsonKind(config)) {
    case "v2ray":
      return "share.copyJsonV2ray";
    case "andvpn":
      return "share.copyJsonAndvpn";
    case "openvpn":
      return "share.copyJsonOpenvpn";
    case "wireguard":
      return "share.copyJsonWireguard";
    default:
      return "share.copyJsonConfig";
  }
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
    jsonKind: profileShareJsonKind(config),
    copyJsonI18nKey: profileShareCopyJsonI18nKey(config),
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
