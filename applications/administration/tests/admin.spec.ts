import { test, expect } from "@playwright/test";
import { login } from "./login";
test("original sidebar and direct access URLs, role sources, persistence", async ({
  page,
}) => {
  await login(page);
  const nav = page.getByRole("navigation");
  await expect(nav.getByRole("link")).toHaveText([
    "Home",
    "Users",
    "Organizations",
    "Roles & permissions",
    "Applications",
    "Appearance",
    "Authentication",
    "Troubleshooting",
    "Activity history",
  ]);
  await nav.getByText("Users").click();
  await expect(page).toHaveURL(/administration\/users$/);
  await page.getByRole("searchbox").fill("maya");
  await page.getByRole("link", { name: "Review access" }).click();
  await expect(page).toHaveURL(/\/users\/3\/access$/);
  await expect(page.getByText(/view unit costs/).first()).toBeVisible();
  await page.getByLabel("Receiving clerk").uncheck();
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(page.getByRole("status")).toContainText("Changes saved");
  await expect(page.getByLabel("Receiving clerk")).not.toBeChecked();
  await expect(page.getByText(/view unit costs/).first()).toBeVisible();
  await expect(page.getByText(/Updated roles and direct/)).toBeVisible();
  await page.getByLabel("Receiving clerk").check();
  await expect(page.getByText("Changes saved")).toHaveCount(0);
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(page.getByRole("status")).toBeVisible();
  await expect(page.getByText(/Updated roles and direct/)).toHaveCount(2);
  await page
    .getByRole("navigation")
    .getByRole("link", { name: "Home" })
    .click();
  await page.getByRole("link", { name: "Maya Chen" }).first().click();
  await expect(page).toHaveURL(/users\/3\/access$/);
});
test("create and edit a user and role, then assign a permission", async ({
  page,
}) => {
  await login(page);
  await page.goto("/administration/users/create");
  await page.getByLabel("Name", { exact: true }).fill("Taylor Rios");
  await page.getByLabel("Email", { exact: true }).fill("taylor@example.test");
  await page.getByLabel("Password").fill("Disposable-demo-password-882");
  await page.getByRole("button", { name: "Create" }).click();
  await expect(page.getByRole("status")).toBeVisible();
  await page.getByRole("searchbox").fill("taylor");
  await page.getByRole("link", { name: "Edit Taylor Rios" }).click();
  await page.getByLabel("Name", { exact: true }).fill("Taylor Rivera");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(page.getByRole("status")).toBeVisible();
  await page.getByRole("searchbox").fill("Rivera");
  await expect(page.getByText("Taylor Rivera")).toBeVisible();
  await page.goto("/administration/roles/create");
  await page.getByLabel("Name", { exact: true }).fill("Inventory assistant");
  await page.getByRole("button", { name: "Create" }).click();
  const row = page.getByRole("row").filter({ hasText: "Inventory assistant" });
  await row.getByRole("link", { name: "Permissions" }).click();
  await page.getByLabel("view stock").check();
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(page.getByRole("status")).toBeVisible();
  await expect(page.getByLabel("view stock")).toBeChecked();
});
test("applications enforce dependencies and appearance preview survives navigation", async ({
  page,
}) => {
  await login(page);
  await page.goto("/administration/applications");
  await page.getByRole("button", { name: "Inventory", exact: true }).click();
  await page.getByRole("switch", { name: "Stock counts" }).uncheck();
  await expect(
    page.getByRole("switch", { name: "Count approvals" }),
  ).toBeDisabled();
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(page.getByRole("status")).toBeVisible();
  await page.getByRole("button", { name: "Inventory", exact: true }).click();
  await expect(
    page.getByRole("switch", { name: "Stock counts" }),
  ).not.toBeChecked();
  await page.getByText("Appearance", { exact: true }).click();
  await page.getByLabel("Preview #047857").click();
  await page.getByRole("link", { name: "Roles & permissions" }).click();
  await expect(page.locator("html")).toHaveAttribute("style", /#047857/);
  await page.setViewportSize({ width: 375, height: 812 });
  await page.getByRole("button", { name: "Menu" }).click();
  await page.getByRole("link", { name: "Appearance" }).click();
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(page.getByRole("status")).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("style", /#047857/);
  await page.locator("summary").filter({ hasText: "Account" }).click();
  await page.getByRole("button", { name: "Sign out" }).click();
  await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
});
