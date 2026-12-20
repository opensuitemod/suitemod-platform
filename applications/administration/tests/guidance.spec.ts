import { test, expect } from "@playwright/test";
import { login } from "./login";

test("contextual help keeps drafts and progress, and refetches when reopened", async ({
  page,
}) => {
  await login(page);
  await page.goto("/administration/users/create");
  const name = page.getByLabel("Name", { exact: true });
  await name.fill("Sofia Vega");
  const open = page.getByRole("button", { name: "Page help" });
  await open.click();
  const panel = page.getByRole("dialog");
  await expect(
    panel.getByRole("heading", { name: "Set up a user profile" }),
  ).toBeVisible();
  await panel.getByText("Show me").nth(1).click();
  await expect(page.getByLabel("Email", { exact: true })).toHaveClass(
    /sg-focus/,
  );
  await panel.getByRole("checkbox").first().check();
  const popup = page.waitForEvent("popup");
  await panel.getByText("Open in Help center").click();
  const article = await popup;
  await expect(
    article.getByRole("heading", { name: "Set up a user profile" }),
  ).toBeVisible();
  await article.close();
  await name.fill("Sofia Vega Cruz");
  await page.keyboard.press("Escape");
  await expect(panel).toHaveCount(0);
  await expect(name).toHaveValue("Sofia Vega Cruz");
  await expect(page.getByLabel("Email", { exact: true })).not.toHaveClass(
    /sg-focus/,
  );
  await open.click();
  await expect(panel.getByRole("checkbox").first()).toBeChecked();
  await panel.getByLabel("Close help").click();
  await page.route("**/administration/guidance", (route) =>
    route.fulfill({ status: 403 }),
  );
  await open.click();
  await expect(panel.getByRole("alert")).toContainText("Help is unavailable");
  await expect(panel.getByText("Set up a user profile")).toHaveCount(0);
});
test("account links, search, direct guides and updates", async ({ page }) => {
  await login(page);
  await page.locator("summary").filter({ hasText: "Account" }).click();
  await page.getByText("Help center", { exact: true }).click();
  const search = page.getByLabel("Search guides");
  await search.fill("not-found");
  await expect(page.getByText("No guides match your search.")).toBeVisible();
  await search.fill("unit costs");
  await page.getByRole("link", { name: /still have access/ }).click();
  await expect(page).toHaveURL(/help\?guide=sources$/);
  await expect(page.getByText(/Maya Chen/)).toBeVisible();
  await page.locator("summary").filter({ hasText: "Account" }).click();
  await page.getByText("What’s new").click();
  await expect(page.getByText("Help alongside your work")).toBeVisible();
  await page.goto("/administration/help?guide=missing");
  await expect(page.getByText("That guide is unavailable.")).toBeVisible();
});
test("phone uses modal guidance with focus return", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 740 });
  await login(page);
  const open = page.getByRole("button", { name: "Page help" });
  await open.click();
  await expect(page.locator("dialog:modal")).toBeVisible();
  await expect(page.getByText("Give a colleague access")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(open).toBeFocused();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(
    360,
  );
});

test("a directory tour spans Home and Users, then the separate profile tour waits for opt-in", async ({
  page,
}) => {
  await login(page);
  const start = async () => {
    await page.getByRole("button", { name: "Page help" }).click();
    await page.getByRole("button", { name: "Start guided tour" }).click();
  };
  await start();
  const next = page.getByRole("button", { name: "Next", exact: true });
  const required = page.locator(".sg-required");
  await expect(page.getByText("Step 1 of 3")).toBeVisible();
  await expect(required.locator("svg")).toBeVisible();
  await expect(required).toContainText("Select the highlighted control.");
  await page
    .getByRole("link", { name: "Review user access", exact: true })
    .click();
  await expect(page.getByText("Step 2 of 3")).toBeVisible();
  const search = page.locator("#resource-search");
  await expect(search).toHaveClass(/sg-focus/);
  await expect(search).toBeFocused();
  await search.fill("maya");
  const person = page.getByRole("link", { name: "Maya Chen", exact: true });
  await expect(person).toBeVisible();
  await expect
    .poll(async () => {
      const a = await person.boundingBox(),
        b = await page.locator(".sg-tour").boundingBox();
      return !!a && !!b && a.x + a.width < b.x;
    })
    .toBe(true);
  await search.clear();
  await expect(required).toHaveCount(0);
  await next.click();
  await expect(page.getByText("Step 3 of 3")).toBeVisible();
  await expect(required).toBeVisible();
  await page.getByRole("link", { name: "New user" }).click();
  await expect(page.getByLabel("Name", { exact: true })).toBeVisible();
  await expect(page.locator(".sg-tour,.sg-panel,.sg-focus")).toHaveCount(0);
  expect(
    await page.evaluate(() =>
      sessionStorage.getItem("suitemod.guidance.transition"),
    ),
  ).toBeNull();
  await start();
  await expect(required).toContainText("Enter a valid value");
  await expect(next).toBeDisabled();
  const name = page.getByLabel("Name", { exact: true });
  const email = page.getByLabel("Email", { exact: true });
  await name.fill("Carla Cruz");
  await next.click();
  await email.fill("incomplete");
  await expect(required).toContainText("Enter a valid email address.");
  await expect(next).toBeDisabled();
  await email.fill("carla@example.test");
  await expect(required).toHaveCount(0);
  await next.click();
  await page.keyboard.press("Escape");
  const resume = page.getByRole("button", { name: /Resume tour/ });
  await expect(resume).toBeVisible();
  await name.clear();
  await resume.click();
  await expect(page.getByText("Step 1 of 3")).toBeVisible();
  await expect(email).toHaveValue("carla@example.test");
  await name.fill("Carla Cruz");
  await next.click();
  await next.click();
  await page.getByRole("button", { name: "Done", exact: true }).click();
  await expect(page.locator(".sg-tour")).toHaveCount(0);
  await expect(name).toHaveValue("Carla Cruz");
  await expect(page).toHaveURL(/users\/create$/);
  await page.reload();
  await expect(page.locator(".sg-tour")).toHaveCount(0);
});
test("tour resume refuses revoked instructions", async ({ page }) => {
  await login(page);
  await page.goto("/administration/users/create");
  await page.getByLabel("Page help", { exact: true }).click();
  await page.getByRole("button", { name: "Start guided tour" }).click();
  await page.getByLabel("Pause tour").click();
  await page.route("**/administration/guidance", (route) =>
    route.fulfill({ status: 403 }),
  );
  await page.getByRole("button", { name: /Resume tour/ }).click();
  await expect(page.getByRole("alert")).toContainText("Help is unavailable");
  await expect(page.locator(".sg-focus,.sg-tour")).toHaveCount(0);
});
test("phone can return from a field preview and filter the library", async ({
  page,
}) => {
  await page.setViewportSize({ width: 360, height: 740 });
  await login(page);
  await page.goto("/administration/users/create");
  await page.getByLabel("Page help", { exact: true }).click();
  await page.getByText("Show me").nth(1).click();
  await expect(page.locator("dialog:modal")).toHaveCount(0);
  await expect(page.getByLabel("Email", { exact: true })).toHaveClass(
    /sg-focus/,
  );
  await page.getByRole("button", { name: "Back to help" }).click();
  await expect(page.getByText("Show me").nth(1)).toBeFocused();
  await page.getByText("All guides").click();
  await page.getByLabel("Filter by module").selectOption("Access");
  await expect(
    page.getByText("Why does someone still have access?"),
  ).toBeVisible();
  await expect(page.getByText("Set up a user profile")).toHaveCount(0);
});
test("Spanish interface displays help and release labels", async ({
  browser,
}) => {
  const page = await browser.newPage({
    locale: "es-CO",
    baseURL: process.env.DEMO_URL,
  });
  try {
    await login(page);
    await page.getByRole("button", { name: "Ayuda de la página" }).click();
    await expect(page.getByText("Iniciar recorrido")).toBeVisible();
    await page.keyboard.press("Escape");
    await page.goto("/administration/whats-new");
    await expect(
      page.getByRole("heading", { name: "Novedades", exact: true }),
    ).toBeVisible();
    await expect(page.locator(".sg-release")).toHaveCount(3);
  } finally {
    await page.close();
  }
});

test("a wizard waits for controls inside a native dialog and keeps the dialog open on pause", async ({
  page,
}) => {
  await login(page);
  await page.route("**/administration/guidance", (route) =>
    route.fulfill({
      json: {
        updates: "",
        guides: [
          {
            id: "review",
            contexts: ["home"],
            title: "Review",
            body: "Try a count.",
            steps: [],
            tours: {
              home: [
                { target: "open", text: "Open", advanceOn: "click" },
                { target: "count", text: "Quantity", advanceOn: "valid" },
                { target: "note", text: "Optional note", advanceOn: "change" },
              ],
            },
          },
        ],
      },
    }),
  );
  await page.evaluate(() => {
    const launch = document.createElement("button");
    launch.dataset.guide = "open";
    launch.textContent = "Open practice";
    launch.onclick = () => {
      const modal = document.createElement("dialog");
      modal.innerHTML =
        '<input type="number" required min="0" data-guide="count" aria-label="Count units"><input data-guide="note" aria-label="Optional note">';
      document.body.append(modal);
      modal.showModal();
    };
    document.body.prepend(launch);
  });
  await page.getByRole("button", { name: "Page help" }).click();
  await page.getByText("Start guided tour").click();
  await page.locator(".sg-focus").click();
  const modal = page.locator("dialog:modal");
  await expect(modal.getByText("Step 2 of 3")).toBeVisible();
  await page.keyboard.press("Escape");
  await modal.getByText(/Resume tour/).click();
  const next = modal.getByRole("button", { name: "Next", exact: true });
  await modal.getByLabel("Count units").fill("-1");
  await expect(next).toBeDisabled();
  await modal.getByLabel("Count units").fill("0");
  await next.click();
  await expect(modal.getByText("Step 3 of 3")).toBeVisible();
  await modal.getByLabel("Optional note").fill("Ready");
  await modal.getByLabel("Optional note").blur();
  await expect(page.locator(".sg-tour")).toHaveCount(0);
  await expect(modal.getByLabel("Count units")).toHaveValue("0");
});

test("minimized help restores the selected guide and related links open in a new tab", async ({
  page,
}) => {
  await login(page);
  await page.goto("/administration/users/create");
  const name = page.getByLabel("Name", { exact: true });
  await name.fill("Carla Cruz");
  await page.getByRole("button", { name: "Page help" }).click();
  const drawer = page.getByRole("dialog");
  await drawer.getByText("All guides").click();
  await drawer.getByLabel("Search guides").fill("colleague");
  await drawer.getByText("Give a colleague access").click();
  await drawer.getByLabel("Minimize help").click();
  await expect(drawer).toHaveCount(0);
  await page.getByRole("button", { name: "Restore help" }).click();
  await expect(
    drawer.getByRole("heading", { name: "Give a colleague access" }),
  ).toBeVisible();
  const link = drawer.getByRole("link", { name: "Check permission sources" });
  await expect(link).toHaveAttribute(
    "href",
    "/administration/help?guide=sources",
  );
  await expect(link).toHaveAttribute("target", "_blank");
  await drawer.getByText("All guides").click();
  await expect(drawer.getByLabel("Search guides")).toHaveValue("colleague");
  await expect(name).toHaveValue("Carla Cruz");
});

test("browsing groups guides once and tour instructions leave the highlighted field visible", async ({
  page,
}) => {
  await login(page);
  await page.goto("/administration/help");
  await expect(
    page
      .locator(".sg-group")
      .getByRole("heading", { name: "Users", exact: true }),
  ).toHaveCount(1);
  await expect(page.locator(".sg-group").first().getByRole("link")).toHaveCount(
    3,
  );
  await page.goto("/administration/users/create");
  await page.getByRole("button", { name: "Page help" }).click();
  await page.getByText("Start guided tour").click();
  const name = page.getByLabel("Name", { exact: true });
  await name.fill("Lola Cruz");
  await page.getByRole("button", { name: "Next", exact: true }).click();
  await expect(page.getByLabel("Email", { exact: true })).toHaveClass(
    /sg-focus/,
  );
  for (const [width, height] of [
    [1366, 800],
    [768, 900],
    [360, 740],
    [320, 640],
  ]) {
    await page.setViewportSize({ width, height });
    await expect
      .poll(() =>
        page.evaluate(() => {
          const card = document
            .querySelector(".sg-tour")!
            .getBoundingClientRect();
          const field = document
            .querySelector(".sg-focus")!
            .getBoundingClientRect();
          const separated =
            card.top >= field.bottom ||
            card.bottom <= field.top ||
            card.left >= field.right ||
            card.right <= field.left;
          const visible =
            card.left >= 0 &&
            card.right <= innerWidth &&
            card.top >= 0 &&
            card.bottom <= innerHeight;
          const nearby =
            innerWidth < 760 ||
            Math.min(
              Math.abs(card.top - field.bottom),
              Math.abs(card.bottom - field.top),
            ) <= 20;
          return visible && separated && nearby;
        }),
      )
      .toBe(true);
  }
});

test("an old or replaced tour never starts a different guide on arrival", async ({
  page,
}) => {
  await login(page);
  await page.getByRole("button", { name: "Page help" }).click();
  await page.getByRole("button", { name: "Start guided tour" }).click();
  await expect(page.locator(".sg-required")).toBeVisible();
  let fetched = false;
  await page.route("**/administration/guidance", async (route) => {
    fetched = true;
    const original = await route.fetch();
    const data = await original.json();
    data.guides.find((g: { id: string }) => g.id === "start").id =
      "different-guide";
    await route.fulfill({ json: data });
  });
  const response = page.waitForResponse("**/administration/guidance");
  await page
    .getByRole("link", { name: "Review user access", exact: true })
    .click();
  await (await response).finished();
  await expect(page.locator("tbody tr").first()).toBeVisible();
  expect(fetched).toBe(true);
  await expect(page.locator(".sg-panel,.sg-tour,.sg-focus")).toHaveCount(0);
});
