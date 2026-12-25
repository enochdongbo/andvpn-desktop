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
    await expect(page.getByTestId("pin-window")).toBeDisabled();

    await expect(page.getByText(/PROTOCOL/i).first()).toBeVisible();
    await expect(page.getByText(/SERVER/i).first()).toBeVisible();

    await expect(page.getByRole("button", { name: /^Connect$/i }).or(page.locator(".nav-item").filter({ hasText: "Connect" })).first()).toBeVisible();
    await expect(page.locator(".selector-chip__value").first()).toHaveText("V2Ray");

    await page.screenshot({
      path: "e2e/results/connect-ui.png",
      fullPage: true,
    });
  });

  test("connect content fits the default desktop viewport without scrolling", async ({ page }) => {
    await page.setViewportSize({ width: 420, height: 720 });
    await page.goto("/");

    const view = page.locator(".connect-view");
    await expect(view).toBeVisible();
    const dimensions = await view.evaluate((element) => ({
      clientHeight: element.clientHeight,
      scrollHeight: element.scrollHeight,
    }));
    expect(
      dimensions.scrollHeight,
      `connect view overflows by ${dimensions.scrollHeight - dimensions.clientHeight}px`,
    ).toBeLessThanOrEqual(dimensions.clientHeight);

    const [connectBox, chipsBox] = await Promise.all([
      page.locator(".connect-btn").boundingBox(),
      page.locator(".chip-row").boundingBox(),
    ]);
    expect(connectBox).not.toBeNull();
    expect(chipsBox).not.toBeNull();
    expect(chipsBox!.y - (connectBox!.y + connectBox!.height)).toBeGreaterThanOrEqual(14);
  });

  test("bottom nav reaches Settings", async ({ page }) => {
    await page.goto("/");
    await page.waitForLoadState("networkidle");
    await page.getByText("Settings", { exact: true }).click();
    await expect(page.getByTestId("settings-nav-tunnel")).toBeVisible({ timeout: 10_000 });
    await expect(page.getByTestId("settings-nav-about")).toBeVisible();
    await page.screenshot({ path: "e2e/results/settings-ui.png", fullPage: true });
  });

  test("switches Settings to French and remembers the choice", async ({ page }) => {
    await page.goto("/");
    await page.getByText("Settings", { exact: true }).click();
    await page.getByTestId("settings-nav-appearance").click();
    await page.getByRole("button", { name: "FR", exact: true }).click();

    await expect(page.getByRole("heading", { name: "Apparence" })).toBeVisible();
    await expect(page.getByText("Langue", { exact: true })).toBeVisible();
    await page.getByTestId("settings-back").click();
    await expect(page.getByRole("heading", { name: "Paramètres" })).toBeVisible();
    await page.getByTestId("settings-nav-about").click();
    await expect(page.getByText(/EKD Digital/)).toBeVisible();
    await expect(page.getByRole("button", { name: /ekddigital\.com/ })).toBeVisible();

    await page.reload();
    await page.getByText("Paramètres", { exact: true }).click();
    await expect(page.getByRole("heading", { name: "Paramètres" })).toBeVisible();
  });

  test("protocol picker prioritizes V2Ray, OpenVPN, then WireGuard", async ({ page }) => {
    await page.goto("/");
    await page.waitForLoadState("networkidle");
    await page.getByRole("button", { name: "Choose protocol" }).click();

    await expect(page.locator(".proto-name")).toHaveText([
      "V2Ray",
      "OpenVPN",
      "WireGuard",
      "WireGuard Plus",
      "IKEv2/IPSec",
      "OpenConnect",
      "SoftEther",
    ]);
  });

  test("subscription headline and profile align above centered details", async ({ page }) => {
    await page.setViewportSize({ width: 420, height: 720 });
    await page.addInitScript(() => {
      localStorage.setItem(
        "andvpn.profiles.v1",
        JSON.stringify({
          activeId: "layout-profile",
          profiles: [
            {
              version: 1,
              deviceId: "layout-profile",
              deviceName: "Work Laptop",
              ipAddress: "",
              activeProtocol: "WIREGUARD",
              protocols: [],
              servers: [],
              connection: {
                sessionEndpoint: "",
                heartbeatInterval: 60,
                clientType: "desktop",
              },
            },
          ],
        }),
      );
    });
    await page.goto("/");

    const card = page.locator(".sub-card");
    const headline = card.locator(".sub-card__headline");
    const profile = card.locator(".sub-card__profile");
    const detail = card.locator(".sub-card__detail");
    await expect(card).toBeVisible();
    await expect(profile).toHaveText("Work Laptop");
    const dimensions = await page.locator(".connect-view").evaluate((element) => ({
      clientHeight: element.clientHeight,
      scrollHeight: element.scrollHeight,
    }));
    expect(
      dimensions.scrollHeight,
      `connect view with profile overflows by ${dimensions.scrollHeight - dimensions.clientHeight}px`,
    ).toBeLessThanOrEqual(dimensions.clientHeight);

    const [cardBox, headlineBox, profileBox, detailBox] = await Promise.all([
      card.boundingBox(),
      headline.boundingBox(),
      profile.boundingBox(),
      detail.boundingBox(),
    ]);
    expect(cardBox).not.toBeNull();
    expect(headlineBox).not.toBeNull();
    expect(profileBox).not.toBeNull();
    expect(detailBox).not.toBeNull();
    expect(Math.abs(headlineBox!.y - profileBox!.y)).toBeLessThan(2);
    expect(detailBox!.y).toBeGreaterThan(headlineBox!.y);
    expect(Math.abs(detailBox!.x + detailBox!.width / 2 - (cardBox!.x + cardBox!.width / 2))).toBeLessThan(2);

    const [actionsBox, profilePillBox] = await Promise.all([
      page.locator(".quick-actions").boundingBox(),
      page.locator(".profile-pill").boundingBox(),
    ]);
    expect(actionsBox).not.toBeNull();
    expect(profilePillBox).not.toBeNull();
    expect(Math.abs(actionsBox!.width - profilePillBox!.width)).toBeLessThan(1);
  });

  test("profile removal is explicit and confirms its device-local scope", async ({ page }) => {
    await page.addInitScript(() => {
      localStorage.setItem(
        "andvpn.profiles.v1",
        JSON.stringify({
          activeId: "local-profile",
          profiles: [
            {
              version: 1,
              deviceId: "local-profile",
              deviceName: "Work Laptop",
              ipAddress: "",
              activeProtocol: "V2RAY",
              protocols: [],
              servers: [],
              connection: {
                sessionEndpoint: "",
                heartbeatInterval: 60,
                clientType: "desktop",
              },
            },
          ],
        }),
      );
    });
    await page.goto("/");
    await page.getByText("Profiles", { exact: true }).click();

    const removeButton = page.getByRole("button", {
      name: "Remove profile: Work Laptop",
    });
    await expect(removeButton).toBeVisible();
    await removeButton.click();

    const confirmation = page.getByRole("alertdialog", { name: "Remove profile?" });
    await expect(confirmation).toContainText("removed from this device");
    await expect(confirmation).toContainText(/import the \.andvpn file again/i);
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
