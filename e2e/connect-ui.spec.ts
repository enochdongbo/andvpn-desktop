import { expect, test } from "@playwright/test";

/**
 * Connect screen smoke against Vite preview (browser stub / no Tauri).
 * Validates brand, Connect control, protocol/server chips, and nav.
 */
test.describe("AndVPN Connect UI", () => {
  test("shows brand, Connect, protocol/server chips", async ({ page }) => {
    await page.goto("/");
    await page.waitForLoadState("networkidle");

    await expect(page.getByRole("heading", { name: "AndVPN" })).toBeVisible();
    await expect(page.getByText("One client. Every protocol.")).toBeVisible();

    const connect = page.getByRole("button", { name: /connect/i }).first();
    await expect(connect).toBeVisible();

    await expect(page.getByText(/PROTOCOL/i).first()).toBeVisible();
    await expect(page.getByText(/SERVER/i).first()).toBeVisible();

    await expect(page.getByRole("button", { name: /^Connect$/i }).or(page.locator(".nav-item").filter({ hasText: "Connect" })).first()).toBeVisible();

    await page.screenshot({
      path: "e2e/results/connect-ui.png",
      fullPage: true,
    });
  });

  test("bottom nav reaches Settings", async ({ page }) => {
    await page.goto("/");
    await page.waitForLoadState("networkidle");
    await page.getByText("Settings", { exact: true }).click();
    await expect(page.getByText(/AndVPN Helper|Check for updates|Privacy/i).first()).toBeVisible({
      timeout: 10_000,
    });
    await page.screenshot({ path: "e2e/results/settings-ui.png", fullPage: true });
  });

  test("failed OpenVPN shows one-click Switch to V2Ray & Connect when V2Ray is configured", async ({ page }) => {
    await page.setViewportSize({ width: 420, height: 720 });
    const sampleConfig = {
      version: 1,
      deviceId: "e2e-dev-1",
      deviceName: "E2E Device",
      ipAddress: "10.8.0.2",
      activeProtocol: "OPENVPN",
      protocols: [
        {
          protocol: "OPENVPN",
          displayName: "OpenVPN",
          config: "client\nremote vs.andgroupco.com 1194 udp\n",
          transport: "udp",
          port: 1194,
          endpoint: "vs.andgroupco.com",
          speedRating: 4,
          securityRating: 5,
          bestFor: ["desktop"],
        },
        {
          protocol: "V2RAY",
          displayName: "V2Ray",
          config: "vmess://eyJhZGQiOiJ2cy5hbmRncm91cGNvLmNvbSIsInBvcnQiOiI0NDMiLCJpZCI6IjExMTExMTExLTExMTEtMTExMS0xMTExLTExMTExMTExMTExMSIsImFpZCI6IjAiLCJzY3kiOiJhdXRvIiwibmV0Ijoid3MiLCJ0eXBlIjoibm9uZSIsImhvc3QiOiJ2cy5hbmRncm91cGNvLmNvbSIsInBhdGgiOiIvdjJyYXkiLCJ0bHMiOiJ0bHMifQ==",
          transport: "ws",
          port: 443,
          endpoint: "vs.andgroupco.com",
          speedRating: 5,
          securityRating: 5,
          bestFor: ["desktop"],
        },
      ],
      servers: [
        {
          id: "sg-1",
          name: "Primary Server",
          location: "Singapore",
          region: "apac",
          flag: "sg",
          endpoint: "vs.andgroupco.com",
          load: 10,
          protocols: ["OPENVPN", "V2RAY"],
          isCurrent: true,
        },
      ],
      connection: {
        sessionEndpoint: "https://vpn.andgroupco.com/api/vpn/session",
        heartbeatInterval: 60,
        clientType: "andvpn-desktop",
      },
    };

    await page.addInitScript((cfg) => {
      localStorage.setItem(
        "andvpn.profiles.v1",
        JSON.stringify({ activeId: cfg.deviceId, profiles: [cfg] }),
      );
    }, sampleConfig);

    await page.goto("/");
    await page.waitForLoadState("networkidle");

    await page.locator(".connect-btn").click();
    await expect(page.getByText("Connection failed")).toBeVisible();

    const fallback = page.getByRole("button", { name: /Switch to V2Ray & Connect/i });
    await expect(fallback).toBeVisible();

    await fallback.click();
    await expect(page.locator(".selector-chip__value").first()).toHaveText("V2Ray");
  });
});
