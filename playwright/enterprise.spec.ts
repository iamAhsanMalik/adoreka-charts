import { expect, test } from "@playwright/test";

test.describe("Click-to-Highlight, WorldMap Callouts & Scales/Export Lab", () => {
  test("clicking a chart highlights marks, keeps axis labels at full contrast, pins tooltip, and clears on Escape", async ({
    page,
  }) => {
    await page.goto("/");
    await page.getByRole("button", { name: /Explore All 16 Charts/i }).click();
    const chart = page.locator('[data-chart][data-kind="stacked-area"]').first();
    const canvas = chart.locator("[data-chart-canvas]");
    await canvas.scrollIntoViewIfNeeded();
    await expect(canvas).toBeVisible();

    await canvas.click();

    await expect(chart).toHaveAttribute("data-has-selection", "true");
    await expect(chart.locator("[data-chart-selection]")).toBeVisible();

    // Axis labels must stay at full opacity (WCAG contrast) while data marks dim
    const labelOpacity = await chart
      .locator('text[data-part="label"]')
      .first()
      .getAttribute("opacity");
    expect(labelOpacity).toBe("1");
    const markOpacity = await chart
      .locator('path[data-part="mark"]')
      .first()
      .getAttribute("opacity");
    expect(markOpacity).toBe("0.52");

    // Move pointer away; tooltip must remain sticky on selected bucket
    await page.mouse.move(4, 4);
    await expect(
      chart.locator('[data-chart-tooltip][data-selected="true"][data-active="true"]')
    ).toBeVisible();

    // Escape clears selection
    await canvas.focus();
    await page.keyboard.press("Escape");
    await expect(chart).toHaveAttribute("data-has-selection", "false");
    await expect(chart.locator("[data-chart-selection]")).toHaveCount(0);
  });

  test("clicking a country on WorldMap displays a pin-style selection callout", async ({
    page,
  }) => {
    await page.goto("/");
    await page.getByRole("button", { name: /Explore All 16 Charts/i }).click();
    const map = page.locator("[data-world-map]").first();
    const brazil = map.locator('path[data-country="Brazil"]').first();
    await expect(brazil).toBeVisible();
    await brazil.click({ force: true });

    await expect(
      map.locator('[data-world-map-selection] path[data-country="Brazil"][data-selected="true"]')
    ).toBeVisible();
    await expect(
      map.locator('[data-world-map-selection-callout="BR"]')
    ).toBeVisible();
  });

  test("Scales & Export Lab verifies dual Y-axis, touch-safe brush zoom, and readable light/dark PNG export", async ({
    page,
  }) => {
    const consoleErrors: string[] = [];
    page.on("console", (msg) => {
      if (msg.type() === "error") consoleErrors.push(msg.text());
    });

    await page.goto("/");
    await page.getByRole("button", { name: /Explore All 16 Charts/i }).click();
    await page.getByTestId("open-enterprise-lab").click();

    await expect(page.getByTestId("enterprise-toggle-log")).toBeVisible();
    await page.getByTestId("enterprise-toggle-log").click();
    await page.getByTestId("enterprise-toggle-log").click();
    await expect(page.locator("text=SLA 500").first()).toBeVisible();
    await expect(page.locator("text=Target Band").first()).toBeVisible();
    await expect(page.locator("clipPath").first()).toBeAttached();

    // Verify dual Y-axis right labels (%), mobile touch-action:none, & drag-to-zoom brush
    const dualChart = page.locator("#ent-dual-brush [data-chart]").first();
    const dualCanvas = dualChart.locator("[data-chart-canvas]");
    await dualCanvas.scrollIntoViewIfNeeded();
    await expect(dualCanvas.locator('text[text-anchor="start"]').first()).toBeVisible();
    const touchAction = await dualCanvas.evaluate(
      (el) => window.getComputedStyle(el).touchAction
    );
    expect(touchAction).toBe("none");

    const box = await dualCanvas.boundingBox();
    expect(box).not.toBeNull();
    if (box) {
      await page.mouse.move(box.x + box.width * 0.25, box.y + box.height * 0.5);
      await page.mouse.down();
      await page.mouse.move(box.x + box.width * 0.72, box.y + box.height * 0.5, {
        steps: 6,
      });
      await page.mouse.up();
    }
    await expect(dualChart).toHaveAttribute("data-zoomed", "true");
    await page.getByTestId("dual-brush-reset").click();
    await expect(dualChart).toHaveAttribute("data-zoomed", "false");

    // Verify SVG, CSV, and HiDPI PNG export on dark theme
    await expect(page.getByTestId("enterprise-export-output")).toContainText(
      '<svg xmlns="http://www.w3.org/2000/svg"'
    );
    await expect(async () => {
      const btn = page.getByTestId("enterprise-export-csv");
      await btn.scrollIntoViewIfNeeded();
      await btn.click();
      await expect(page.getByTestId("enterprise-export-output")).toContainText(
        "Category,Regional Revenue (MYR)",
        { timeout: 3000 }
      );
    }).toPass({ timeout: 15000 });
    await page.getByTestId("enterprise-export-png").click();
    const pngImg = page.getByTestId("enterprise-png-preview");
    await expect(pngImg).toBeVisible();
    await expect(pngImg).toHaveAttribute("src", /^data:image\/png;base64,/);

    // Capture previous dark PNG src so we wait for the async light PNG re-render (avoids WebKit race)
    const darkPngSrc = (await pngImg.getAttribute("src")) ?? "";

    // Switch to light theme without --dx-chart-surface and verify PNG picks a bright background
    await page.evaluate(() => {
      document.documentElement.setAttribute("data-theme", "light");
      document.documentElement.style.setProperty("--dx-chart-surface", "");
      document.documentElement.style.color = "rgb(15, 23, 42)";
      document.documentElement.style.backgroundColor = "transparent";
      document.querySelectorAll<HTMLElement>("[data-chart], [data-theme], body").forEach((el) => {
        el.style.setProperty("--dx-chart-surface", "");
        el.style.backgroundColor = "transparent";
        el.style.color = "rgb(15, 23, 42)";
      });
    });
    const exportPngBtn = page.getByTestId("enterprise-export-png");
    await exportPngBtn.scrollIntoViewIfNeeded();
    await exportPngBtn.click();
    await expect(pngImg).not.toHaveAttribute("src", darkPngSrc);
    const cornerLuma = await pngImg.evaluate(async (img: HTMLImageElement) => {
      if (!img.complete || img.naturalWidth === 0) {
        await new Promise((resolve) => {
          img.onload = resolve;
        });
      }
      if (typeof img.decode === "function") {
        await img.decode().catch(() => {});
      }
      const c = document.createElement("canvas");
      c.width = img.naturalWidth;
      c.height = img.naturalHeight;
      const ctx = c.getContext("2d");
      if (!ctx || c.width === 0) return -1;
      ctx.drawImage(img, 0, 0);
      const px = ctx.getImageData(2, 2, 1, 1).data;
      return 0.2126 * px[0] + 0.7152 * px[1] + 0.0722 * px[2];
    });
    expect(cornerLuma).toBeGreaterThan(200);

    expect(consoleErrors).toEqual([]);
  });
});
