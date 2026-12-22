import { expect, test } from "@playwright/test";

test.describe("Browser Performance & Interaction Stress", () => {
  test("measures desktop render, DOM complexity, and continuous pointer hover stability", async ({
    page,
    browserName,
  }) => {
    const consoleErrors: string[] = [];
    const pageErrors: string[] = [];
    page.on("console", (msg) => {
      if (msg.type() === "error") consoleErrors.push(msg.text());
    });
    page.on("pageerror", (err) => pageErrors.push(err.message));

    const navStart = Date.now();
    await page.goto("/");
    await expect(page.locator("[data-chart]").first()).toBeVisible();
    const firstChartMs = Date.now() - navStart;

    const metrics = await page.evaluate(() => {
      const svgs = document.querySelectorAll("[data-chart-canvas]").length;
      const svgNodes = document.querySelectorAll("[data-chart-canvas] *").length;
      const perfMem = (
        performance as unknown as {
          memory?: { usedJSHeapSize: number; totalJSHeapSize: number };
        }
      ).memory;
      return {
        chartCount: svgs,
        svgDomNodes: svgNodes,
        usedHeapMb: perfMem
          ? Number((perfMem.usedJSHeapSize / (1024 * 1024)).toFixed(2))
          : null,
      };
    });

    // Sweep pointer across the stacked-area chart (20 steps) and verify tooltip responsiveness
    const areaCanvas = page
      .locator('[data-chart][data-kind="stacked-area"] [data-chart-canvas]')
      .first();
    const box = await areaCanvas.boundingBox();
    expect(box).not.toBeNull();

    const hoverStart = Date.now();
    if (box) {
      for (let i = 0; i < 20; i++) {
        const x = box.x + box.width * (0.12 + (i / 19) * 0.76);
        const y = box.y + box.height * 0.45;
        await page.mouse.move(x, y);
      }
    }
    const hoverSweepMs = Date.now() - hoverStart;

    // Leave chart cleanly and verify zero errors
    await page.mouse.move(2, 2);
    expect(consoleErrors).toEqual([]);
    expect(pageErrors).toEqual([]);
    expect(metrics.chartCount).toBeGreaterThanOrEqual(15);
    expect(metrics.svgDomNodes).toBeGreaterThan(0);

    test.info().annotations.push({
      type: "perf-desktop",
      description: JSON.stringify({
        browser: browserName,
        firstChartMs,
        hoverSweep20StepsMs: hoverSweepMs,
        chartCount: metrics.chartCount,
        svgDomNodes: metrics.svgDomNodes,
        usedHeapMb: metrics.usedHeapMb ?? "unavailable",
      }),
    });
  });

  test("maintains responsive layout and interaction on mobile viewport", async ({
    page,
    browserName,
  }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    const start = Date.now();
    await page.goto("/");
    await expect(page.locator("[data-chart]").first()).toBeVisible();
    const mobileRenderMs = Date.now() - start;

    const areaChart = page.locator('[data-chart][data-kind="stacked-area"]').first();
    const canvas = areaChart.locator("[data-chart-canvas]");
    await canvas.focus();
    await page.keyboard.press("ArrowRight");
    await expect(
      areaChart.locator('[data-chart-tooltip][data-active="true"]')
    ).toBeVisible();

    test.info().annotations.push({
      type: "perf-mobile",
      description: JSON.stringify({
        browser: browserName,
        viewport: "390x844",
        mobileRenderMs,
      }),
    });
  });
});
