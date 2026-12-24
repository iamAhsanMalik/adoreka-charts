import { expect, test } from "@playwright/test";

test.describe("Headless Chart Primitives", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/");
    const exploreBtn = page.getByRole("button", { name: /Explore All 16 Charts/i });
    await expect(exploreBtn).toBeVisible();
    await exploreBtn.click();
    await expect(page.locator("[data-chart]").first()).toBeVisible();
  });

  test("renders all 16 showcase charts with SVG Scene IR and peak callouts", async ({
    page,
  }) => {
    const charts = page.locator("[data-chart]");
    await expect(charts).toHaveCount(16);

    const areaChart = page.locator('[data-chart][data-kind="stacked-area"]');
    await expect(areaChart).toBeVisible();
    await expect(areaChart.locator("[data-chart-canvas]")).toBeVisible();
    await expect(areaChart.locator("[data-chart-callout]")).toBeVisible();

    await expect(page.locator('[data-chart][data-kind="candlestick"]')).toBeVisible();
    await expect(page.locator('[data-chart][data-kind="waterfall"]')).toBeVisible();
    await expect(page.locator('[data-chart][data-kind="radial-bar"]')).toBeVisible();
  });

  test("keyboard navigation activates tooltip with rank and Escape clears it", async ({
    page,
  }) => {
    const areaChart = page.locator('[data-chart][data-kind="stacked-area"]');
    const canvas = areaChart.locator("[data-chart-canvas]");

    await canvas.focus();
    await page.keyboard.press("ArrowRight");

    const tooltip = areaChart.locator('[data-chart-tooltip][data-active="true"]');
    await expect(tooltip).toBeVisible();
    const box = await tooltip.boundingBox();
    expect(box && box.width > 40 && box.height > 20).toBeTruthy();
    await expect(tooltip.locator("[data-tooltip-label]")).toContainText("Jan");
    await expect(tooltip.locator("[data-tooltip-rank]")).toBeVisible();

    await page.keyboard.press("End");
    await expect(tooltip.locator("[data-tooltip-label]")).toContainText("Jun");

    await page.keyboard.press("Home");
    await expect(tooltip.locator("[data-tooltip-label]")).toContainText("Jan");

    await page.keyboard.press("Escape");
    await expect(tooltip).toHaveCount(0);
  });

  test("legend buttons toggle aria-pressed and protect final visible series", async ({
    page,
  }) => {
    const areaChart = page.locator('[data-chart][data-kind="stacked-area"]');
    const firstLegendBtn = areaChart.locator("[data-chart-legend-item]").first();
    const secondLegendBtn = areaChart.locator("[data-chart-legend-item]").nth(1);

    await expect(firstLegendBtn).toHaveAttribute("aria-pressed", "true");
    await firstLegendBtn.click();
    await expect(firstLegendBtn).toHaveAttribute("aria-pressed", "false");
    await expect(firstLegendBtn).toHaveAttribute("data-hidden", "true");

    // Trying to hide the last remaining visible series is safely blocked
    await secondLegendBtn.click();
    await expect(secondLegendBtn).toHaveAttribute("aria-pressed", "true");

    await firstLegendBtn.click();
    await expect(firstLegendBtn).toHaveAttribute("aria-pressed", "true");
  });

  test("Show values, Peak callouts, and Light theme toggles update DOM reactively", async ({
    page,
  }) => {
    const valuesBtn = page.getByTestId("toggle-values");
    await expect(valuesBtn).toHaveAttribute("aria-pressed", "true");
    await valuesBtn.click();
    await expect(valuesBtn).toHaveAttribute("aria-pressed", "false");

    const calloutsBtn = page.getByTestId("toggle-callouts");
    await expect(calloutsBtn).toHaveAttribute("aria-pressed", "true");
    await calloutsBtn.click();
    await expect(calloutsBtn).toHaveAttribute("aria-pressed", "false");
    await expect(page.locator("[data-chart-callout]")).toHaveCount(0);

    const themeBtn = page.getByTestId("toggle-theme");
    await themeBtn.click();
    await expect(page.locator(".dx-app-shell")).toHaveAttribute("data-theme", "light");
  });

  test("has zero horizontal page overflow on narrow mobile viewport", async ({
    page,
  }) => {
    // Wait for same-origin async Dioxus Stylesheets to apply before measuring layout overflow
    await page.waitForFunction(() => {
      const sameOriginLinks = Array.from(
        document.querySelectorAll<HTMLLinkElement>('link[rel="stylesheet"]')
      ).filter((l) => {
        try {
          return new URL(l.href, location.href).origin === location.origin;
        } catch {
          return false;
        }
      });
      const wrap = document.querySelector(".dx-app-shell");
      const pager = document.querySelector(".dx-pager-card");
      return (
        sameOriginLinks.length > 0 &&
        sameOriginLinks.every((l) => Boolean(l.sheet)) &&
        wrap !== null &&
        getComputedStyle(wrap).backgroundColor === "rgb(9, 9, 11)" &&
        pager !== null &&
        getComputedStyle(pager).backgroundColor === "rgb(16, 16, 19)"
      );
    });

    await page.setViewportSize({ width: 390, height: 844 });
    await expect
      .poll(async () =>
        page.evaluate(
          () => document.documentElement.scrollWidth - window.innerWidth
        )
      )
      .toBeLessThanOrEqual(1);
  });
});
