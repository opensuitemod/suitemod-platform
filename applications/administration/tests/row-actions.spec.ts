import { test, expect, type Page } from "@playwright/test";
import { login } from "./login";

function more(page: Page, name: string) {
  return page.getByRole("button", {
    name: "More actions for " + name,
    exact: true,
  });
}

async function confirmAction(
  page: Page,
  action: string,
  name: string,
  accept: boolean,
) {
  const next = page.waitForEvent("dialog");
  const clicked = page.getByRole("menuitem", { name: action }).click();
  const dialog = await next;
  if (accept) await dialog.accept();
  else await dialog.dismiss();
  await clicked;
  expect(dialog.type()).toBe("confirm");
  expect(dialog.message()).toContain(name);
}

test.beforeEach(async ({ page }) => {
  await login(page);
});

test("names open details, pencils edit and protected rows hide unsafe actions", async ({
  page,
}) => {
  await page.goto("/administration/users");
  const edit = page.getByRole("link", { name: "Edit Maya Chen" });
  await edit.hover();
  await expect(page.getByRole("tooltip")).toHaveText("Edit");
  await expect(
    page.getByRole("link", { name: "Edit Avery Morgan" }),
  ).toHaveCount(0);
  const protectedMenu = more(page, "Avery Morgan");
  await protectedMenu.focus();
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("menuitem", { name: "Copy email" }),
  ).toBeFocused();
  await expect(
    page.getByRole("menuitem", { name: "Deactivate account" }),
  ).toHaveCount(0);
  await page.keyboard.press("Escape");
  await expect(protectedMenu).toBeFocused();
  await page.getByRole("link", { name: "Maya Chen", exact: true }).click();
  await expect(page).toHaveURL(/users\/3\/view$/);
  await expect(
    page.getByRole("heading", { name: "Access summary" }),
  ).toBeVisible();
  await expect(page.locator("main input")).toHaveCount(0);
  await page.getByRole("link", { name: "Stock counter" }).click();
  await expect(
    page.getByRole("heading", { name: "Granted permissions" }),
  ).toBeVisible();
  await expect(page.getByRole("link", { name: "Edit role" })).toHaveCount(0);
  await page.getByRole("link", { name: "Back to roles" }).click();
  await more(page, "Warehouse lead").click();
  await expect(
    page.getByRole("menuitem", { name: "Copy role link" }),
  ).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Delete role" })).toHaveCount(
    0,
  );
  await page.keyboard.press("Escape");
  await page.getByRole("link", { name: "Edit Warehouse lead" }).click();
  await expect(page.getByLabel("Name", { exact: true })).toHaveValue(
    "Warehouse lead",
  );
});

test("changing account status on a phone requires confirmation and preserves roles", async ({
  page,
}) => {
  await page.setViewportSize({ width: 320, height: 700 });
  await page.goto("/administration/users");
  const menu = more(page, "Maya Chen");
  await menu.click();
  await confirmAction(page, "Deactivate account", "Maya Chen", false);
  await expect(menu).toBeFocused();
  await menu.click();
  await confirmAction(page, "Deactivate account", "Maya Chen", true);
  const row = page.getByRole("row").filter({ hasText: "Maya Chen" });
  await expect(row.getByText("Inactive", { exact: true })).toBeVisible();
  await expect(row.getByText("Receiving clerk")).toBeVisible();
  await menu.click();
  await confirmAction(page, "Reactivate account", "Maya Chen", true);
  await expect(row.getByText("Active", { exact: true })).toBeVisible();
  await row.getByRole("link", { name: "Review access" }).click();
  await expect(page.getByText(/Reactivated account/)).toBeVisible();
  await expect(page.getByLabel("Receiving clerk")).toBeChecked();
});

test("deleting a new unassigned role can be cancelled before confirming", async ({
  page,
}) => {
  await page.goto("/administration/roles/create");
  const name = "Temporary reviewer";
  await page.getByLabel("Name", { exact: true }).fill(name);
  await page.getByRole("button", { name: "Create" }).click();
  await page.getByRole("searchbox").fill(name);
  const menu = more(page, name);
  await menu.click();
  await confirmAction(page, "Delete role", name, false);
  await menu.click();
  await confirmAction(page, "Delete role", name, true);
  await expect(page.getByText("Changes saved")).toBeVisible();
  await expect(page.getByRole("searchbox")).toHaveValue(name);
  await expect(page.getByText(/No matching roles/)).toBeVisible();
});

test("copy actions use the selected record and explain blocked clipboard access", async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText: async (value: string) => {
          sessionStorage.setItem("test-copy", value);
        },
      },
    });
  });
  await page.goto("/administration/users");
  await more(page, "Maya Chen").click();
  await page.getByRole("menuitem", { name: "Copy email" }).click();
  await expect(page.getByText("Email copied")).toBeVisible();
  expect(await page.evaluate(() => sessionStorage.getItem("test-copy"))).toBe(
    "maya@northline.test",
  );
  await page.goto("/administration/roles");
  await more(page, "Warehouse lead").click();
  await page.getByRole("menuitem", { name: "Copy role link" }).click();
  const href = await page
    .getByRole("link", { name: "Warehouse lead", exact: true })
    .getAttribute("href");
  expect(await page.evaluate(() => sessionStorage.getItem("test-copy"))).toBe(
    new URL(href!, page.url()).href,
  );
  await page.evaluate(() => {
    navigator.clipboard.writeText = async () => {
      throw Error("blocked");
    };
  });
  await more(page, "Warehouse lead").click();
  await page.getByRole("menuitem", { name: "Copy role link" }).click();
  await expect(page.getByRole("alert")).toContainText("Clipboard unavailable");
});

test("primary actions use icons and visible labels on desktop and named touch targets on phones", async ({
  page,
}) => {
  for (const [resource, record, label, path] of [
    ["users", "Maya Chen", "Review access", "access"],
    ["roles", "Warehouse lead", "Permissions", "permissions"],
  ]) {
    await page.setViewportSize({ width: 1100, height: 800 });
    await page.goto("/administration/" + resource);
    const group = page.getByRole("group", { name: "Actions for " + record });
    const primary = group.getByRole("link", { name: label, exact: true });
    await expect(primary.locator("svg")).toBeVisible();
    await expect(primary.getByText(label)).toBeVisible();
    await page.setViewportSize({ width: 320, height: 700 });
    await expect(primary.getByText(label)).toBeHidden();
    await expect(primary).toHaveAccessibleName(label);
    // Radix dismisses open tooltips on scroll. Bring off-screen rows into view first.
    await page.mouse.move(0, 0);
    await primary.scrollIntoViewIfNeeded();
    await expect(primary).toBeInViewport({ ratio: 1 });
    await primary.focus();
    await expect(page.getByRole("tooltip")).toHaveText(label);
    await page.keyboard.press("Escape");
    for (const el of await group.locator("a,button").all()) {
      const rect = await el.boundingBox();
      expect(rect?.width).toBeGreaterThanOrEqual(44);
      expect(rect?.height).toBeGreaterThanOrEqual(44);
    }
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBe(320);
    await primary.click();
    await expect(page).toHaveURL(new RegExp("/" + path + "$"));
  }
});
