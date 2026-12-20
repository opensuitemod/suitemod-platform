import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { login } from "./login";

test("check rendered administration and guidance for accessibility regressions", async ({
  page,
}) => {
  test.setTimeout(90000);
  await login(page);
  for (const path of [
    "home",
    "users",
    "users/create",
    "users/3/access",
    "users/3/view",
    "organizations",
    "organizations/1/view",
    "activity",
    "profile",
    "security",
    "authentication",
    "troubleshooting",
    "troubleshooting?tab=jobs",
    "delivery",
    "roles/4/view",
    "roles",
    "applications",
    "appearance",
    "staff",
    "help",
    "dark-users",
  ]) {
    if (path === "dark-users")
      await page.evaluate(() =>
        localStorage.setItem("suitemod.preview", "#000000"),
      );
    if (path === "users")
      await page.evaluate(() =>
        localStorage.setItem("suitemod.preview", "#ffffff"),
      );
    await page.goto(
      path === "staff"
        ? "/staff/2"
        : "/administration/" + (path === "dark-users" ? "users" : path),
    );
    if (path.endsWith("users") || path === "roles")
      await page.locator("tbody tr a").first().waitFor();
    await page.locator("main h1").waitFor();
    if (path === "users/create") {
      await page.getByRole("button", { name: "Page help" }).click();
      await page.getByText("Set up a user profile").waitFor();
    }
    if (path === "dark-users")
      await page
        .getByRole("button", { name: "More actions for Maya Chen" })
        .click();
    if (path === "applications")
      await page
        .getByRole("button", { name: "Inventory", exact: true })
        .click();
    if (path === "help") {
      // Interpolating both colors can make the label disappear mid-switch.
      await expect(
        page.getByRole("button", { name: /Go to page/ }),
      ).not.toHaveCSS(
        "transition-property",
        /(?:^|, )(?:all|color|background-color)(?:,|$)/,
      );
      await page.getByLabel("Use dark theme").click();
      await expect(page.getByLabel("Use light theme")).toBeVisible();
    }
    const results = await new AxeBuilder({ page })
      .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
      .analyze();
    expect
      .soft(
        results.violations.map((v) => [
          v.id,
          v.nodes.length,
          v.nodes[0].target,
          v.nodes[0].failureSummary,
        ]),
        path,
      )
      .toEqual([]);
  }
});
