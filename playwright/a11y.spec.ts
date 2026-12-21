import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

test.describe("WCAG 2.1 AA Accessibility (Axe-core)", () => {
  test("preview showcase has zero critical or serious accessibility violations", async ({
    page,
  }) => {
    await page.goto("/");
    await expect(page.locator("[data-chart]").first()).toBeVisible();
    await expect(page.locator("[data-world-map]")).toBeVisible();

    // Wait for all async Dioxus Stylesheets (preview.css + dx-docs-kit) to finish loading before Axe contrast checks
    await page.waitForFunction(() => {
      const links = Array.from(
        document.querySelectorAll<HTMLLinkElement>('link[rel="stylesheet"]')
      );
      if (links.length === 0 || !links.every((l) => Boolean(l.sheet))) {
        return false;
      }
      const wrap = document.querySelector(".dx-app-shell");
      const heading = document.querySelector(".dx-docs-sidebar-heading");
      return (
        wrap !== null &&
        getComputedStyle(wrap).backgroundColor === "rgb(9, 9, 11)" &&
        heading !== null &&
        getComputedStyle(heading).color === "rgb(161, 161, 170)"
      );
    });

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
