import { test, expect } from "@playwright/test";
import { login } from "./login";
test.beforeEach(async ({ page }) => {
  await login(page);
});
test("keyboard finder and real application switch keep organization separate", async ({
  page,
}) => {
  await page.keyboard.press("Control+k");
  const find = page.getByRole("searchbox", { name: "Find a page" });
  await expect(find).toBeFocused();
  await find.fill("Staff");
  await page.keyboard.press("ArrowDown");
  await expect(
    page.getByRole("dialog").getByRole("link", { name: "Staff directory" }),
  ).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/staff\/1$/);
  await expect(page.getByText("Amira Patel")).toBeVisible();
  await expect(page.getByRole("link", { name: "Export CSV" })).toBeVisible();
  await page
    .getByLabel("Organization")
    .selectOption({ label: "Summit Studios" });
  await expect(page).toHaveURL(/staff\/2$/);
  await expect(page.getByText("Nora Chen")).toBeVisible();
  await expect(page.getByText("Amira Patel")).toHaveCount(0);
  await expect(page.getByRole("link", { name: "Export CSV" })).toHaveCount(0);
  await page.getByRole("button", { name: "Page help" }).click();
  await expect(
    page.getByText("Check the organization before exporting"),
  ).toBeVisible();
  await page.getByLabel("Close help").click();
  await page.setViewportSize({ width: 360, height: 760 });
  await page
    .locator("summary:visible")
    .filter({ hasText: "Staff directory" })
    .click();
  await page.getByRole("link", { name: "Administration", exact: true }).click();
  await expect(page).toHaveURL(/administration\/home$/);
});
test("return to the same page, keep a saved layout and clear filters", async ({
  page,
}) => {
  await page.goto("/administration/users");
  const search = page.getByRole("searchbox", { name: "Search Users" });
  await page.getByRole("button", { name: "Next page" }).click();
  await page.getByRole("link", { name: "Liam Davis", exact: true }).click();
  await page.locator(".crumb").getByRole("link", { name: "Users" }).click();
  await expect(
    page.getByRole("link", { name: "Liam Davis", exact: true }),
  ).toBeVisible();
  await search.fill("maya");
  await page.getByRole("link", { name: "Review access" }).click();
  await page
    .getByRole("navigation")
    .getByRole("link", { name: "Users" })
    .click();
  await expect(search).toHaveValue("maya");
  await expect(
    page.getByRole("link", { name: "Maya Chen", exact: true }),
  ).toBeVisible();
  await search.clear();
  await page.getByLabel("Filter by status").selectOption("inactive");
  await page.getByRole("button", { name: "Compact rows" }).click();
  const settings = page.getByLabel("View table settings");
  await settings.click();
  await page.getByLabel("Email", { exact: true }).uncheck();
  await page.getByLabel("View name").fill("Inactive accounts");
  await page.getByRole("button", { name: "Save view" }).click();
  await page.getByRole("button", { name: "Reset view" }).click();
  await page.keyboard.press("Escape");
  await expect(page.getByRole("columnheader", { name: "Email" })).toBeVisible();
  await page.reload();
  await settings.click();
  await page
    .getByRole("button", { name: "Inactive accounts", exact: true })
    .click();
  await expect(
    page.getByRole("link", { name: "Mateo Ruiz", exact: true }),
  ).toBeVisible();
  await expect(page.getByRole("columnheader", { name: "Email" })).toHaveCount(
    0,
  );
  await expect(
    page.getByRole("button", { name: "Comfortable rows" }),
  ).toBeVisible();
  await search.fill("not found");
  await page.getByRole("button", { name: "Clear filters" }).click();
  await expect(
    page.getByRole("link", { name: "Avery Morgan", exact: true }),
  ).toBeVisible();
});
test("warn before abandoning a profile, keep the draft after refusal, leave after reverting", async ({
  page,
}) => {
  await page.goto("/administration/users/create");
  const name = page.getByLabel("Name", { exact: true });
  await name.fill("Unfinished draft");
  await expect(page.getByText("Unsaved changes")).toBeVisible();
  const link = page
    .getByRole("navigation")
    .getByRole("link", { name: "Applications" });
  let warned = false;
  page.once("dialog", async (d) => {
    warned = d.type() === "beforeunload";
    await d.dismiss();
  });
  await link.click({ noWaitAfter: true });
  await expect.poll(() => warned).toBe(true);
  await expect(name).toHaveValue("Unfinished draft");
  await name.clear();
  await expect(page.getByText("Unsaved changes")).toHaveCount(0);
  await link.click();
  await expect(page).toHaveURL(/applications$/);
});
test("table fits laptop and phone, sticky actions remain reachable with help", async ({
  page,
}) => {
  await page.goto("/administration/users");
  await page.getByRole("link", { name: "Avery Morgan", exact: true }).waitFor();
  for (const [width, min] of [
    [1100, 9],
    [390, 5],
    [320, 4],
  ]) {
    await page.setViewportSize({ width, height: 800 });
    await expect
      .poll(() =>
        page
          .locator("tbody tr")
          .evaluateAll(
            (rows) =>
              rows.filter(
                (r) => r.getBoundingClientRect().bottom <= innerHeight,
              ).length,
          ),
      )
      .toBeGreaterThanOrEqual(min);
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth),
    ).toBe(width);
  }
  await page.setViewportSize({ width: 1280, height: 650 });
  await page.goto("/administration/users/3/access");
  await page.getByRole("button", { name: "Page help" }).click();
  await page.getByText("Why does someone still have access?").waitFor();
  await expect(
    page.getByRole("button", { name: "Save changes" }),
  ).toBeInViewport({ ratio: 1 });
  await page.getByText("Show me").last().click();
  await expect(
    page.getByRole("heading", { name: "Direct permissions" }),
  ).toBeInViewport();
});

test("sorting retains keyboard focus and is available on touch screens", async ({
  page,
}) => {
  await page.goto("/administration/users");
  const sort = page.getByRole("button", { name: "Name", exact: true });
  await sort.focus();
  await page.keyboard.press("Enter");
  await expect(page.locator("tbody tr a").first()).toBeVisible();
  await expect(sort).toBeFocused();
  await expect(page.locator("th").first()).toHaveAttribute(
    "aria-sort",
    "ascending",
  );
  await page.setViewportSize({ width: 320, height: 680 });
  await page.getByLabel("View table settings").click();
  await page.getByLabel("Sort by").selectOption("name-desc");
  await page.keyboard.press("Escape");
  await expect(page.locator("th").first()).toHaveAttribute(
    "aria-sort",
    "descending",
  );
  await expect(page.locator("tbody tr a").first()).toBeVisible();
  await expect(page.getByLabel("View table settings")).toBeFocused();
});

test("role list recovers without showing stale results and supports a narrow screen", async ({
  page,
}) => {
  await page.goto("/administration/roles");
  await page
    .getByRole("link", { name: "Receiving clerk", exact: true })
    .waitFor();
  await page.route(
    "**/administration/directory",
    (route) => route.fulfill({ status: 503 }),
    { times: 1 },
  );
  const search = page.getByRole("searchbox", { name: "Search Roles" });
  await search.fill("stock counter");
  await expect(page.getByRole("alert")).toContainText("Unable to load roles");
  await expect(
    page.getByRole("link", { name: "Receiving clerk", exact: true }),
  ).toHaveCount(0);
  await page.getByRole("button", { name: "Retry" }).click();
  await page.setViewportSize({ width: 320, height: 660 });
  await expect(
    page.getByRole("link", { name: "Stock counter", exact: true }),
  ).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(
    320,
  );
  await page.getByRole("link", { name: "Permissions", exact: true }).click();
  await expect(page).toHaveURL(/roles\/\d+\/permissions$/);
});
