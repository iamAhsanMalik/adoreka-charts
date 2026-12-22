import { expect, test } from "@playwright/test";

test.describe("Click-to-Highlight, WorldMap Callouts & Scales/Export Lab", () => {
  test("clicking a chart highlights the bucket, pins tooltip, and clears on Escape", async ({
    page,
  }) => {
    await page.goto("/");
    const chart = page.locator('[data-chart][data-kind="stacked-area"]').first();
    const canvas = chart.locator("[data-chart-canvas]");
    await expect(canvas).toBeVisible();

    const box = await canvas.boundingBox();
    expect(box).not.toBeNull();
    if (box) {
      await page.mouse.click(box.x + box.width * 0.5, box.y + box.height * 0.5);
    }

    await expect(chart).toHaveAttribute("data-has-selection", "true");
    await expect(chart.locator("[data-chart-selection]")).toBeVisible();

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
    const map = page.locator("[data-world-map]").first();
    const brazil = map.locator('path[data-country="Brazil"]').first();
    await expect(brazil).toBeVisible();
    await brazil.click({ force: true });

    await expect(
      map.locator('[data-world-map-selection-callout="BR"]')
    ).toBeVisible();
    await expect(map.locator("[data-world-map-card]")).toBeVisible();
  });

  test("Scales & Export Lab renders log bar, time clipping, negative stack, and SVG/CSV", async ({
    page,
  }) => {
    const consoleErrors: string[] = [];
    page.on("console", (msg) => {
      if (msg.type() === "error") consoleErrors.push(msg.text());
    });

    await page.goto("/");
    await page.getByTestId("open-enterprise-lab").click();

    await expect(page.getByTestId("enterprise-toggle-log")).toBeVisible();
    await expect(page.locator("text=SLA 500").first()).toBeVisible();
    await expect(page.locator("text=Target Band").first()).toBeVisible();
    await expect(page.locator("clipPath").first()).toBeAttached();

    // Verify SVG and CSV live export outputs
    await expect(page.getByTestId("enterprise-export-output")).toContainText(
      '<svg xmlns="http://www.w3.org/2000/svg"'
    );
    await page.getByTestId("enterprise-export-csv").click();
    await expect(page.getByTestId("enterprise-export-output")).toContainText(
      "Category,Regional Revenue (MYR)"
    );

    expect(consoleErrors).toEqual([]);
  });
});
