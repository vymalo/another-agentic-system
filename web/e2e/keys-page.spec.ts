import AxeBuilder from "@axe-core/playwright";
import { test as base, expect, type Page } from "@playwright/test";
import { uuidv7 } from "../src/lib/uuid";
import { animationsDone, expectNoHorizontalScroll, MOCK_URL } from "./helpers";
import { rest } from "./rpc";

/*
 * The keys page (Q184), against the mock's `/api/me/api-keys`: a person's own keys with what each may do, its mode in words and
 * its end, the limit of a followed maker's roles named, and a revoke behind a confirmation. A test has a session of its own
 * (`mock-registry`), so the specs beside it, which share the mock, do not see its keys. A key is made through the API the way
 * the key card makes it; the page never makes one.
 */

const ORIGIN = "http://127.0.0.1:3000";

const test = base.extend<{
  mock: {
    make: (name: string, roles?: "snapshot" | "follow") => Promise<void>;
    rules: (rules: Record<string, unknown>) => Promise<void>;
  };
}>({
  mock: async ({ context }, use) => {
    const session = `keys-${uuidv7()}`;
    await context.addCookies([{ name: "mock-registry", value: session, url: ORIGIN }]);
    const headers = { "Content-Type": "application/json", Cookie: `mock-registry=${session}` };
    const post = async (path: string, body: unknown) =>
      rest(`${MOCK_URL}${path}`, { method: "POST", headers, body: JSON.stringify(body) });
    expect((await post(`/__mock/config?me=key-maker&session=${session}`, {})).status).toBe(204);
    expect((await post(`/__mock/api-keys?session=${session}`, { enabled: true })).status).toBe(204);
    await use({
      make: async (name, roles = "snapshot") => {
        const res = await post("/api/me/api-keys", {
          name,
          scopes: ["agent.read", "thread.read"],
          expiresInDays: 30,
          roles,
        });
        expect(res.ok).toBe(true);
      },
      rules: async (rules) => {
        expect((await post(`/__mock/api-keys?session=${session}`, rules)).status).toBe(204);
      },
    });
  },
});

const rows = (page: Page) => page.locator("li[data-key]");

test("lists the keys, names the limit on a key that follows, and revokes after a confirmation", async ({
  page,
  mock,
}) => {
  await mock.make("Pipeline");
  await mock.make("Nightly", "follow");
  await page.goto("/keys");
  await expect(page.getByRole("heading", { level: 1, name: "My API keys" })).toBeVisible();
  await expect(rows(page)).toHaveCount(2);
  // newest first
  await expect(rows(page).first()).toContainText("Nightly");
  await expect(rows(page).first()).toContainText("has not seen you signed in for 7 days");
  await expect(rows(page).nth(1)).toContainText("Pipeline");
  await expect(rows(page).nth(1)).toContainText("agent.read, thread.read");
  await expect(rows(page).nth(1).locator('[data-slot="key-follow-limit"]')).toHaveCount(0);
  await expectNoHorizontalScroll(page);

  await rows(page).nth(1).getByRole("button", { name: "Revoke Pipeline" }).click();
  const dialog = page.getByRole("alertdialog");
  await expect(dialog).toContainText("stops working at once");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(rows(page)).toHaveCount(2);

  await rows(page).nth(1).getByRole("button", { name: "Revoke Pipeline" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Revoke" }).click();
  await expect(rows(page)).toHaveCount(1);
  await expect(page.getByText("Revoked “Pipeline”.")).toBeVisible();
  // the revoke reached the orchestrator: a reload shows the one key left
  await page.reload();
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page).first()).toContainText("Nightly");
});

test("says there are none, and names no limit where the deployment reads no roles", async ({
  page,
  mock,
}) => {
  await page.goto("/keys");
  await expect(page.getByText("You have no API keys.")).toBeVisible();
  await mock.rules({ followRoles: false });
  await mock.make("Plain");
  await page.reload();
  await expect(rows(page)).toHaveCount(1);
  await expect(page.locator('[data-slot="key-follow-limit"]')).toHaveCount(0);
});

test("a deployment without keys says so", async ({ page, mock }) => {
  await mock.rules({ enabled: false });
  await page.goto("/keys");
  await expect(page.getByText("This deployment does not offer API keys.")).toBeVisible();
});

test("the account menu leads to it, and Back to chat leads home", async ({
  page,
  isMobile,
  mock,
}) => {
  await mock.make("Pipeline");
  await page.goto("/");
  if (isMobile) {
    await page.getByRole("button", { name: "Threads", exact: true }).click();
    await expect(page.getByRole("dialog", { name: "Threads" })).toBeVisible();
  }
  await page.getByRole("button", { name: /^Account: / }).click();
  await page.getByRole("menuitem", { name: "My API keys" }).click();
  await expect(page).toHaveURL(/\/keys$/);
  await expect(rows(page)).toHaveCount(1);
  await page.getByRole("link", { name: "Back to chat" }).click();
  await expect(page).toHaveURL(`${ORIGIN}/`);
});

for (const scheme of ["light", "dark"] as const) {
  test.describe(`accessibility (${scheme})`, () => {
    test.use({ colorScheme: scheme, contextOptions: { reducedMotion: "reduce" } });

    async function serious(page: Page) {
      await animationsDone(page);
      const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
      return results.violations.filter((v) => v.impact === "serious" || v.impact === "critical");
    }

    test("axe: the list and the revoke dialog have no serious violations", async ({
      page,
      mock,
    }) => {
      await mock.make("Pipeline");
      await mock.make("Nightly", "follow");
      await page.goto("/keys");
      await expect(rows(page)).toHaveCount(2);
      expect(await serious(page)).toEqual([]);
      await rows(page)
        .first()
        .getByRole("button", { name: /^Revoke / })
        .click();
      await expect(page.getByRole("alertdialog")).toBeVisible();
      expect(await serious(page)).toEqual([]);
    });
  });
}
