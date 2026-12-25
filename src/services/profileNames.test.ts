import { describe, expect, it } from "vitest";
import { shownName } from "./profileNames";
import { profileProbeTarget, profileProtoTag } from "./profiles";
import type { AndVpnConfig } from "../types/andvpn";

const profile = (id: string, name: string, types: string[], endpoint = "vs.example.com") =>
  ({
    deviceId: id,
    deviceName: name,
    activeProtocol: types[0],
    protocols: types.map((protocol) => ({ protocol, endpoint, port: 443, config: "c" })),
  }) as unknown as AndVpnConfig;

describe("profile names and tags", () => {
  it("replaces machine-made names and leaves typed ones", () => {
    const all = [
      profile("1", "Imported WireGuard", ["WIREGUARD"]),
      profile("2", "pool_1787419511855_g", ["OPENVPN"]),
      profile("3", "Imported WireGuard", ["WIREGUARD"]),
      profile("4", "001-ekd", ["V2RAY", "OPENVPN"]),
      profile("5", "pool_17_x", ["V2RAY", "OPENVPN"]),
    ];
    expect(all.map((p) => shownName(p, all))).toEqual([
      "WireGuard",
      "OpenVPN",
      "WireGuard 2",
      "001-ekd",
      "AndVPN",
    ]);
  });

  it("tags each type", () => {
    const tag = (t: string) => profileProtoTag(profile("1", "x", [t]));
    expect(["V2RAY", "WIREGUARD", "AMNEZIAWG", "OPENVPN"].map(tag)).toEqual([
      "AND",
      "WG",
      "WG+",
      "OVPN",
    ]);
  });

  it("does not show or ping a port twice", () => {
    expect(profileProbeTarget(profile("1", "x", ["V2RAY"], "vs.example.com:443"))).toEqual({
      host: "vs.example.com",
      port: 443,
    });
  });
});
