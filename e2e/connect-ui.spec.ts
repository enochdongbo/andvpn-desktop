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
});
