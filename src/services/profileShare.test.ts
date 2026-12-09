import { describe, expect, it } from "vitest";
import type { AndVpnConfig } from "../types/andvpn";
import {
  encodeAndVpnUri,
  profileShareConfigText,
  profileShareCopyJsonI18nKey,
  profileShareFilename,
  profileShareJson,
  profileShareJsonKind,
  profileSharePayload,
  profileShareUri,
} from "./profileShare";
import { parseImportInput } from "./configParse";

function cfg(opts?: {
  deviceId?: string;
  deviceName?: string;
  protocol?: string;
  protoConfig?: string;
}): AndVpnConfig {
  const protocol = opts?.protocol ?? "V2RAY";
  const protoConfig = opts?.protoConfig ?? "vmess://abc123";
  return {
    version: 1,
    deviceId: opts?.deviceId ?? "dev-1",
    deviceName: opts?.deviceName ?? "Office",
    ipAddress: "",
    activeProtocol: protocol,
    protocols: [
      {
        protocol,
        displayName: protocol,
        config: protoConfig,
        transport: "tcp",
        port: 443,
        endpoint: "vs.example.com",
        speedRating: 5,
        securityRating: 5,
        bestFor: [],
      },
    ],
    servers: [],
    connection: {
      sessionEndpoint: "https://vpn.andgroupco.com/api/vpn/session",
      heartbeatInterval: 60,
      clientType: "andvpn-app",
    },
  };
}

describe("profileShare", () => {
  it("prefers compact protocol URI for share / QR", () => {
    expect(profileShareUri(cfg({ protoConfig: "vless://node" }))).toBe("vless://node");
    expect(profileShareUri(cfg({ protoConfig: "ss://payload" }))).toBe("ss://payload");
  });

  it("falls back to andvpn:// for non-URI blobs", () => {
    const c = cfg({ protoConfig: '{"inbounds":[]}' });
    const uri = profileShareUri(c);
    expect(uri.startsWith("andvpn://")).toBe(true);
    const roundTrip = parseImportInput(uri) as AndVpnConfig;
    expect(roundTrip.deviceId).toBe("dev-1");
    expect(roundTrip.deviceName).toBe("Office");
  });

  it("round-trips encodeAndVpnUri through parseImportInput", () => {
    const c = cfg({ protoConfig: "not-a-uri", protocol: "WIREGUARD" });
    const decoded = parseImportInput(encodeAndVpnUri(c)) as AndVpnConfig;
    expect(decoded.deviceId).toBe(c.deviceId);
    expect(decoded.protocols[0]?.protocol).toBe("WIREGUARD");
  });

  it("exports pretty JSON and safe filenames", () => {
    const c = cfg({ deviceName: "My Phone / Work!" });
    expect(profileShareFilename(c)).toBe("My_Phone_Work.andvpn");
    expect(JSON.parse(profileShareJson(c)).deviceName).toBe("My Phone / Work!");
  });

  it("copies protocol JSON when preferred blob is raw JSON", () => {
    const text = profileShareConfigText(cfg({ protoConfig: '{"outbounds":[{"tag":"proxy"}]}' }));
    expect(JSON.parse(text).outbounds[0].tag).toBe("proxy");
  });

  it("builds a share payload with crowding hint for huge URIs", () => {
    const huge = `vmess://${"a".repeat(2000)}`;
    const payload = profileSharePayload(cfg({ protoConfig: huge }));
    expect(payload.qrCrowded).toBe(true);
    expect(payload.uri).toBe(huge);
  });

  it("labels Copy AndVPN JSON for URI-only or multiprotocol AndVPN shares", () => {
    expect(profileShareJsonKind(cfg({ protoConfig: "vmess://abc" }))).toBe("andvpn");
    expect(profileShareCopyJsonI18nKey(cfg({ protoConfig: "vmess://abc" }))).toBe(
      "share.copyJsonAndvpn",
    );
  });

  it("labels Copy v2ray json when the blob is real V2Ray JSON", () => {
    const c = cfg({ protoConfig: '{"outbounds":[{"tag":"proxy"}]}' });
    expect(profileShareJsonKind(c)).toBe("v2ray");
    expect(profileShareCopyJsonI18nKey(c)).toBe("share.copyJsonV2ray");
  });

  it("labels OpenVPN / WireGuard config copies by protocol", () => {
    expect(
      profileShareJsonKind(
        cfg({ protocol: "OPENVPN", protoConfig: "client\nremote vs.example.com 1194\n" }),
      ),
    ).toBe("openvpn");
    expect(
      profileShareJsonKind(
        cfg({ protocol: "WIREGUARD", protoConfig: "[Interface]\nPrivateKey = x\n" }),
      ),
    ).toBe("wireguard");
  });
});
