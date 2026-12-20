import { test, expect } from "@playwright/test";
import { login } from "./login";
test("review actual Staff policy and manage a scoped membership", async ({
  page,
}) => {
  await login(page);
  await page.goto("/administration/users/1/access");
  await expect(page.getByText("CSV export · Allowed")).toBeVisible();
  await expect(
    page.getByText("CSV export · Export module disabled"),
  ).toBeVisible();
  await page.goto("/administration/organizations");
  await page.getByText("New organization", { exact: true }).click();
  await page.getByLabel("Organization name").fill("Briar Workshop");
  await page.getByRole("button", { name: "Create organization" }).click();
  await expect(
    page.getByRole("link", { name: /Briar Workshop/ }),
  ).toBeVisible();
  await page.goto("/administration/users/3/access");
  await page
    .getByLabel("Organization", { exact: true })
    .selectOption({ label: "Briar Workshop" });
  await page.getByRole("button", { name: "Add membership" }).click();
  await page
    .locator(".member summary")
    .filter({ hasText: "Maya Chen" })
    .click();
  await page.getByLabel("enter staff").check();
  await page.getByLabel(/Stock counter/).check();
  await page.getByRole("button", { name: "Save membership" }).click();
  await expect(page.getByRole("status")).toContainText("Changes saved");
  await page.goto("/administration/users/3/access");
  const review = page.locator(".review").filter({ hasText: "Briar Workshop" });
  await expect(review).toContainText("Staff directory · Can enter");
  await expect(review).toContainText("Scoped roles · Stock counter");
  await page.goto("/administration/activity");
  await page.getByLabel("Search activity").fill("Maya Chen");
  await page.locator(".member summary").first().click();
  await expect(page.getByText(/enter staff/)).toBeVisible();
  await page.setViewportSize({ width: 360, height: 740 });
  for (const url of [
    "activity",
    "organizations",
    "organizations/1/view",
    "security",
    "authentication",
    "troubleshooting",
    "troubleshooting?tab=jobs",
    "delivery",
    "users/1/access",
  ]) {
    await page.goto("/administration/" + url);
    await page.locator("main h1").waitFor();
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
      url,
    ).toBeLessThanOrEqual(360);
  }
});
test("sign out other browsers and keep this session", async ({
  page,
  browser,
}) => {
  const other = await browser.newPage();
  try {
    await login(other);
    await login(page);
    await page.goto("/administration/security");
    await expect(page.getByText("This browser")).toBeVisible();
    await page.getByRole("button", { name: "Sign out other sessions" }).click();
    await expect(page.getByRole("status")).toContainText("Changes saved");
    await expect(page.getByText("Other session", { exact: true })).toHaveCount(
      0,
    );
    await other.goto("/administration/home");
    await expect(other.getByRole("heading", { name: "Sign in" })).toBeVisible();
  } finally {
    await other.close();
  }
});
test("invite, delegate one organization and revoke", async ({
  page,
  browser,
}) => {
  await login(page);
  await page.goto("/administration/users/create");
  await page.getByLabel("Name", { exact: true }).fill("Quinn West");
  await page.getByLabel("Email", { exact: true }).fill("quinn@example.test");
  await page.getByLabel("Invite by email").check();
  await page.getByRole("button", { name: "Create", exact: true }).click();
  await expect(page.getByRole("status")).toContainText("Changes saved");
  await page.goto("/administration/users/4/access");
  page.on("dialog", (dialog) => dialog.accept());
  const change = async () => {
    await page
      .getByText("Administrative responsibilities", { exact: true })
      .click();
    await page.getByRole("checkbox", { name: "Harbor Works" }).click();
    await page.getByRole("button", { name: "Save responsibilities" }).click();
    await expect(page.getByRole("status")).toContainText("Changes saved");
  };
  await change();
  const manager = await browser.newPage();
  try {
    await manager.goto("/administration/login");
    await manager.getByLabel("Email address").fill("rafael@northline.test");
    await manager
      .getByLabel("Password", { exact: true })
      .fill(process.env.DEMO_PASSWORD!);
    await manager.getByRole("button", { name: "Sign in" }).click();
    await expect(manager.getByRole("navigation").getByRole("link")).toHaveText([
      "Home",
      "Organizations",
    ]);
    await manager
      .getByRole("link", { name: "Organizations", exact: true })
      .click();
    await expect(manager.getByText("Summit Studios")).toHaveCount(0);
    await manager.getByRole("link", { name: /Harbor Works/ }).click();
    await manager.locator(".member summary").filter({ hasText: "Sam" }).click();
    await manager.getByLabel("Active membership").last().uncheck();
    await manager.getByRole("button", { name: "Save membership" }).click();
    await expect(manager.getByText(/Sam.*Suspended/)).toBeVisible();
    for (const path of [
      "users",
      "organizations/2/view",
      "activity",
      "applications",
    ])
      expect(
        (await manager.request.get("/administration/" + path)).status(),
        path,
      ).toBe(403);
    await page.reload();
    await change();
    await manager.goto("/administration/home");
    await expect(
      manager.getByRole("heading", { name: "Sign in" }),
    ).toBeVisible();
  } finally {
    await manager.close();
  }
});
