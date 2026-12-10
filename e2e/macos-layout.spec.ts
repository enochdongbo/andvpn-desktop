import { expect, test } from "@playwright/test";

test("macOS titlebar clearance does not indent page content", async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "userAgent", {
      configurable: true,
      get: () => "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0)",
    });
  });

  await page.goto("/");
  await page.waitForLoadState("networkidle");
  await expect(page.locator("html")).toHaveAttribute("data-platform", "macos");

  const paddingLeft = async (selector: string) =>
    page.locator(selector).evaluate((element) => getComputedStyle(element).paddingLeft);

  expect(await paddingLeft(".brand-row")).toBe("0px");
  expect(await paddingLeft(".tagline-row")).toBe("0px");

  await page.getByText("Profiles", { exact: true }).click();
  await expect(page.locator(".profiles-head")).toBeVisible();
  expect(await paddingLeft(".profiles-head")).toBe("0px");

  await page.getByText("Servers", { exact: true }).click();
  expect(await paddingLeft(".view > .section-title:first-child")).toBe("0px");

  await page.getByText("Settings", { exact: true }).click();
  await expect(page.locator(".settings-hub-head")).toBeVisible();
  expect(await paddingLeft(".settings-hub-head")).toBe("0px");
});
