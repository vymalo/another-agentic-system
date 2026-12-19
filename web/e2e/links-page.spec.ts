import AxeBuilder from "@axe-core/playwright";
import { test as base, expect, type Page } from "@playwright/test";
import { uuidv7 } from "../src/lib/uuid";
import { animationsDone, expectNoHorizontalScroll, MOCK_URL } from "./helpers";
import { rest } from "./rpc";

/*
 * The linked-accounts page (ADR 0064), against the mock's `/api/me/links` and its stand-in for GitHub's consent page. A test has
 * a session of its own (`mock-registry`), so the specs beside it do not see its link. The flow is the real one: Link sends the
 * browser to the consent page, which sends it back to `/links` with a `code` and a `state`, and the page finishes the link.
 */

const ORIGIN = "http://127.0.0.1:3000";

const test = base.extend<{
  mock: { rules: (rules: Record<string, unknown>) => Promise<void> };
}>({
  mock: [
    async ({ context }, use, info) => {
      const session = `links-${info.workerIndex}-${uuidv7()}`;
      await context.addCookies([{ name: "mock-registry", value: session, url: ORIGIN }]);
      const headers = { "Content-Type": "application/json", Cookie: `mock-registry=${session}` };
      const post = async (path: string, body: unknown) =>
        rest(`${MOCK_URL}${path}`, { method: "POST", headers, body: JSON.stringify(body) });
      expect((await post(`/__mock/config?me=linker&session=${session}`, {})).status).toBe(204);
      await use({
        rules: async (rules) => {
          expect((await post(`/__mock/links?session=${session}`, rules)).status).toBe(204);
        },
      });
    },
    { auto: true },
  ],
});

test("links GitHub through the consent page, then unlinks after a confirmation", async ({
  page,
}) => {
  await page.goto("/links");
  await expect(page.getByRole("heading", { level: 1, name: "Linked accounts" })).toBeVisible();
  await expect(page.getByText("Not linked.")).toBeVisible();
  await page.getByRole("button", { name: "Link GitHub" }).click();
  await expect(page.getByText("GitHub is linked.")).toBeVisible();
  await expect(page.getByText("octocat")).toBeVisible();
  // the code and the state are gone from the address
  await expect(page).toHaveURL(`${ORIGIN}/links`);
  await expectNoHorizontalScroll(page);

  await page.getByRole("button", { name: "Unlink GitHub" }).click();
  const dialog = page.getByRole("alertdialog");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByText("octocat")).toBeVisible();
  await page.getByRole("button", { name: "Unlink GitHub" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Unlink" }).click();
  await expect(page.getByText("GitHub is unlinked.")).toBeVisible();
  await expect(page.getByText("Not linked.")).toBeVisible();
  // the unlink reached the orchestrator
  await page.reload();
  await expect(page.getByText("Not linked.")).toBeVisible();
});

test("says what happened when GitHub refuses or the person says no", async ({ page }) => {
  await page.goto("/links?code=x&state=unknown");
  await expect(page.getByText(/ended or was already used/)).toBeVisible();
  await page.goto("/links?error=access_denied&state=x");
  await expect(page.getByText("You did not allow GitHub to link the account.")).toBeVisible();
  await expect(page).toHaveURL(`${ORIGIN}/links`);
});

test("keeps the link when GitHub is down, and removes it here when told to", async ({
  page,
  mock,
}) => {
  await mock.rules({ link: {} });
  await mock.rules({ githubDown: true });
  await page.goto("/links");
  await page.getByRole("button", { name: "Unlink GitHub" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Unlink" }).click();
  await expect(page.getByRole("alertdialog").getByRole("alert")).toContainText(
    "could not be reached",
  );
  await page.getByRole("alertdialog").getByRole("button", { name: "Remove here anyway" }).click();
  await expect(page.getByText(/still at github.com/)).toBeVisible();
});

test("a deployment that links nothing says so", async ({ page, mock }) => {
  await mock.rules({ available: false });
  await page.goto("/links");
  await expect(page.getByText("This deployment does not link accounts.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Link GitHub" })).toHaveCount(0);
});

test("a person without account.link sees why there is no Link", async ({ page, context }, info) => {
  const session = `links-plain-${info.workerIndex}-${uuidv7()}`;
  await context.addCookies([{ name: "mock-registry", value: session, url: ORIGIN }]);
  expect(
    (
      await rest(`${MOCK_URL}/__mock/config?me=user&session=${session}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: "{}",
      })
    ).status,
  ).toBe(204);
  await page.goto("/links");
  await expect(page.getByText(/do not let you link an account/)).toBeVisible();
  await expect(page.getByRole("button", { name: "Link GitHub" })).toHaveCount(0);
});

test("the account menu leads to it, and Back to chat leads home", async ({ page, isMobile }) => {
  await page.goto("/");
  if (isMobile) {
    await page.getByRole("button", { name: "Threads", exact: true }).click();
    await expect(page.getByRole("dialog", { name: "Threads" })).toBeVisible();
  }
  await page.getByRole("button", { name: /^Account: / }).click();
  await page.getByRole("menuitem", { name: "Linked accounts" }).click();
  await expect(page).toHaveURL(/\/links$/);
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

    test("axe: the linked page and the unlink dialog have no serious violations", async ({
      page,
      mock,
    }) => {
      await mock.rules({ link: {} });
      await page.goto("/links");
      await expect(page.getByText("octocat")).toBeVisible();
      expect(await serious(page)).toEqual([]);
      await page.getByRole("button", { name: "Unlink GitHub" }).click();
      await expect(page.getByRole("alertdialog")).toBeVisible();
      expect(await serious(page)).toEqual([]);
    });
  });
}
