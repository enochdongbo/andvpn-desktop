import { describe, expect, it } from "vitest";
import {
  activeProfile,
  configuredProtocols,
  EMPTY_PROFILES,
  maskHost,
  preferredProtocolEntry,
  profileProbeTarget,
  profileProtoTag,
  removeProfile,
  renameProfile,
  selectProfile,
  upsertProfile,
} from "./profiles";
import type { AndVpnConfig } from "../types/andvpn";

function cfg(id: string, protocols: string[] = ["WIREGUARD"]): AndVpnConfig {
  return {
    version: 1,
    deviceId: id,
    deviceName: id.toUpperCase(),
    ipAddress: "",
    activeProtocol: protocols[0] ?? "WIREGUARD",
    protocols: protocols.map((p) => ({
      protocol: p,
      displayName: p,
      config: p === "EMPTY" ? " " : "blob",
      transport: "udp",
      port: 1,
      endpoint: "h",
      speedRating: 1,
      securityRating: 1,
      bestFor: [],
    })),
    servers: [],
    connection: { sessionEndpoint: "", heartbeatInterval: 60, clientType: "andvpn-app" },
  };
}

describe("profile store", () => {
  it("a second import adds instead of overwriting", () => {
    let s = upsertProfile(EMPTY_PROFILES, cfg("a"));
    s = upsertProfile(s, cfg("b"));
    expect(s.profiles.map((p) => p.deviceId)).toEqual(["a", "b"]);
    expect(s.activeId).toBe("b");
  });

  it("re-importing the same deviceId refreshes in place", () => {
    let s = upsertProfile(EMPTY_PROFILES, cfg("a"));
    s = upsertProfile(s, cfg("b"));
    s = upsertProfile(s, { ...cfg("a"), deviceName: "Renewed" });
    expect(s.profiles).toHaveLength(2);
    expect(s.profiles[0].deviceName).toBe("Renewed");
    expect(s.activeId).toBe("a");
  });

  it("switches active profile and ignores unknown ids", () => {
    let s = upsertProfile(upsertProfile(EMPTY_PROFILES, cfg("a")), cfg("b"));
    s = selectProfile(s, "a");
    expect(activeProfile(s)?.deviceId).toBe("a");
    expect(selectProfile(s, "zzz")).toBe(s);
  });

  it("removing the active profile falls back, then empties", () => {
    let s = upsertProfile(upsertProfile(EMPTY_PROFILES, cfg("a")), cfg("b"));
    s = removeProfile(s, "b");
    expect(s.activeId).toBe("a");
    s = removeProfile(s, "a");
    expect(s.activeId).toBeNull();
    expect(activeProfile(s)).toBeNull();
  });

  it("lists only protocols that carry a config blob", () => {
    expect(configuredProtocols(cfg("a", ["WIREGUARD", "OPENVPN", "EMPTY"]))).toEqual([
      "WIREGUARD",
      "OPENVPN",
    ]);
  });

  it("renames a profile display name", () => {
    let s = upsertProfile(EMPTY_PROFILES, cfg("a"));
    s = renameProfile(s, "a", "  Office  ");
    expect(s.profiles[0].deviceName).toBe("Office");
    expect(renameProfile(s, "a", "   ")).toBe(s);
  });

  it("prefers V2Ray for probe target and proto tag", () => {
    const c = cfg("a", ["OPENVPN", "V2RAY"]);
    expect(preferredProtocolEntry(c)?.protocol).toBe("V2RAY");
    expect(profileProbeTarget(c)).toEqual({ host: "h", port: 1 });
    expect(profileProtoTag(c)).toBe("AND");
    expect(maskHost("vs.andgroupco.com")).toContain("****");
  });
});
