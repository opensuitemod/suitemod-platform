import { test, expect, type Page } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { login } from "./login";

async function checkScreen(page: Page, label: string) {
  await page.evaluate(() => document.fonts.ready);
  expect(
    await page.evaluate(
      () => document.documentElement.scrollWidth <= innerWidth,
    ),
  ).toBe(true);
  if (process.env.LENDING_SHOTS)
    await page.screenshot({ path: "target/lending-" + label + ".png" });
  const result = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
    .analyze();
  expect
    .soft(
      result.violations.map((v) => [
        v.id,
        v.nodes[0].target,
        v.nodes[0].failureSummary,
      ]),
    )
    .toEqual([]);
}

test("switch organizations, search, filter and open scoped help", async ({
  page,
}) => {
  await login(page);
  await page
    .locator("summary:visible")
    .filter({ hasText: "Administration" })
    .first()
    .click();
  await page
    .getByRole("link", { name: "Equipment lending", exact: true })
    .filter({ visible: true })
    .first()
    .click();
  await expect(page.getByText("Sony FX3 cinema camera")).toBeVisible();
  await checkScreen(page, "desktop");
  const checkout = page.getByRole("button", { name: "Check out IT-024" });
  await checkout.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("dialog").getByLabel("Borrower")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(checkout).toBeFocused();
  await page.getByRole("button", { name: "Page help" }).click();
  await expect(page.getByText("Check out and return equipment")).toBeVisible();
  await page.getByRole("button", { name: "Start guided tour" }).click();
  const next = page.getByRole("button", { name: "Next", exact: true });
  for (const target of ["branch", "loan-status", "asset-search"]) {
    await expect(page.locator('[data-guide="' + target + '"]')).toHaveClass(
      /sg-focus/,
    );
    if (target !== "asset-search") await next.click();
  }
  await page.getByRole("button", { name: "Done", exact: true }).click();
  await expect(page.locator(".sg-tour")).toHaveCount(0);
  await page.getByRole("button", { name: /^Overdue/ }).click();
  await expect(page.getByText("Zoom H6 field recorder")).toHaveCount(0);
  await page
    .getByLabel("Organization")
    .selectOption({ label: "Summit Studios" });
  await expect(page.getByText("Fujifilm X-T5")).toBeVisible();
  await expect(page.getByText("Sony FX3 cinema camera")).toHaveCount(0);
  await page
    .getByRole("searchbox", { name: /Search equipment/ })
    .fill("cam-014");
  await expect(page.getByText("Fujifilm X-T5")).toBeVisible();
  await expect(page.getByText("ThinkPad X1 Carbon")).toHaveCount(0);
});

test("phone checkout, renewal and return preserve the committed state", async ({
  page,
}) => {
  await page.setViewportSize({ width: 375, height: 812 });
  await login(page);
  await page.goto("/lending/1");
  await expect(page.getByText("Sony FX3 cinema camera")).toBeVisible();
  await checkScreen(page, "phone");
  const dialog = page.getByRole("dialog");
  const submit = async (name: string) => {
    await dialog.getByRole("button", { name, exact: true }).click();
    await expect(dialog).toHaveCount(0);
  };
  await page.getByRole("button", { name: "Add equipment" }).click();
  await dialog.getByLabel("Equipment name").fill("Travel recorder");
  await dialog.getByLabel("Asset tag").fill("rec-04");
  await submit("Add equipment");
  const search = page.getByRole("searchbox", { name: /Search equipment/ });
  await search.fill("REC-04");
  await page.getByRole("button", { name: "Check out REC-04" }).click();
  await dialog.getByLabel("Borrower").selectOption("3");
  await checkScreen(page, "checkout");
  await submit("Check out");
  await search.fill("REC-04");
  await expect(page.getByText("Maya Chen")).toBeVisible();
  await page.getByRole("button", { name: "Renew REC-04" }).click();
  await submit("Renew");
  await search.fill("REC-04");
  await expect(page.getByText("Renewed", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Renew REC-04" })).toHaveCount(
    0,
  );
  await page.getByRole("button", { name: "Return REC-04" }).click();
  await submit("Return");
  await search.fill("REC-04");
  await expect(
    page.getByRole("button", { name: "Check out REC-04" }),
  ).toBeVisible();
});

test("a borrower can follow a notification without opening the register", async ({
  page,
}) => {
  await page.goto("/administration");
  await page.getByLabel("Email address").fill("maya@northline.test");
  await page
    .getByLabel("Password", { exact: true })
    .fill(process.env.DEMO_PASSWORD!);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page.getByRole("link", { name: "My equipment" })).toBeVisible();
  await expect(
    page.getByRole("link", { name: "Equipment lending" }),
  ).toHaveCount(0);
  await page.getByRole("button", { name: /Notifications,/ }).click();
  await page
    .getByRole("dialog", { name: "Notifications" })
    .getByRole("link", { name: /Equipment checked out/ })
    .first()
    .click();
  await expect(page).toHaveURL(/administration\/profile#loans$/);
  await expect(page.locator("#loans")).toContainText("Conference projector");
  await expect(page.locator("#loans")).not.toContainText("Sony FX3");
});
