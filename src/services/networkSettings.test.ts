import { describe, expect, it } from "vitest";
import {
  applyNetworkSettingsToV2RayConfig,
  createDnsServer,
  createRoutingRule,
  defaultNetworkSettings,
  loadNetworkSettings,
  noteGeoAssetImport,
  normalizeNetworkSettings,
  openVpnDnsOptionLines,
  patchNetworkSettings,
  reorderRoutingRules,
  routingRuleCriteria,
  speedTestEndpointHost,
  subscriptionFetchHeaders,
  subscriptionUserAgent,
} from "./networkSettings";

function memoryStorage(seed?: string): Storage {
  const map = new Map<string, string>();
  if (seed) map.set("andvpn.networkSettings.v1", seed);
  return {
    get length() {
      return map.size;
    },
    clear: () => map.clear(),
    getItem: (k) => map.get(k) ?? null,
    key: (i) => [...map.keys()][i] ?? null,
    removeItem: (k) => {
      map.delete(k);
    },
    setItem: (k, v) => {
      map.set(k, v);
    },
  };
}

describe("networkSettings", () => {
  it("normalizes corrupt input to safe defaults", () => {
    const s = normalizeNetworkSettings({ tunnel: { killSwitch: "yes" }, dns: null });
    expect(s.tunnel.killSwitch).toBe(false);
    expect(s.tunnel.includeLocalNetworks).toBe(false);
    expect(s.dns.servers.length).toBeGreaterThan(0);
    expect(s.dns.options.disableCache).toBe(false);
    expect(s.routing.manageRules).toBe(false);
    expect(s.geoAssets.source).toContain("v2fly");
    expect(s.advanced.proxySharePort).toBe(10808);
  });

  it("round-trips through storage", () => {
    const store = memoryStorage();
    const next = patchNetworkSettings(
      {
        tunnel: { killSwitch: true, includeLocalNetworks: true },
        dns: { fakeDns: true, options: { disableCache: true } },
      },
      defaultNetworkSettings(),
      store,
    );
    expect(next.tunnel.killSwitch).toBe(true);
    expect(next.tunnel.includeLocalNetworks).toBe(true);
    expect(loadNetworkSettings(store).dns.fakeDns).toBe(true);
    expect(loadNetworkSettings(store).dns.options.disableCache).toBe(true);
  });

  it("merges DNS into full JSON without wiping routing when manageRules is off", () => {
    const settings = defaultNetworkSettings();
    settings.dns.applyToV2Ray = true;
    settings.dns.remoteDns = "9.9.9.9";
    settings.dns.domesticDns = "9.9.9.9";
    settings.dns.servers = [
      {
        id: "a",
        label: "a",
        address: "9.9.9.9",
        transport: "udp",
        enabled: true,
      },
    ];
    settings.dns.options.disableFallback = true;
    settings.routing.manageRules = false;
    settings.routing.domainStrategy = "IPIfNonMatch";

    const raw = JSON.stringify({
      outbounds: [{ tag: "proxy", protocol: "vmess" }],
      routing: {
        domainStrategy: "AsIs",
        rules: [{ type: "field", domain: ["geosite:google"], outboundTag: "proxy" }],
      },
    });
    const out = JSON.parse(applyNetworkSettingsToV2RayConfig(raw, settings));
    expect(out.dns.servers).toEqual(["9.9.9.9"]);
    expect(out.dns.disableFallback).toBe(true);
    expect(out.routing.domainStrategy).toBe("IPIfNonMatch");
    expect(out.routing.rules).toHaveLength(1);
    expect(out.routing.rules[0].domain).toEqual(["geosite:google"]);
  });

  it("maps DoH transport and domestic split DNS", () => {
    const settings = defaultNetworkSettings();
    settings.dns.applyToV2Ray = true;
    settings.dns.remoteDns = "1.1.1.1";
    settings.dns.domesticDns = "223.5.5.5";
    settings.dns.servers = [
      createDnsServer({
        address: "https://1.1.1.1/dns-query",
        transport: "doh",
        enabled: true,
      }),
    ];
    const out = JSON.parse(
      applyNetworkSettingsToV2RayConfig(
        JSON.stringify({ outbounds: [{ tag: "proxy" }] }),
        settings,
      ),
    );
    expect(out.dns.servers[0]).toEqual({ address: "https://1.1.1.1/dns-query" });
    expect(out.dns.servers.some((s: { domains?: string[] }) => s?.domains?.[0] === "geosite:cn")).toBe(
      true,
    );
  });

  it("prepends managed geosite rules when opted in and injects blackhole for block", () => {
    const settings = defaultNetworkSettings();
    settings.routing.manageRules = true;
    settings.routing.rules = [
      {
        id: "g",
        name: "Google",
        enabled: true,
        action: "proxy",
        geosite: ["google"],
      },
      {
        id: "b",
        name: "Block 443",
        enabled: true,
        action: "block",
        port: "443",
        network: "udp",
      },
    ];
    const raw = JSON.stringify({
      outbounds: [{ tag: "proxy", protocol: "vmess" }],
      routing: { rules: [{ type: "field", network: "tcp,udp", outboundTag: "proxy" }] },
    });
    const out = JSON.parse(applyNetworkSettingsToV2RayConfig(raw, settings));
    expect(out.routing.rules[0].domain).toEqual(["geosite:google"]);
    expect(out.routing.rules[1].outboundTag).toBe("block");
    expect(out.routing.rules[1].network).toBe("udp");
    expect(out.routing.rules).toHaveLength(3);
    expect(out.outbounds.some((o: { tag: string }) => o.tag === "block")).toBe(true);
  });

  it("reorders routing rules and summarizes criteria", () => {
    const a = createRoutingRule({ id: "a", name: "A", geosite: ["google"] });
    const b = createRoutingRule({ id: "b", name: "B", geoip: ["private"] });
    const reordered = reorderRoutingRules([a, b], 0, 1);
    expect(reordered.map((r) => r.id)).toEqual(["b", "a"]);
    expect(routingRuleCriteria(a)).toContain("geosite:google");
  });

  it("notes geo asset import without network I/O", () => {
    const next = noteGeoAssetImport(defaultNetworkSettings(), "url", "https://example.test/geo");
    expect(next.geoAssets.statusNote).toContain("Import from URL");
    expect(next.geoAssets.statusNote).toContain("example.test");
  });

  it("resolves speed-test endpoint hosts", () => {
    expect(speedTestEndpointHost("google")).toContain("google");
    expect(speedTestEndpointHost("cloudflare")).toContain("cloudflare");
  });

  it("leaves share links untouched", () => {
    const settings = defaultNetworkSettings();
    const link = "vmess://eyJ2IjoiMiJ9";
    expect(applyNetworkSettingsToV2RayConfig(link, settings)).toBe(link);
  });

  it("builds OpenVPN DNS lines only when enabled", () => {
    const settings = defaultNetworkSettings();
    expect(openVpnDnsOptionLines(settings)).toEqual([]);
    settings.dns.applyToOpenVpn = true;
    expect(openVpnDnsOptionLines(settings)[0]).toMatch(/^dhcp-option DNS /);
  });

  it("adds X-HWID only when sendHwid is on and supports custom UA", () => {
    const settings = defaultNetworkSettings();
    expect(subscriptionFetchHeaders(settings, "dev-1")["X-HWID"]).toBeUndefined();
    settings.subscription.sendHwid = true;
    expect(subscriptionFetchHeaders(settings, "dev-1")["X-HWID"]).toBe("dev-1");
    settings.subscription.userAgent = "custom";
    settings.subscription.customUserAgent = "MyAgent/9";
    expect(subscriptionUserAgent(settings)).toBe("MyAgent/9");
  });
});
