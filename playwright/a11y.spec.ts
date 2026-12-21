import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

test.describe("WCAG 2.1 AA Accessibility (Axe-core)", () => {
  test("preview showcase has zero critical or serious accessibility violations", async ({
    page,
  }) => {
    await page.goto("/");
    await expect(page.locator("[data-chart]").first()).toBeVisible();
    await expect(page.locator("[data-world-map]")).toBeVisible();

    const results = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
      .analyze();

    const blockingViolations = results.violations.filter(
      (v) => v.impact === "critical" || v.impact === "serious"
    );

    expect(
      blockingViolations,
      JSON.stringify(blockingViolations, null, 2)
    ).toEqual([]);
  });
});
