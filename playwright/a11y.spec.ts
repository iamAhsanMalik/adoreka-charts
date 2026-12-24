import AxeBuilder from "@axe-core/playwright";
import { expect, test } from "@playwright/test";

test.describe("WCAG 2.1 AA Accessibility (Axe-core)", () => {
  test("preview showcase has zero critical or serious accessibility violations", async ({
    page,
  }) => {
    await page.goto("/");
    await expect(page.locator(".kit-landing-hero")).toBeVisible();
    await page.getByRole("button", { name: /Explore All 15 Charts/i }).click();
    await expect(page.locator("[data-chart]").first()).toBeVisible();
    await expect(page.locator("[data-world-map]")).toBeVisible();

    // Wait for all same-origin async Dioxus Stylesheets (preview.css + dx-docs-kit) to apply before Axe checks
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
      if (sameOriginLinks.length === 0 || !sameOriginLinks.every((l) => Boolean(l.sheet))) {
        return false;
      }
      const wrap = document.querySelector(".dx-app-shell");
      const heading = document.querySelector(".dx-docs-sidebar-heading");
      const pager = document.querySelector(".dx-pager-card");
      return (
        wrap !== null &&
        getComputedStyle(wrap).backgroundColor === "rgb(9, 9, 11)" &&
        heading !== null &&
        getComputedStyle(heading).color === "rgb(161, 161, 170)" &&
        pager !== null &&
        getComputedStyle(pager).backgroundColor === "rgb(16, 16, 19)"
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

    // Also audit Light theme contrast and interactive semantics
    await page.getByTestId("toggle-theme").click();
    await expect(page.locator(".dx-app-shell")).toHaveAttribute("data-theme", "light");
    // Wait for 140ms dx-docs-kit theme color transitions to settle before Axe samples contrast
    await page.evaluate(() =>
      Promise.all(document.getAnimations().map((anim) => anim.finished.catch(() => {})))
    );
    await page.waitForTimeout(200);
    const lightResults = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
      .analyze();
    const lightBlocking = lightResults.violations.filter(
      (v) => v.impact === "critical" || v.impact === "serious"
    );
    expect(
      lightBlocking,
      JSON.stringify(lightBlocking, null, 2)
    ).toEqual([]);
  });
});
