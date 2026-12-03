import { describe, expect, it } from "vitest";
import { sanitizeConnectMessage } from "./vpnApi";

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
