/**
 * AndVPN network / tunnel preferences (V2Box-inspired capabilities).
 * Persisted per device in localStorage; pure helpers stay testable without Tauri.
 * Does not replace imported Xray routing/geo unless the user opts into managed rules.
 */

export const NETWORK_SETTINGS_KEY = "andvpn.networkSettings.v1";

export type DnsQueryStrategy = "UseIP" | "UseIPv4" | "UseIPv6";
export type DomainStrategy = "AsIs" | "IPIfNonMatch" | "IPOnDemand";
export type SpeedTestMethod = "connection" | "tcp" | "icmp";
export type RouteAction = "proxy" | "direct" | "block";
export type DnsTransport = "udp" | "tcp" | "doh" | "dot";
export type SubUserAgent = "default" | "chrome" | "safari" | "andvpn";

export interface DnsServerEntry {
  id: string;
  label: string;
  /** Host, IP, or DoH URL — never secrets. */
  address: string;
  transport: DnsTransport;
  enabled: boolean;
}

export interface RoutingRule {
  id: string;
  name: string;
  enabled: boolean;
  action: RouteAction;
  geosite?: string[];
  geoip?: string[];
  domains?: string[];
  ips?: string[];
  port?: string;
}

export interface NetworkSettings {
  version: 1;
  tunnel: {
    killSwitch: boolean;
    enforceRoutes: boolean;
    includeAllNetworks: boolean;
  };
  dns: {
    fakeDns: boolean;
    queryStrategy: DnsQueryStrategy;
    servers: DnsServerEntry[];
    /** Merge into generated / share-link V2Ray configs on connect. */
    applyToV2Ray: boolean;
    /** Reserved for OpenVPN dhcp-option wiring. */
    applyToOpenVpn: boolean;
  };
  routing: {
    domainStrategy: DomainStrategy;
    /** When true, append enabled AndVPN rules without dropping existing geo routing. */
    manageRules: boolean;
    rules: RoutingRule[];
  };
  speedTest: {
    method: SpeedTestMethod;
    timeoutSec: number;
    concurrent: number;
    /** Named endpoint key (e.g. cloudflare), not a hardcoded secret. */
    endpointKey: string;
  };
  subscription: {
    autoUpdate: boolean;
    showAnnouncements: boolean;
    sendHwid: boolean;
    userAgent: SubUserAgent;
  };
}

const PUBLIC_DNS: DnsServerEntry[] = [
  {
    id: "dns-cf-udp",
    label: "Cloudflare UDP",
    address: "1.1.1.1",
    transport: "udp",
    enabled: true,
  },
  {
    id: "dns-google-udp",
    label: "Google UDP",
    address: "8.8.8.8",
    transport: "udp",
    enabled: true,
  },
];

/** Safe default LAN/private bypass rules — disabled until the user enables manageRules. */
const DEFAULT_RULES: RoutingRule[] = [
  {
    id: "rule-lan-ip",
    name: "Bypass private IP",
    enabled: true,
    action: "direct",
    geoip: ["private"],
  },
  {
    id: "rule-lan-site",
    name: "Bypass private domains",
    enabled: true,
    action: "direct",
    geosite: ["private"],
  },
];

export function defaultNetworkSettings(): NetworkSettings {
  return {
    version: 1,
    tunnel: {
      killSwitch: false,
      enforceRoutes: false,
      includeAllNetworks: true,
    },
    dns: {
      fakeDns: false,
      queryStrategy: "UseIP",
      servers: PUBLIC_DNS.map((s) => ({ ...s })),
      applyToV2Ray: true,
      applyToOpenVpn: false,
    },
    routing: {
      domainStrategy: "AsIs",
      manageRules: false,
      rules: DEFAULT_RULES.map((r) => ({
        ...r,
        geosite: r.geosite ? [...r.geosite] : undefined,
        geoip: r.geoip ? [...r.geoip] : undefined,
      })),
    },
    speedTest: {
      method: "connection",
      timeoutSec: 5,
      concurrent: 10,
      endpointKey: "cloudflare",
    },
    subscription: {
      autoUpdate: true,
      showAnnouncements: true,
      sendHwid: false,
      userAgent: "andvpn",
    },
  };
}

function asBool(v: unknown, fallback: boolean): boolean {
  return typeof v === "boolean" ? v : fallback;
}

function asString<T extends string>(v: unknown, allowed: readonly T[], fallback: T): T {
  return typeof v === "string" && (allowed as readonly string[]).includes(v)
    ? (v as T)
    : fallback;
}

function clampInt(v: unknown, min: number, max: number, fallback: number): number {
  const n = typeof v === "number" ? v : Number(v);
  if (!Number.isFinite(n)) return fallback;
  return Math.min(max, Math.max(min, Math.round(n)));
}

export function normalizeNetworkSettings(raw: unknown): NetworkSettings {
  const base = defaultNetworkSettings();
  if (!raw || typeof raw !== "object") return base;
  const o = raw as Record<string, unknown>;
  const tunnel = (o.tunnel ?? {}) as Record<string, unknown>;
  const dns = (o.dns ?? {}) as Record<string, unknown>;
  const routing = (o.routing ?? {}) as Record<string, unknown>;
  const speed = (o.speedTest ?? {}) as Record<string, unknown>;
  const sub = (o.subscription ?? {}) as Record<string, unknown>;

  const servers = Array.isArray(dns.servers)
    ? dns.servers
        .filter((s): s is Record<string, unknown> => !!s && typeof s === "object")
        .map((s, i) => ({
          id: typeof s.id === "string" ? s.id : `dns-${i}`,
          label: typeof s.label === "string" ? s.label : `DNS ${i + 1}`,
          address: typeof s.address === "string" ? s.address.trim() : "",
          transport: asString(
            s.transport,
            ["udp", "tcp", "doh", "dot"] as const,
            "udp",
          ),
          enabled: asBool(s.enabled, true),
        }))
        .filter((s) => s.address.length > 0)
    : base.dns.servers;

  const rules = Array.isArray(routing.rules)
    ? routing.rules
        .filter((r): r is Record<string, unknown> => !!r && typeof r === "object")
        .map((r, i) => ({
          id: typeof r.id === "string" ? r.id : `rule-${i}`,
          name: typeof r.name === "string" ? r.name : `Rule ${i + 1}`,
          enabled: asBool(r.enabled, false),
          action: asString(r.action, ["proxy", "direct", "block"] as const, "direct"),
          geosite: Array.isArray(r.geosite)
            ? r.geosite.filter((x): x is string => typeof x === "string")
            : undefined,
          geoip: Array.isArray(r.geoip)
            ? r.geoip.filter((x): x is string => typeof x === "string")
            : undefined,
          domains: Array.isArray(r.domains)
            ? r.domains.filter((x): x is string => typeof x === "string")
            : undefined,
          ips: Array.isArray(r.ips)
            ? r.ips.filter((x): x is string => typeof x === "string")
            : undefined,
          port: typeof r.port === "string" ? r.port : undefined,
        }))
    : base.routing.rules;

  return {
    version: 1,
    tunnel: {
      killSwitch: asBool(tunnel.killSwitch, base.tunnel.killSwitch),
      enforceRoutes: asBool(tunnel.enforceRoutes, base.tunnel.enforceRoutes),
      includeAllNetworks: asBool(
        tunnel.includeAllNetworks,
        base.tunnel.includeAllNetworks,
      ),
    },
    dns: {
      fakeDns: asBool(dns.fakeDns, base.dns.fakeDns),
      queryStrategy: asString(
        dns.queryStrategy,
        ["UseIP", "UseIPv4", "UseIPv6"] as const,
        base.dns.queryStrategy,
      ),
      servers: servers.length ? servers : base.dns.servers,
      applyToV2Ray: asBool(dns.applyToV2Ray, base.dns.applyToV2Ray),
      applyToOpenVpn: asBool(dns.applyToOpenVpn, base.dns.applyToOpenVpn),
    },
    routing: {
      domainStrategy: asString(
        routing.domainStrategy,
        ["AsIs", "IPIfNonMatch", "IPOnDemand"] as const,
        base.routing.domainStrategy,
      ),
      manageRules: asBool(routing.manageRules, base.routing.manageRules),
      rules,
    },
    speedTest: {
      method: asString(
        speed.method,
        ["connection", "tcp", "icmp"] as const,
        base.speedTest.method,
      ),
      timeoutSec: clampInt(speed.timeoutSec, 1, 10, base.speedTest.timeoutSec),
      concurrent: clampInt(speed.concurrent, 1, 15, base.speedTest.concurrent),
      endpointKey:
        typeof speed.endpointKey === "string" && speed.endpointKey.trim()
          ? speed.endpointKey.trim()
          : base.speedTest.endpointKey,
    },
    subscription: {
      autoUpdate: asBool(sub.autoUpdate, base.subscription.autoUpdate),
      showAnnouncements: asBool(
        sub.showAnnouncements,
        base.subscription.showAnnouncements,
      ),
      sendHwid: asBool(sub.sendHwid, base.subscription.sendHwid),
      userAgent: asString(
        sub.userAgent,
        ["default", "chrome", "safari", "andvpn"] as const,
        base.subscription.userAgent,
      ),
    },
  };
}

export function loadNetworkSettings(
  storage: Pick<Storage, "getItem"> | null = typeof localStorage !== "undefined"
    ? localStorage
    : null,
): NetworkSettings {
  if (!storage) return defaultNetworkSettings();
  try {
    const raw = storage.getItem(NETWORK_SETTINGS_KEY);
    if (!raw) return defaultNetworkSettings();
    return normalizeNetworkSettings(JSON.parse(raw));
  } catch {
    return defaultNetworkSettings();
  }
}

export function saveNetworkSettings(
  settings: NetworkSettings,
  storage: Pick<Storage, "setItem"> | null = typeof localStorage !== "undefined"
    ? localStorage
    : null,
): NetworkSettings {
  const normalized = normalizeNetworkSettings(settings);
  if (storage) {
    try {
      storage.setItem(NETWORK_SETTINGS_KEY, JSON.stringify(normalized));
    } catch {
      /* quota */
    }
  }
  return normalized;
}

export function patchNetworkSettings(
  patch: Partial<{
    tunnel: Partial<NetworkSettings["tunnel"]>;
    dns: Partial<NetworkSettings["dns"]>;
    routing: Partial<NetworkSettings["routing"]>;
    speedTest: Partial<NetworkSettings["speedTest"]>;
    subscription: Partial<NetworkSettings["subscription"]>;
  }>,
  current: NetworkSettings = loadNetworkSettings(),
  storage: Pick<Storage, "getItem" | "setItem"> | null =
    typeof localStorage !== "undefined" ? localStorage : null,
): NetworkSettings {
  return saveNetworkSettings(
    {
      ...current,
      tunnel: { ...current.tunnel, ...patch.tunnel },
      dns: { ...current.dns, ...patch.dns },
      routing: { ...current.routing, ...patch.routing },
      speedTest: { ...current.speedTest, ...patch.speedTest },
      subscription: { ...current.subscription, ...patch.subscription },
    },
    storage,
  );
}

/** Active public DNS addresses for Connect status chips / OpenVPN scaffolding. */
export function activeDnsAddresses(settings: NetworkSettings): string[] {
  return settings.dns.servers
    .filter((s) => s.enabled && s.address)
    .map((s) => s.address);
}

export function subscriptionUserAgent(settings: NetworkSettings): string {
  switch (settings.subscription.userAgent) {
    case "chrome":
      return "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36";
    case "safari":
      return "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15";
    case "andvpn":
      return "AndVPN-Desktop/1";
    default:
      return "AndVPN-Desktop/1";
  }
}

/** Headers for subscription refresh — HWID only when explicitly enabled. */
export function subscriptionFetchHeaders(
  settings: NetworkSettings,
  deviceId: string | null | undefined,
): Record<string, string> {
  const headers: Record<string, string> = {
    "User-Agent": subscriptionUserAgent(settings),
  };
  if (settings.subscription.sendHwid && deviceId?.trim()) {
    headers["X-HWID"] = deviceId.trim();
  }
  return headers;
}

function isShareLinkBlob(raw: string): boolean {
  const t = raw.trim();
  return t.startsWith("vmess://") || t.startsWith("vless://") || /(^|\n)\s*vmess:\/\//.test(t);
}

function outboundTagFor(action: RouteAction): string {
  if (action === "block") return "block";
  if (action === "direct") return "direct";
  return "proxy";
}

function ruleToXrayField(rule: RoutingRule): Record<string, unknown> | null {
  if (!rule.enabled) return null;
  const field: Record<string, unknown> = {
    type: "field",
    outboundTag: outboundTagFor(rule.action),
  };
  if (rule.geosite?.length) field.domain = rule.geosite.map((g) => `geosite:${g}`);
  if (rule.domains?.length) {
    const existing = Array.isArray(field.domain) ? (field.domain as string[]) : [];
    field.domain = [...existing, ...rule.domains];
  }
  if (rule.geoip?.length) field.ip = rule.geoip.map((g) => `geoip:${g}`);
  if (rule.ips?.length) {
    const existing = Array.isArray(field.ip) ? (field.ip as string[]) : [];
    field.ip = [...existing, ...rule.ips];
  }
  if (rule.port?.trim()) field.port = rule.port.trim();
  const hasMatch =
    (Array.isArray(field.domain) && field.domain.length > 0) ||
    (Array.isArray(field.ip) && field.ip.length > 0) ||
    typeof field.port === "string";
  return hasMatch ? field : null;
}

/**
 * Merge AndVPN DNS / optional routing into a V2Ray JSON blob.
 * Share links are returned unchanged (Rust expands them with its own DNS).
 * Full JSON: patch dns when applyToV2Ray; append rules only when manageRules is on
 * so existing geosite routing stays intact by default.
 */
export function applyNetworkSettingsToV2RayConfig(
  raw: string,
  settings: NetworkSettings,
): string {
  const trimmed = raw.trim();
  if (!trimmed || isShareLinkBlob(trimmed) || !settings.dns.applyToV2Ray) {
    return raw;
  }
  let value: unknown;
  try {
    value = JSON.parse(trimmed);
  } catch {
    return raw;
  }
  if (!value || typeof value !== "object" || Array.isArray(value)) return raw;
  const root = value as Record<string, unknown>;

  const servers = activeDnsAddresses(settings);
  if (servers.length) {
    const dnsObj =
      root.dns && typeof root.dns === "object" && !Array.isArray(root.dns)
        ? { ...(root.dns as Record<string, unknown>) }
        : {};
    dnsObj.servers = servers;
    dnsObj.queryStrategy = settings.dns.queryStrategy;
    if (settings.dns.fakeDns) {
      dnsObj.servers = ["fakedns", ...servers];
    }
    root.dns = dnsObj;
  }

  if (settings.routing.manageRules) {
    const routing =
      root.routing && typeof root.routing === "object" && !Array.isArray(root.routing)
        ? { ...(root.routing as Record<string, unknown>) }
        : {};
    routing.domainStrategy = settings.routing.domainStrategy;
    const existing = Array.isArray(routing.rules)
      ? [...(routing.rules as unknown[])]
      : [];
    const extras = settings.routing.rules
      .map(ruleToXrayField)
      .filter((r): r is Record<string, unknown> => r != null);
    // Prepend user rules so they win over catch-all proxy rules.
    routing.rules = [...extras, ...existing];
    root.routing = routing;
  } else if (root.routing && typeof root.routing === "object" && !Array.isArray(root.routing)) {
    // Domain strategy only — do not rewrite geosite rule lists.
    root.routing = {
      ...(root.routing as Record<string, unknown>),
      domainStrategy: settings.routing.domainStrategy,
    };
  }

  return `${JSON.stringify(root, null, 2)}\n`;
}

/** OpenVPN snippet lines when applyToOpenVpn is enabled (backend may append later). */
export function openVpnDnsOptionLines(settings: NetworkSettings): string[] {
  if (!settings.dns.applyToOpenVpn) return [];
  return activeDnsAddresses(settings)
    .filter((a) => /^\d{1,3}(\.\d{1,3}){3}$/.test(a) || a.includes(":"))
    .map((a) => `dhcp-option DNS ${a}`);
}
