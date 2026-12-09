import { describe, expect, it } from "vitest";
import {
  looksConnectedButUnusable,
  sanitizeConnectMessage,
  shouldOfferV2RayFallback,
} from "./vpnApi";

const t = (key: string) =>
  key === "connect.helperNeeded"
    ? "AndVPN needs one-time permission to install its network helper."
    : key === "connect.failed"
      ? "Connection failed"
      : key;

describe("sanitizeConnectMessage", () => {
  it("maps PowerShell WireGuard UAC cancel to AndVPN helper copy", () => {
    const raw =
      'Could not start elevated WireGuard (Start-Process : The operation was canceled by the user. C:\\Program Files\\WireGuard\\wireguard.exe)';
    const out = sanitizeConnectMessage(raw, t);
    expect(out).toContain("AndVPN");
    expect(out.toLowerCase()).not.toContain("wireguard.exe");
    expect(out.toLowerCase()).not.toContain("start-process");
  });

  it("maps OpenVPN cancel copy", () => {
    const raw =
      "Administrator approval was cancelled. OpenVPN needs permission to configure the Windows tunnel adapter.";
    // Backend already sanitizes; frontend still catches leftover product names via helper code.
    const coded = `andvpn_helper_permission_needed: ${raw}`;
    expect(sanitizeConnectMessage(coded, t)).toContain("AndVPN");
  });

  it("passes short clean messages", () => {
    expect(sanitizeConnectMessage("Import a profile first.", t)).toBe(
      "Import a profile first.",
    );
  });
});

describe("shouldOfferV2RayFallback", () => {
  it("offers one-click switch when OpenVPN fails on blocked network and V2Ray exists", () => {
    expect(
      shouldOfferV2RayFallback(
        "failed",
        "OPENVPN",
        "AndVPN did not establish a tunnel within 60 seconds. Could not reach the VPN server (network or protocol blocked).",
        ["WIREGUARD", "OPENVPN", "V2RAY"],
      ),
    ).toBe(true);
  });

  it("offers V2Ray when OpenVPN flaps after a false Connected", () => {
    expect(
      shouldOfferV2RayFallback(
        "failed",
        "OPENVPN",
        "AndVPN OpenVPN tunnel kept resetting after connect — not usable. Prefer V2Ray on this network.",
        ["OPENVPN", "V2RAY"],
      ),
    ).toBe(true);
  });

  it("offers V2Ray when OpenVPN is connected but unusable", () => {
    expect(looksConnectedButUnusable("OpenVPN tunnel up but not usable")).toBe(
      true,
    );
    expect(
      shouldOfferV2RayFallback(
        "connected",
        "OPENVPN",
        "AndVPN OpenVPN tunnel kept resetting after connect — not usable. Prefer V2Ray on this network.",
        ["OPENVPN", "V2RAY"],
      ),
    ).toBe(true);
  });

  it("hides fallback when already on V2Ray, not failed, missing V2Ray, or helper/auth error", () => {
    expect(
      shouldOfferV2RayFallback("failed", "V2RAY", "timeout", ["OPENVPN", "V2RAY"]),
    ).toBe(false);
    expect(
      shouldOfferV2RayFallback("disconnected", "OPENVPN", "timeout", ["OPENVPN", "V2RAY"]),
    ).toBe(false);
    expect(
      shouldOfferV2RayFallback("failed", "OPENVPN", "timeout", ["OPENVPN"]),
    ).toBe(false);
    expect(
      shouldOfferV2RayFallback(
        "failed",
        "OPENVPN",
        "AndVPN needs one-time permission to install its network helper.",
        ["OPENVPN", "V2RAY"],
      ),
    ).toBe(false);
    expect(
      shouldOfferV2RayFallback(
        "failed",
        "OPENVPN",
        "Authentication failed — re-import the device profile.",
        ["OPENVPN", "V2RAY"],
      ),
    ).toBe(false);
  });
});
