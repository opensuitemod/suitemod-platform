import { expect, type Page } from "@playwright/test";
export async function login(page: Page) {
  await page.goto("/administration");
  await page
    .getByLabel("Password", { exact: true })
    .fill(process.env.DEMO_PASSWORD!);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page).toHaveURL(/administration\/home$/);
  await expect(
    page.getByRole("heading", { name: "Administration" }),
  ).toBeVisible();
}
