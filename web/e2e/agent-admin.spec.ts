import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { watchCsp } from "./csp";
import { animationsDone, aPerson, BASE_URL, MOCK_URL } from "./helpers";

/*
 * Suspend, resume and delete of an agent in the admin area (ADR 0045), by keyboard, against the mock's Platform API.
 */

async function admin(page: Page, info: TestInfo) {
  const person = await aPerson(page, info);
  const session = person.cookie.split("=")[1];
  const set = async (body: unknown) => {
    const res = await page.request.post(`${MOCK_URL}/__mock/platform?session=${session}`, {
      data: body,
    });
    expect(res.ok()).toBe(true);
  };
  await set({ permissions: ["platform:agents.read", "platform:agents.write"] });
  await page.route("**/config.json", (route) =>
    route.fulfill({ json: { platformApiUrl: BASE_URL } }),
  );
  return set;
}

const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

async function scan(page: Page) {
  await animationsDone(page);
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
}

test("an agent is suspended after a question, and resumed without one", async ({ page }, info) => {
  const set = await admin(page, info);
  const violations = await watchCsp(page);
  await page.goto("/admin/agent?name=chat");
  await button(page, "Suspend").press("Enter");
  const asked = page.getByRole("alertdialog", { name: "Suspend chat?" });
  await expect(asked).toBeVisible();
  await scan(page);
  await page.keyboard.press("Escape");
  await expect(button(page, "Suspend")).toBeFocused();
  await button(page, "Suspend").press("Enter");
  await asked.getByRole("button", { name: "Suspend" }).press("Enter");
  await expect(button(page, "Resume")).toBeFocused();
  await expect(page.getByText("The operator has not acted on it yet.")).toBeVisible();
  await set({ act: "chat" });
  await button(page, "Read again").press("Enter");
  await expect(page.getByText("The operator has not acted on it yet.")).toBeHidden();
  await expect(page.getByText("Status: Suspended")).toBeVisible();
  await button(page, "Resume").press("Enter");
  await expect(button(page, "Suspend")).toBeVisible();
  await expect(asked).toBeHidden();
  expect(await violations()).toEqual([]);
});

test("only the status moving does not stop the suspend", async ({ page }, info) => {
  const set = await admin(page, info);
  await page.goto("/admin/agent?name=chat");
  await button(page, "Suspend").press("Enter");
  const asked = page.getByRole("alertdialog", { name: "Suspend chat?" });
  await set({ touch: "agents/chat" });
  await asked.getByRole("button", { name: "Suspend" }).press("Enter");
  await expect(button(page, "Resume")).toBeVisible();
  await expect(asked).toBeHidden();
});

test("a change made meanwhile stops the suspend", async ({ page }, info) => {
  const set = await admin(page, info);
  await page.goto("/admin/agent?name=chat");
  await button(page, "Suspend").press("Enter");
  const asked = page.getByRole("alertdialog", { name: "Suspend chat?" });
  await set({ change: { at: "agents/chat", form: { title: "Theirs" } } });
  await asked.getByRole("button", { name: "Suspend" }).press("Enter");
  await expect(asked.getByRole("alert")).toContainText("nothing was written");
  await expect(asked.getByRole("button", { name: "Suspend" })).toBeDisabled();
});

for (const scheme of ["light", "dark"] as const) {
  test(`an agent is deleted after its name is typed (${scheme})`, async ({ page }, info) => {
    await page.emulateMedia({ colorScheme: scheme });
    await admin(page, info);
    await page.goto("/admin/agent?name=chat");
    await expect(button(page, "Delete")).toBeVisible();
    await scan(page);
    await button(page, "Delete").press("Enter");
    const asked = page.getByRole("alertdialog", { name: "Delete agent chat?" });
    await expect(asked).toContainText("work volumes are kept");
    await scan(page);
    const width = await page.evaluate(() => document.documentElement.scrollWidth);
    expect(width).toBeLessThanOrEqual(page.viewportSize()?.width ?? 0);
    await asked.getByRole("textbox").pressSequentially("chat");
    await page.keyboard.press("Enter");
    await expect(page).toHaveURL(`${BASE_URL}/admin`);
    await expect(page.getByRole("link", { name: "Builder" })).toBeVisible();
    await expect(page.getByRole("link", { name: "Chat", exact: true })).toBeHidden();
  });
}
