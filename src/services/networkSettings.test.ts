import { describe, expect, it } from "vitest";
import {
  applyNetworkSettingsToV2RayConfig,
  defaultNetworkSettings,
  loadNetworkSettings,
  normalizeNetworkSettings,
  openVpnDnsOptionLines,
  patchNetworkSettings,
  subscriptionFetchHeaders,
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
    expect(s.dns.servers.length).toBeGreaterThan(0);
    expect(s.routing.manageRules).toBe(false);
  });

  it("round-trips through storage", () => {
    const store = memoryStorage();
    const next = patchNetworkSettings(
      { tunnel: { killSwitch: true }, dns: { fakeDns: true } },
      defaultNetworkSettings(),
      store,
    );
    expect(next.tunnel.killSwitch).toBe(true);
    expect(loadNetworkSettings(store).dns.fakeDns).toBe(true);
  });

  it("merges DNS into full JSON without wiping routing when manageRules is off", () => {
    const settings = defaultNetworkSettings();
    settings.dns.applyToV2Ray = true;
    settings.dns.servers = [
      {
        id: "a",
        label: "a",
        address: "9.9.9.9",
        transport: "udp",
        enabled: true,
      },
    ];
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
    expect(out.routing.domainStrategy).toBe("IPIfNonMatch");
    expect(out.routing.rules).toHaveLength(1);
    expect(out.routing.rules[0].domain).toEqual(["geosite:google"]);
  });

  it("prepends managed geosite rules when opted in", () => {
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
    ];
    const raw = JSON.stringify({
      outbounds: [{ tag: "proxy", protocol: "vmess" }],
      routing: { rules: [{ type: "field", network: "tcp,udp", outboundTag: "proxy" }] },
    });
    const out = JSON.parse(applyNetworkSettingsToV2RayConfig(raw, settings));
    expect(out.routing.rules[0].domain).toEqual(["geosite:google"]);
    expect(out.routing.rules).toHaveLength(2);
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

  it("adds X-HWID only when sendHwid is on", () => {
    const settings = defaultNetworkSettings();
    expect(subscriptionFetchHeaders(settings, "dev-1")["X-HWID"]).toBeUndefined();
    settings.subscription.sendHwid = true;
    expect(subscriptionFetchHeaders(settings, "dev-1")["X-HWID"]).toBe("dev-1");
  });
});
