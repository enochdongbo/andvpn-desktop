import { describe, expect, it } from "vitest";
import { fallbackImportChoices, nativeAndVpnFile } from "./importPolicy";

describe("import policy", () => {
  it("prioritizes native AndVPN files", () => {
    expect(nativeAndVpnFile("My_Profile.ANDVPN")).toBe(true);
    expect(nativeAndVpnFile("profile.ovpn")).toBe(false);
  });

  it("offers OpenVPN as the primary choice for ovpn files", () => {
    expect(fallbackImportChoices("client.ovpn")[0].id).toBe("openvpn");
  });

  it("offers all likely formats for conf and txt files", () => {
    expect(fallbackImportChoices("profile.conf").map((choice) => choice.id)).toEqual([
      "wireguard",
      "openvpn",
      "andvpn",
    ]);
  });

  it("defaults JSON to an AndVPN JSON profile", () => {
    expect(fallbackImportChoices("profile.json")[0].id).toBe("andvpn");
  });
});
