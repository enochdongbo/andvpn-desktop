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
export type SubUserAgent = "default" | "custom" | "chrome" | "safari" | "andvpn";

export interface DnsServerEntry {
  id: string;
  label: string;
  /** Host, IP, or DoH URL — never secrets. */
  address: string;
  transport: DnsTransport;
  enabled: boolean;
}

export interface DnsOptions {
  log: boolean;
  disableCache: boolean;
  disableFallback: boolean;
  disableFallbackIfMatch: boolean;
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
  /** Comma-separated sniff protocols (http, tls, bittorrent). */
  protocol?: string;
  /** Comma-separated networks (tcp, udp). */
  network?: string;
}

export interface GeoAssetsPrefs {
  /** Public source label (repo / URL hint) — no secrets. */
  source: string;
  /** Last local import / status note for UI. */
  statusNote: string;
}

export interface AdvancedPrefs {
  proxyShareEnabled: boolean;
  proxySharePort: number;
  onDemandEnabled: boolean;
}

export interface NetworkSettings {
  version: 1;
  tunnel: {
    killSwitch: boolean;
    enforceRoutes: boolean;
    includeAllNetworks: boolean;
    /** Include LAN destinations in the tunnel (desktop analogue of V2Box include-local). */
    includeLocalNetworks: boolean;
  };
  dns: {
    fakeDns: boolean;
    queryStrategy: DnsQueryStrategy;
    servers: DnsServerEntry[];
    /** Prefer for proxied destinations (split DNS hint). */
    remoteDns: string;
    /** Prefer for direct / domestic destinations. */
    domesticDns: string;
    options: DnsOptions;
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
    /** Used when userAgent === "custom". */
    customUserAgent: string;
  };
  geoAssets: GeoAssetsPrefs;
  advanced: AdvancedPrefs;
}

export const SPEED_TEST_ENDPOINTS = [
  { key: "google", label: "google", host: "www.google.com" },
  { key: "cloudflare", label: "cloudflare", host: "www.cloudflare.com" },
  { key: "baidu", label: "baidu", host: "www.baidu.com" },
] as const;

export type SpeedTestEndpointKey = (typeof SPEED_TEST_ENDPOINTS)[number]["key"];

const PUBLIC_DNS: DnsServerEntry[] = [
  {
    id: "dns-cf-udp",
    label: "Cloudflare UDP",
    address: "1.1.1.1",
    transport: "udp",
    enabled: true,
  },
  {
    id: "dns-cf-doh",
    label: "Cloudflare DoH",
    address: "https://1.1.1.1/dns-query",
    transport: "doh",
    enabled: false,
  },
  {
    id: "dns-google-udp",
    label: "Google UDP",
    address: "8.8.8.8",
    transport: "udp",
    enabled: true,
  },
  {
    id: "dns-quad9-udp",
    label: "Quad9 UDP",
    address: "9.9.9.9",
    transport: "udp",
    enabled: false,
  },
];

/** Safe default LAN/private bypass rules — inactive until manageRules is on. */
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

function newId(prefix: string): string {
  return `${prefix}-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;
}

export function defaultNetworkSettings(): NetworkSettings {
  return {
    version: 1,
    tunnel: {
      killSwitch: false,
      enforceRoutes: false,
      includeAllNetworks: true,
      includeLocalNetworks: false,
    },
    dns: {
      fakeDns: false,
      queryStrategy: "UseIP",
      servers: PUBLIC_DNS.map((s) => ({ ...s })),
      remoteDns: "1.1.1.1",
      domesticDns: "8.8.8.8",
      options: {
        log: false,
        disableCache: false,
        disableFallback: false,
        disableFallbackIfMatch: false,
      },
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
      customUserAgent: "",
    },
    geoAssets: {
      source: "v2fly/domain-list-community",
      statusNote: "",
    },
    advanced: {
      proxyShareEnabled: false,
      proxySharePort: 10808,
      onDemandEnabled: false,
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

function parseStringList(v: unknown): string[] | undefined {
  if (!Array.isArray(v)) return undefined;
  const list = v.filter((x): x is string => typeof x === "string" && x.trim().length > 0);
  return list.length ? list : undefined;
}

export function createDnsServer(partial?: Partial<DnsServerEntry>): DnsServerEntry {
  return {
    id: partial?.id ?? newId("dns"),
    label: partial?.label?.trim() || "Custom DNS",
    address: partial?.address?.trim() || "1.1.1.1",
    transport: partial?.transport ?? "udp",
    enabled: partial?.enabled ?? true,
  };
}

export function createRoutingRule(partial?: Partial<RoutingRule>): RoutingRule {
  return {
    id: partial?.id ?? newId("rule"),
    name: partial?.name?.trim() || "New rule",
    enabled: partial?.enabled ?? true,
    action: partial?.action ?? "proxy",
    geosite: partial?.geosite,
    geoip: partial?.geoip,
    domains: partial?.domains,
    ips: partial?.ips,
    port: partial?.port,
    protocol: partial?.protocol,
    network: partial?.network,
  };
}

/** Reorder rules by moving index `from` to `to` (stable for UI ↑/↓). */
export function reorderRoutingRules(
  rules: RoutingRule[],
  from: number,
  to: number,
): RoutingRule[] {
  if (
    from < 0 ||
    to < 0 ||
    from >= rules.length ||
    to >= rules.length ||
    from === to
  ) {
    return rules.map((r) => ({ ...r }));
  }
  const next = rules.map((r) => ({ ...r }));
  const [item] = next.splice(from, 1);
  next.splice(to, 0, item);
  return next;
}

export function speedTestEndpointHost(key: string): string {
  const hit = SPEED_TEST_ENDPOINTS.find((e) => e.key === key);
  return hit?.host ?? SPEED_TEST_ENDPOINTS[1].host;
}

export function normalizeNetworkSettings(raw: unknown): NetworkSettings {
  const base = defaultNetworkSettings();
  if (!raw || typeof raw !== "object") return base;
  const o = raw as Record<string, unknown>;
  const tunnel = (o.tunnel ?? {}) as Record<string, unknown>;
  const dns = (o.dns ?? {}) as Record<string, unknown>;
  const dnsOpts = (dns.options ?? {}) as Record<string, unknown>;
  const routing = (o.routing ?? {}) as Record<string, unknown>;
  const speed = (o.speedTest ?? {}) as Record<string, unknown>;
  const sub = (o.subscription ?? {}) as Record<string, unknown>;
  const geo = (o.geoAssets ?? {}) as Record<string, unknown>;
  const adv = (o.advanced ?? {}) as Record<string, unknown>;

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
          geosite: parseStringList(r.geosite),
          geoip: parseStringList(r.geoip),
          domains: parseStringList(r.domains),
          ips: parseStringList(r.ips),
          port: typeof r.port === "string" ? r.port : undefined,
          protocol: typeof r.protocol === "string" ? r.protocol : undefined,
          network: typeof r.network === "string" ? r.network : undefined,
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
      includeLocalNetworks: asBool(
        tunnel.includeLocalNetworks,
        base.tunnel.includeLocalNetworks,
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
      remoteDns:
        typeof dns.remoteDns === "string" && dns.remoteDns.trim()
          ? dns.remoteDns.trim()
          : base.dns.remoteDns,
      domesticDns:
        typeof dns.domesticDns === "string" && dns.domesticDns.trim()
          ? dns.domesticDns.trim()
          : base.dns.domesticDns,
      options: {
        log: asBool(dnsOpts.log, base.dns.options.log),
        disableCache: asBool(dnsOpts.disableCache, base.dns.options.disableCache),
        disableFallback: asBool(
          dnsOpts.disableFallback,
          base.dns.options.disableFallback,
        ),
        disableFallbackIfMatch: asBool(
          dnsOpts.disableFallbackIfMatch,
          base.dns.options.disableFallbackIfMatch,
        ),
      },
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
        ["default", "custom", "chrome", "safari", "andvpn"] as const,
        base.subscription.userAgent,
      ),
      customUserAgent:
        typeof sub.customUserAgent === "string"
          ? sub.customUserAgent.trim()
          : base.subscription.customUserAgent,
    },
    geoAssets: {
      source:
        typeof geo.source === "string" && geo.source.trim()
          ? geo.source.trim()
          : base.geoAssets.source,
      statusNote:
        typeof geo.statusNote === "string"
          ? geo.statusNote
          : base.geoAssets.statusNote,
    },
    advanced: {
      proxyShareEnabled: asBool(adv.proxyShareEnabled, base.advanced.proxyShareEnabled),
      proxySharePort: clampInt(adv.proxySharePort, 1024, 65535, base.advanced.proxySharePort),
      onDemandEnabled: asBool(adv.onDemandEnabled, base.advanced.onDemandEnabled),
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
    dns: Partial<Omit<NetworkSettings["dns"], "options" | "servers">> & {
      options?: Partial<DnsOptions>;
      servers?: DnsServerEntry[];
    };
    routing: Partial<Omit<NetworkSettings["routing"], "rules">> & {
      rules?: RoutingRule[];
    };
    speedTest: Partial<NetworkSettings["speedTest"]>;
    subscription: Partial<NetworkSettings["subscription"]>;
    geoAssets: Partial<NetworkSettings["geoAssets"]>;
    advanced: Partial<NetworkSettings["advanced"]>;
  }>,
  current: NetworkSettings = loadNetworkSettings(),
  storage: Pick<Storage, "getItem" | "setItem"> | null =
    typeof localStorage !== "undefined" ? localStorage : null,
): NetworkSettings {
  return saveNetworkSettings(
    {
      ...current,
      tunnel: { ...current.tunnel, ...patch.tunnel },
      dns: {
        ...current.dns,
        ...patch.dns,
        options: { ...current.dns.options, ...patch.dns?.options },
        servers: patch.dns?.servers ?? current.dns.servers,
      },
      routing: {
        ...current.routing,
        ...patch.routing,
        rules: patch.routing?.rules ?? current.routing.rules,
      },
      speedTest: { ...current.speedTest, ...patch.speedTest },
      subscription: { ...current.subscription, ...patch.subscription },
      geoAssets: { ...current.geoAssets, ...patch.geoAssets },
      advanced: { ...current.advanced, ...patch.advanced },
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

/** Map a DNS entry to an Xray dns.servers item (string or object). */
export function dnsEntryToXrayServer(entry: DnsServerEntry): string | Record<string, unknown> {
  if (entry.transport === "doh" || entry.address.startsWith("https://")) {
    return { address: entry.address };
  }
  if (entry.transport === "dot") {
    const host = entry.address.replace(/^tls:\/\//i, "");
    return { address: `tls://${host}` };
  }
  if (entry.transport === "tcp") {
    return { address: entry.address, port: 53 };
  }
  return entry.address;
}

export function buildXrayDnsServers(settings: NetworkSettings): unknown[] {
  const enabled = settings.dns.servers.filter((s) => s.enabled && s.address);
  const list: unknown[] = enabled.map(dnsEntryToXrayServer);
  if (settings.dns.fakeDns) {
    list.unshift("fakedns");
  }
  // Split DNS hints: domestic tagged for cn geosite when distinct from remote.
  const domestic = settings.dns.domesticDns.trim();
  const remote = settings.dns.remoteDns.trim();
  if (domestic && domestic !== remote) {
    list.push({
      address: domestic,
      domains: ["geosite:cn"],
      expectIPs: ["geoip:cn"],
    });
  }
  if (remote && !enabled.some((s) => s.address === remote)) {
    list.push(remote);
  }
  return list;
}

export function subscriptionUserAgent(settings: NetworkSettings): string {
  switch (settings.subscription.userAgent) {
    case "chrome":
      return "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36";
    case "safari":
      return "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15";
    case "custom":
      return settings.subscription.customUserAgent.trim() || "AndVPN-Desktop/1";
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

/** Mark geo import intent in prefs (file/URL hooks; no network I/O here). */
export function noteGeoAssetImport(
  settings: NetworkSettings,
  kind: "file" | "url" | "download",
  detail?: string,
): NetworkSettings {
  const stamp = new Date().toISOString().slice(0, 19).replace("T", " ");
  const note =
    kind === "download"
      ? `Download requested ${stamp}${detail ? ` — ${detail}` : ""}`
      : kind === "url"
        ? `Import from URL queued ${stamp}${detail ? ` — ${detail}` : ""}`
        : `Import from file queued ${stamp}${detail ? ` — ${detail}` : ""}`;
  return {
    ...settings,
    geoAssets: { ...settings.geoAssets, statusNote: note },
  };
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
  if (rule.protocol?.trim()) field.protocol = rule.protocol.trim();
  if (rule.network?.trim()) field.network = rule.network.trim();
  const hasMatch =
    (Array.isArray(field.domain) && field.domain.length > 0) ||
    (Array.isArray(field.ip) && field.ip.length > 0) ||
    typeof field.port === "string" ||
    typeof field.protocol === "string" ||
    typeof field.network === "string";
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

  const servers = buildXrayDnsServers(settings);
  if (servers.length) {
    const dnsObj =
      root.dns && typeof root.dns === "object" && !Array.isArray(root.dns)
        ? { ...(root.dns as Record<string, unknown>) }
        : {};
    dnsObj.servers = servers;
    dnsObj.queryStrategy = settings.dns.queryStrategy;
    if (settings.dns.options.disableCache) dnsObj.disableCache = true;
    if (settings.dns.options.disableFallback) dnsObj.disableFallback = true;
    if (settings.dns.options.disableFallbackIfMatch) {
      dnsObj.disableFallbackIfMatch = true;
    }
    if (settings.dns.options.log) dnsObj.tag = "dns-in";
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

    if (extras.some((r) => r.outboundTag === "block")) {
      const outbounds = Array.isArray(root.outbounds)
        ? [...(root.outbounds as unknown[])]
        : [];
      const hasBlock = outbounds.some(
        (o) =>
          o &&
          typeof o === "object" &&
          (o as Record<string, unknown>).tag === "block",
      );
      if (!hasBlock) {
        outbounds.push({
          tag: "block",
          protocol: "blackhole",
          settings: {},
        });
        root.outbounds = outbounds;
      }
    }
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

/** Summarize a rule for Settings list rows. */
export function routingRuleCriteria(rule: RoutingRule): string {
  const bits: string[] = [];
  if (rule.geosite?.length) bits.push(...rule.geosite.map((g) => `geosite:${g}`));
  if (rule.geoip?.length) bits.push(...rule.geoip.map((g) => `geoip:${g}`));
  if (rule.domains?.length) bits.push(...rule.domains);
  if (rule.ips?.length) bits.push(...rule.ips);
  if (rule.port?.trim()) bits.push(rule.port.trim());
  if (rule.protocol?.trim()) bits.push(`proto:${rule.protocol.trim()}`);
  if (rule.network?.trim()) bits.push(`net:${rule.network.trim()}`);
  return bits.join(", ") || "—";
}
