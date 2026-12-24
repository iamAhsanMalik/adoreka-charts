import { expect, test } from "@playwright/test";

test.describe("WorldMap Headless Primitives (177 Natural Earth Countries)", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/");
    await page.getByRole("button", { name: /Explore All 16 Charts/i }).click();
    await expect(page.locator("[data-world-map]")).toBeVisible();
  });

  test("renders 177 Natural Earth countries, isolates selection overlay on click, and pins MY, PK, IN, US", async ({
    page,
  }) => {
    const map = page.locator("[data-world-map]");
    await expect(map.locator("[data-world-map-canvas]")).toBeVisible();

    const countryPaths = map.locator('[data-world-map-land] path[data-part="country"]');
    await expect(countryPaths.first()).toBeVisible();
    const count = await countryPaths.count();
    expect(count).toBeGreaterThanOrEqual(170);

    await expect(
      map.locator('[data-world-map-land] path[data-country="Malaysia"]')
    ).toBeVisible();

    // Tag base land group to prove clicking a country never replaces the 177-country layer
    await page.evaluate(() => {
      const land = document.querySelector("[data-world-map-land]");
      if (land) {
        (window as unknown as { __landRef?: Element }).__landRef = land;
      }
    });

    // Click single-ring mainland Brazil and verify isolated 1-path selection overlay
    const brazil = map.locator('[data-world-map-land] path[data-country="Brazil"]');
    await expect(brazil).toBeVisible();
    await brazil.click();
    await expect(
      map.locator('[data-world-map-selection] path[data-country="Brazil"][data-selected="true"]')
    ).toBeVisible();

    const sameLandNode = await page.evaluate(() => {
      const land = document.querySelector("[data-world-map-land]");
      return land !== null && land === (window as unknown as { __landRef?: Element }).__landRef;
    });
    expect(sameLandNode).toBe(true);

    for (const code of ["MY", "PK", "IN", "US"]) {
      await expect(map.locator(`[data-world-map-callout="${code}"]`)).toBeVisible();
    }
  });

  test("clearing pinned countries removes all map callout arrows", async ({
    page,
  }) => {
    const map = page.locator("[data-world-map]");
    const pinToggle = page.getByTestId("toggle-pinned-countries");

    await expect(pinToggle).toHaveAttribute("aria-pressed", "true");
    await pinToggle.click();
    await expect(pinToggle).toHaveAttribute("aria-pressed", "false");
    await expect(map.locator("[data-world-map-callout]")).toHaveCount(0);

    await pinToggle.click();
    await expect(map.locator("[data-world-map-callout]")).toHaveCount(4);
  });

  test("toggles hover tooltip, keyboard inspection, and 3D Globe hemisphere culling", async ({
    page,
  }) => {
    const map = page.locator("[data-world-map]");
    const canvas = map.locator("[data-world-map-canvas]");

    // Keyboard navigation activates WorldMap tooltip
    await canvas.focus();
    await page.keyboard.press("ArrowRight");
    await expect(map.locator('[data-world-map-tooltip][data-active="true"]')).toBeVisible();

    // Turning hover tooltip off hides the tooltip
    const hoverBtn = page.getByTestId("toggle-map-hover");
    await hoverBtn.click();
    await expect(map).toHaveAttribute("data-hover-enabled", "false");
    await expect(map.locator('[data-world-map-tooltip][data-active="true"]')).toHaveCount(0);

    // Switching to 3D Globe renders ocean circle, shows MY/PK/IN, and culls back-facing US
    const projBtn = page.getByTestId("toggle-projection");
    await projBtn.click();
    await expect(map.locator("[data-world-map-canvas] circle").first()).toBeVisible();
    await expect(map.locator('[data-world-map-callout="MY"]')).toBeVisible();
    await expect(map.locator('[data-world-map-callout="US"]')).toHaveCount(0);

    // Switching back to Flat restores all 4 callouts
    await projBtn.click();
    await expect(map.locator("[data-world-map-callout]")).toHaveCount(4);
  });
});
