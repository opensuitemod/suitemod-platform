import { test, expect } from "@playwright/test";
import AxeBuilder from "@axe-core/playwright";
import { login } from "./login";
test("inspect provider settings and manage a passkey", async ({ page }) => {
  const client = await page.context().newCDPSession(page);
  await client.send("WebAuthn.enable");
  await client.send("WebAuthn.addVirtualAuthenticator", {
    options: {
      protocol: "ctap2",
      transport: "internal",
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  });
  await login(page);
  await page.goto("/administration/authentication");
  await expect(page.getByText(/oidc\/callback/)).toBeVisible();
  await expect(
    page.getByRole("main").getByRole("link", { name: /email delivery/i }),
  ).toHaveCount(0);
  await page
    .getByRole("navigation")
    .getByRole("link", { name: "Troubleshooting" })
    .click();
  await expect(
    page.getByRole("heading", { name: "Application errors" }),
  ).toBeVisible();
  await page.getByRole("link", { name: "Failed jobs" }).click();
  await expect(
    page.getByRole("heading", { name: "Account email jobs" }),
  ).toBeVisible();
  await page
    .getByRole("navigation", { name: "Troubleshooting sections" })
    .getByRole("link", { name: "Email delivery" })
    .click();
  await expect(page.getByText(/Track account invitations/)).toBeVisible();
  await expect(page.getByText("Private mail folder")).toBeVisible();
  await page.goto("/administration/security");
  await page.getByText("Add a passkey").click();
  await page.getByLabel("Device name").fill("Office laptop");
  await page.getByLabel("Current password").fill(process.env.DEMO_PASSWORD!);
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByText("Office laptop")).toBeVisible();
  await page.goto("/administration/login");
  await page.getByRole("button", { name: "Use a passkey" }).click();
  await expect(page).toHaveURL(/administration\/home$/);
  await page.goto("/administration/security");
  await page.getByRole("link", { name: "Remove Office laptop" }).click();
  await page.getByLabel("Current password").fill(process.env.DEMO_PASSWORD!);
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page).toHaveURL(/administration\/login$/);
  await login(page);
  await page.goto("/administration/security");
  await expect(page.getByText("Office laptop")).toHaveCount(0);
});

test("notification inbox persists updates and supports keyboard, phone and email preferences", async ({
  page,
}) => {
  await login(page);
  const bell = page.getByRole("button", { name: /Notifications, .* unread/ });
  await bell.click();
  const inbox = page.getByRole("dialog", { name: "Notifications" });
  await expect(
    inbox.getByRole("link", { name: /Organization access changed/ }),
  ).toBeVisible();
  const violations = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
    .analyze();
  expect(
    violations.violations.map((v) => [v.id, v.nodes[0].failureSummary]),
  ).toEqual([]);
  const membership = inbox.getByRole("link", {
    name: /Organization access changed/,
  });
  const closed = inbox.getByRole("button", {
    name: "Mark Organization access changed as read",
  });
  const opened = inbox.getByRole("button", {
    name: "Mark Organization access changed as unread",
  });
  await expect(closed.locator(".lucide-mail")).toBeVisible();
  await page.route(
    "**/administration/notifications",
    (route) => route.abort(),
    { times: 1 },
  );
  await membership.click();
  await expect(inbox.getByRole("alert")).toContainText(
    "Notifications could not be updated",
  );
  await expect(closed).toBeEnabled();
  const nextTab = page.context().waitForEvent("page", { timeout: 7000 });
  await membership.click({ modifiers: ["ControlOrMeta"] });
  const profile = await nextTab;
  await expect(
    profile.getByRole("heading", { name: "My assignments" }),
  ).toBeVisible();
  await profile.close();
  await expect(opened.locator(".lucide-mail-open")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(bell).toBeFocused();
  await page.reload();
  await bell.click();
  await inbox
    .getByRole("button", { name: "Mark Organization access changed as unread" })
    .click();
  await expect(
    inbox.getByRole("button", {
      name: "Mark Organization access changed as read",
    }),
  ).toBeVisible();
  await inbox.getByRole("button", { name: "Mark all read" }).click();
  await inbox.getByRole("button", { name: "Unread (0)" }).click();
  await expect(inbox.getByText("You’re all caught up.")).toBeVisible();
  await inbox.getByRole("button", { name: "All", exact: true }).click();
  await page.setViewportSize({ width: 320, height: 690 });
  await inbox
    .getByRole("button", { name: "Dismiss Organization access changed" })
    .click();
  await expect(
    inbox.getByRole("link", { name: /Organization access changed/ }),
  ).toHaveCount(0);
  expect(await inbox.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(
    true,
  );
  await page.keyboard.press("Escape");
  await page.reload();
  await expect(
    page.getByRole("button", { name: "Notifications, 0 unread" }),
  ).toBeVisible();
  await bell.click();
  await expect(
    inbox.getByRole("link", { name: /Application access changed/ }),
  ).toBeVisible();
  await expect(
    inbox.getByRole("link", { name: /Organization access changed/ }),
  ).toHaveCount(0);
  await inbox
    .getByRole("button", { name: "Mark Application access changed as unread" })
    .click();
  await expect(
    inbox.getByRole("button", {
      name: "Mark Application access changed as read",
    }),
  ).toBeEnabled();
  await inbox
    .getByRole("link", { name: "Application access changed" })
    .press("Enter");
  await expect(
    page.getByRole("heading", { name: "My assignments" }),
  ).toBeVisible();
  await expect(page.locator("#assignments")).toContainText(
    "Platform Administrator",
  );
  await expect(
    page.getByRole("button", { name: "Notifications, 0 unread" }),
  ).toBeVisible();
  await page.reload();
  await bell.click();
  await expect(
    inbox
      .getByRole("button", {
        name: "Mark Application access changed as unread",
      })
      .locator(".lucide-mail-open"),
  ).toBeVisible();
  await page.goto("/administration/security");
  const email = page.getByLabel("Email me when my access changes");
  await email.check();
  await expect(page.getByRole("status")).toContainText(
    "Notification preferences saved",
  );
  await page.reload();
  await expect(email).toBeChecked();
  await email.uncheck();
  await expect(page.getByRole("status")).toContainText(
    "Notification preferences saved",
  );
  await page.route(
    "**/administration/notifications",
    (route) => route.abort(),
    { times: 1 },
  );
  await email.click();
  await expect(page.getByRole("alert")).toContainText(
    "Could not save your notification preferences",
  );
  await expect(email).not.toBeChecked();
});
