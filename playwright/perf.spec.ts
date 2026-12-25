import { expect, test } from "@playwright/test";

test.describe("Browser Smoke & Regression Guardrails", () => {
  test("verifies hover overlay isolation, rAF frame times, and DOM complexity on desktop", async ({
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
    await page.getByRole("button", { name: /Explore All 16 Charts/i }).click();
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

    await page.evaluate(() => {
      const sceneEl = document.querySelector(
        '[data-chart][data-kind="stacked-area"] [data-chart-scene]'
      );
      if (sceneEl) {
        (window as unknown as { __sceneRef?: Element }).__sceneRef = sceneEl;
      }
      const frames: number[] = [];
      let last = performance.now();
      let active = true;
      (window as unknown as { __stopRaf?: () => number[] }).__stopRaf = () => {
        active = false;
        return frames;
      };
      const tick = (now: number) => {
        frames.push(now - last);
        last = now;
        if (active) requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    });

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

    const rafStats = await page.evaluate(() => {
      const sceneEl = document.querySelector(
        '[data-chart][data-kind="stacked-area"] [data-chart-scene]'
      );
      const sameSceneNode =
        sceneEl !== null &&
        sceneEl === (window as unknown as { __sceneRef?: Element }).__sceneRef;
      const frames =
        (window as unknown as { __stopRaf?: () => number[] }).__stopRaf?.() ??
        [];
      const sorted = [...frames].sort((a, b) => a - b);
      const p95 =
        sorted.length > 0
          ? Number(
              sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * 0.95))].toFixed(2)
            )
          : null;
      return { sameSceneNode, sampleCount: frames.length, p95FrameMs: p95 };
    });

    await page.mouse.move(2, 2);
    expect(consoleErrors).toEqual([]);
    expect(pageErrors).toEqual([]);
    expect(rafStats.sameSceneNode).toBe(true);
    expect(metrics.chartCount).toBeGreaterThanOrEqual(16);
    expect(metrics.svgDomNodes).toBeGreaterThan(0);
    // Flake-resistant ceiling guardrails (fail only on severe regressions)
    expect(firstChartMs).toBeLessThan(15_000);
    expect(hoverSweepMs).toBeLessThan(10_000);
    if (rafStats.p95FrameMs !== null) {
      expect(rafStats.p95FrameMs).toBeLessThan(250);
    }

    test.info().annotations.push({
      type: "perf-desktop",
      description: JSON.stringify({
        browser: browserName,
        firstChartMs,
        hoverSweep20StepsMs: hoverSweepMs,
        p95FrameMs: rafStats.p95FrameMs ?? "unavailable",
        chartCount: metrics.chartCount,
        svgDomNodes: metrics.svgDomNodes,
        usedHeapMb: metrics.usedHeapMb ?? "unavailable",
      }),
    });
  });

  test("runs Perf Lab scenarios (SVG + Canvas2D theme redraw, 100K LTTB, 10-chart dashboard, live stream, remount, JSON/CSV)", async ({
    page,
  }) => {
    const consoleErrors: string[] = [];
    const pageErrors: string[] = [];
    page.on("console", (msg) => {
      if (msg.type() === "error") consoleErrors.push(msg.text());
    });
    page.on("pageerror", (err) => pageErrors.push(err.message));

    await page.goto("/");
    await page.getByRole("button", { name: /Explore All 16 Charts/i }).click();
    await expect(page.getByTestId("open-perf-lab")).toBeVisible();
    await page.getByTestId("open-perf-lab").click();
    await expect(page.getByTestId("perf-run")).toBeVisible();

    // Scenario A: 1K points (SVG)
    await page.getByTestId("perf-run").click();
    await expect(page.getByTestId("perf-results-table")).toBeVisible();

    // Scenario B: Explicit HTML5 Canvas2D renderer + dark/light theme redraw pixel verification
    await page.getByTestId("perf-renderer-canvas").click();
    await page.getByTestId("perf-run").click();
    const canvasEl = page.locator(
      '[data-perf-stage] canvas[data-chart-canvas][data-renderer="canvas"]'
    );
    await expect(canvasEl).toBeVisible();

    const beforeDataUrl = await canvasEl.evaluate((el) =>
      (el as HTMLCanvasElement).toDataURL()
    );
    expect(beforeDataUrl.length).toBeGreaterThan(1000);

    await page.evaluate(() => {
      const root = document.documentElement;
      const cur = root.getAttribute("data-theme");
      root.setAttribute("data-theme", cur === "light" ? "dark" : "light");
      root.style.color = cur === "light" ? "#f8fafc" : "#0f172a";
    });
    await page.waitForTimeout(100);
    const afterDataUrl = await canvasEl.evaluate((el) =>
      (el as HTMLCanvasElement).toDataURL()
    );
    expect(afterDataUrl).not.toBe(beforeDataUrl);

    // Restore original theme attribute
    await page.evaluate(() => {
      const root = document.documentElement;
      const cur = root.getAttribute("data-theme");
      root.setAttribute("data-theme", cur === "light" ? "dark" : "light");
      root.style.color = "";
    });

    // Verify explicit Canvas2D keeps DOM nodes tiny (1 <canvas> + minimal overlay)
    const canvasStageNodes = await page
      .locator("[data-perf-stage] [data-chart-canvas] *")
      .count();
    expect(canvasStageNodes).toBe(0);

    await canvasEl.focus();
    await page.keyboard.press("ArrowRight");
    await expect(
      page.locator('[data-perf-stage] [data-chart-tooltip][data-active="true"]')
    ).toBeVisible();

    // Scenario C + E: 100K points (LTTB 200) + 10 simultaneous charts
    await page.getByTestId("perf-renderer-auto").click();
    await page.getByTestId("perf-size-100000").click();
    await page.getByTestId("perf-charts-10").click();
    await page.getByTestId("perf-run").click();
    await expect(page.locator("[data-perf-stage] [data-chart]")).toHaveCount(10);

    // Verify JSON and CSV export outputs contain real recorded runs
    await expect(page.getByTestId("perf-export-output")).toContainText(
      '"input_points": 100000'
    );
    await expect(async () => {
      const csvTab = page.getByTestId("export-csv-tab");
      await csvTab.scrollIntoViewIfNeeded();
      await csvTab.click();
      await expect(page.getByTestId("perf-export-output")).toContainText(
        "run_id,chart_kind,renderer,input_points",
        { timeout: 3000 }
      );
    }).toPass({ timeout: 15000 });

    // Scenario F: Live streaming start/stop cleanly
    await page.getByTestId("perf-charts-1").click();
    await page.getByTestId("perf-size-1000").click();
    await page.getByTestId("perf-stream").click();
    await expect(page.getByTestId("perf-stream")).toHaveAttribute(
      "aria-pressed",
      "true"
    );
    await page.waitForTimeout(300);
    await page.getByTestId("perf-stream").click();
    await expect(page.getByTestId("perf-stream")).toHaveAttribute(
      "aria-pressed",
      "false"
    );

    // Scenario H: remount stability
    await page.getByTestId("perf-remount").click();
    await expect(page.locator("[data-perf-stage] [data-chart]")).toHaveCount(1);

    expect(consoleErrors).toEqual([]);
    expect(pageErrors).toEqual([]);
  });

  test("maintains responsive layout and interaction under 4x CPU-throttled mobile viewport", async ({
    page,
    browserName,
  }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    let throttled = false;
    if (browserName === "chromium") {
      const cdp = await page.context().newCDPSession(page);
      await cdp.send("Emulation.setCPUThrottlingRate", { rate: 4 });
      throttled = true;
    }

    const start = Date.now();
    await page.goto("/");
    await page.getByRole("button", { name: /Explore All 16 Charts/i }).click();
    await expect(page.locator("[data-chart]").first()).toBeVisible();
    const mobileRenderMs = Date.now() - start;

    const areaChart = page
      .locator('[data-chart][data-kind="stacked-area"]')
      .first();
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
        cpuThrottleRate: throttled ? 4 : 1,
        mobileRenderMs,
      }),
    });
  });
});
