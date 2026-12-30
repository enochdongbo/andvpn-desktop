import { invoke } from "@tauri-apps/api/core";
import type {
  AndVpnConfig,
  AndVpnServerInfo,
  ConnectRequest,
  ConnectResult,
  OpenFilePayload,
  ProfilesResult,
  ProfilesState,
  ProtocolCapability,
  VpnStatusSnapshot,
} from "../types/andvpn";
import { ALL_PROTOCOL_IDS, PROTO_LABELS } from "../types/andvpn";
import { isManifestV2, parseImportInput } from "./configParse";
import {
  EMPTY_PROFILES,
  normalizeProfiles,
  removeProfile,
  renameProfile,
  selectProfile,
  upsertProfile,
} from "./profiles";
import { EMPTY_USAGE, type ProfileUsage } from "./usage";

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

export async function getUsage(profileId: string): Promise<ProfileUsage> {
  if (!isTauri()) return EMPTY_USAGE;
  return invoke<ProfileUsage>("vpn_usage", { profileId });
}

/** Writes the tray menu in the app's language. */
export async function setTrayLabels(labels: {
  show: string;
  connect: string;
  disconnect: string;
  quit: string;
}): Promise<void> {
  if (!isTauri()) return;
  await invoke("set_tray_labels", labels);
}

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

const BROWSER_PROFILES_KEY = "andvpn.profiles.v1";

function browserLoadProfiles(): ProfilesState {
  try {
    const raw = localStorage.getItem(BROWSER_PROFILES_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as ProfilesState;
      if (Array.isArray(parsed.profiles)) {
        return normalizeProfiles({
          activeId: parsed.activeId ?? null,
          profiles: parsed.profiles,
        });
      }
    }
  } catch {
    /* corrupt preview data */
  }
  return EMPTY_PROFILES;
}

function browserSaveProfiles(state: ProfilesState): ProfilesResult["state"] {
  try {
    localStorage.setItem(BROWSER_PROFILES_KEY, JSON.stringify(state));
  } catch {
    /* ignore quota */
  }
  return state;
}

export async function getProfiles(): Promise<ProfilesState> {
  if (!isTauri()) return browserLoadProfiles();
  return invoke<ProfilesState>("vpn_profiles");
}

/** Add (or refresh) a parsed profile and make it active. */
export async function addProfile(config: AndVpnConfig): Promise<ProfilesResult> {
  if (!isTauri()) {
    const state = browserSaveProfiles(upsertProfile(browserLoadProfiles(), config));
    return { ok: true, message: "Profile saved.", state };
  }
  return invoke<ProfilesResult>("vpn_profile_add", { config });
}

export async function selectProfileById(id: string): Promise<ProfilesResult> {
  if (!isTauri()) {
    const state = browserSaveProfiles(selectProfile(browserLoadProfiles(), id));
    return { ok: true, message: "Profile switched.", state };
  }
  return invoke<ProfilesResult>("vpn_profile_select", { id });
}

export async function removeProfileById(id: string): Promise<ProfilesResult> {
  if (!isTauri()) {
    const state = browserSaveProfiles(removeProfile(browserLoadProfiles(), id));
    return { ok: true, message: "Profile removed.", state };
  }
  return invoke<ProfilesResult>("vpn_profile_remove", { id });
}

export async function renameProfileById(
  id: string,
  name: string,
): Promise<ProfilesResult> {
  if (!isTauri()) {
    const state = browserSaveProfiles(renameProfile(browserLoadProfiles(), id, name));
    return { ok: true, message: "Profile renamed.", state };
  }
  return invoke<ProfilesResult>("vpn_profile_rename", { request: { id, name } });
}

export interface PingResult {
  ok: boolean;
  latencyMs: number | null;
  message: string;
}

export interface PingRequest {
  method?: "tcp" | "http" | "connection";
  target: string;
  port?: number;
  timeoutMs?: number;
}

/** Real TCP/HTTP probe — browser preview cannot measure OS sockets. */
export async function pingTarget(req: PingRequest): Promise<PingResult> {
  if (!isTauri()) {
    return { ok: false, latencyMs: null, message: "Ping needs the desktop app." };
  }
  return invoke<PingResult>("vpn_ping", { request: req });
}

/**
 * Parse + store a profile. Tauri: Rust parses (incl. v2 manifest hydration)
 * and persists. Browser preview: local parse + localStorage.
 */
export async function importConfig(
  raw: string,
  fileName?: string,
  formatHint?: string,
): Promise<{ ok: boolean; message: string; config?: AndVpnConfig | null }> {
  if (!isTauri()) {
    try {
      const parsed = parseImportInput(raw, fileName);
      if (isManifestV2(parsed)) {
        return {
          ok: false,
          message:
            "Manifest v2 needs HTTPS hydration — use `npm run start` (Tauri) or paste a full v1 .andvpn.",
        };
      }
      await addProfile(parsed);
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
  return invoke("vpn_import_config", {
    request: { raw, name: fileName ?? null, formatHint: formatHint ?? null },
  });
}

/** File this process was launched with (double-clicked `.andvpn`), if any. */
export async function getLaunchFile(): Promise<OpenFilePayload | null> {
  if (!isTauri()) return null;
  return invoke<OpenFilePayload | null>("vpn_launch_file");
}

export async function readImportPath(path: string): Promise<OpenFilePayload> {
    return invoke<OpenFilePayload>("vpn_read_import_path", { path });
}

/** Files forwarded by a second launch (single-instance). Returns unlisten. */
export async function onOpenFile(
  handler: (file: OpenFilePayload) => void,
): Promise<() => void> {
  if (!isTauri()) return () => {};
  const { listen } = await import("@tauri-apps/api/event");
  return listen<OpenFilePayload>("andvpn://open-file", (ev) => handler(ev.payload));
}

export async function onOpenFileError(
    handler: (message: string) => void,
): Promise<() => void> {
    if (!isTauri()) return () => {};
    const { listen } = await import("@tauri-apps/api/event");
    return listen<string>("andvpn://open-file-error", (ev) => handler(ev.payload));
}

/** Open a URL in the system browser. */
export async function openExternal(url: string): Promise<void> {
  if (!isTauri()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  const { openUrl } = await import("@tauri-apps/plugin-opener");
  await openUrl(url);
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

export type HelperStatusInfo = {
  status: "running" | "needs_permission" | "unavailable" | string;
  label: string;
};

export async function getHelperStatus(): Promise<HelperStatusInfo> {
  if (!isTauri()) {
    return { status: "unavailable", label: "Unavailable" };
  }
  return invoke<HelperStatusInfo>("vpn_helper_status");
}

/** One-time AndVPN-branded elevation to start the network helper. */
export async function installHelper(): Promise<HelperStatusInfo> {
  if (!isTauri()) {
    return { status: "unavailable", label: "Unavailable" };
  }
  return invoke<HelperStatusInfo>("vpn_helper_install");
}

/** Interim unsigned-install status (quarantine / MOTW / +exec). */
export type InstallPermissionStatus = {
  interim: boolean;
  platform: string;
  cleared: boolean;
  message: string;
  settingsUrl: string | null;
};

export async function prepareInstallPermission(): Promise<InstallPermissionStatus> {
  if (!isTauri()) {
    return {
      interim: false,
      platform: "browser",
      cleared: true,
      message: "Browser preview",
      settingsUrl: null,
    };
  }
  return invoke<InstallPermissionStatus>("install_permission_prepare");
}

/** Map backend error codes / EN strings to locale-aware Connect card copy. */
export function sanitizeConnectMessage(
  raw: string | null | undefined,
  t: (key: string) => string,
): string {
  if (!raw) return t("connect.failed");
  const lower = raw.toLowerCase();
  if (
    lower.includes("andvpn_helper_permission_needed") ||
    lower.includes("one-time permission") ||
    lower.includes("network helper") ||
    lower.includes("一次性权限") ||
    lower.includes("网络助手")
  ) {
    return t("connect.helperNeeded");
  }
  // Never show PowerShell / product paths in the Connect card.
  if (
    lower.includes("start-process") ||
    lower.includes("categoryinfo") ||
    lower.includes("wireguard.exe") ||
    lower.includes("powershell") ||
    lower.includes("run manually:")
  ) {
    return t("connect.helperNeeded");
  }
  return raw.length > 220 ? `${raw.slice(0, 220)}…` : raw;
}

/** Backend / status copy that means the tunnel reported up but is not usable. */
export function looksConnectedButUnusable(
  message: string | null | undefined,
): boolean {
  const msg = (message ?? "").toLowerCase();
  if (!msg) return false;
  return (
    msg.includes("not usable") ||
    msg.includes("connected but") ||
    msg.includes("false connected") ||
    msg.includes("kept resetting") ||
    msg.includes("geo blocked") ||
    msg.includes("geoblocked") ||
    msg.includes("no route to") ||
    msg.includes("tunnel up but")
  );
}

/**
 * True when a non-V2Ray session failed (or is connected-but-unusable) and the
 * active profile already has a configured V2Ray transport to switch to.
 */
export function shouldOfferV2RayFallback(
  state: string | null | undefined,
  protocol: string | null | undefined,
  message: string | null | undefined,
  configuredProtocols: readonly string[],
): boolean {
  const st = (state ?? "").trim().toLowerCase();
  const failed = st === "failed";
  const unusableConnected = st === "connected" && looksConnectedButUnusable(message);
  if (!failed && !unusableConnected) return false;
  const active = (protocol ?? "").trim().toUpperCase();
  if (!active || active === "V2RAY") return false;
  if (!configuredProtocols.some((p) => p.trim().toUpperCase() === "V2RAY")) {
    return false;
  }
  const msg = (message ?? "").toLowerCase();
  if (
    msg.includes("one-time permission") ||
    msg.includes("network helper") ||
    msg.includes("一次性权限") ||
    msg.includes("网络助手") ||
    msg.includes("auth_failed") ||
    msg.includes("authentication failed") ||
    msg.includes("placeholder certificates") ||
    msg.includes("import a ")
  ) {
    return false;
  }
  return true;
}
