import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { watchCsp } from "./csp";
import { animationsDone, aPerson, BASE_URL, MOCK_URL, openThreadList } from "./helpers";

/*
 * The admin area (ADR 0045), against the mock's Platform API, which the static server reaches under
 * `/v1` as a deployment's edge does. The area exists only when `/config.json` holds `platformApiUrl`.
 */

async function configured(page: Page) {
  await page.route("**/config.json", (route) =>
    route.fulfill({ json: { platformApiUrl: BASE_URL } }),
  );
}

/** Every request the page makes, to check none leaves the app (Refine's telemetry would, if it were on). */
function requestsOf(page: Page): URL[] {
  const seen: URL[] = [];
  page.on("request", (request) => seen.push(new URL(request.url())));
  return seen;
}

async function platform(page: Page, info: TestInfo, body: unknown) {
  const person = await aPerson(page, info);
  const session = person.cookie.split("=")[1];
  const res = await page.request.post(`${MOCK_URL}/__mock/platform?session=${session}`, {
    data: body,
  });
  expect(res.ok()).toBe(true);
}

async function openAccountMenu(page: Page) {
  await openThreadList(page);
  await page.getByRole("button", { name: /^Account: / }).click();
}

test("with no platformApiUrl there is no link, no page and no request to the Platform API", async ({
  page,
}, info) => {
  await aPerson(page, info);
  const requests = requestsOf(page);
  await page.goto("/");
  await openAccountMenu(page);
  await expect(page.getByRole("menuitem", { name: "Usage" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Admin" })).toHaveCount(0);
  await page.goto("/admin");
  await expect(page.getByRole("heading", { name: "Not found" })).toBeVisible();
  expect(requests.filter((url) => url.pathname.startsWith("/v1/"))).toEqual([]);
});

test("the account menu leads to the agents, and nothing leaves the app", async ({ page }, info) => {
  await aPerson(page, info);
  await configured(page);
  const requests = requestsOf(page);
  const violations = await watchCsp(page);
  await page.goto("/");
  await openAccountMenu(page);
  await page.getByRole("menuitem", { name: "Admin" }).click();
  await expect(page.getByRole("heading", { name: "Admin", level: 1 })).toBeVisible();
  for (const name of ["Builder", "Chat", "Release notes", "translator", "triage"]) {
    await expect(page.getByRole("heading", { name, level: 3 })).toBeVisible();
  }
  await expect(page.getByText("GitOps (read only)")).toBeVisible();
  expect(requests.filter((url) => url.origin !== new URL(BASE_URL).origin)).toEqual([]);
  expect(await violations()).toEqual([]);
});

test("without platform:agents.read there is no link and no list", async ({ page }, info) => {
  await platform(page, info, { permissions: [] });
  await configured(page);
  const requests = requestsOf(page);
  await page.goto("/");
  await openAccountMenu(page);
  await expect(page.getByRole("menuitem", { name: "Usage" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Admin" })).toHaveCount(0);
  await page.goto("/admin");
  await expect(page.getByText("You do not have access", { exact: false })).toBeVisible();
  expect(requests.filter((url) => url.pathname === "/v1/agents")).toEqual([]);
});

test("an API that cannot answer is said, and read again on request", async ({ page }, info) => {
  await platform(page, info, { fail: "unavailable" });
  await configured(page);
  await page.goto("/admin");
  const list = page.getByRole("region", { name: "Agents" });
  await expect(list.getByRole("alert")).toContainText("cannot answer right now");
  await expect(page.getByRole("button", { name: "Try again" })).toBeVisible();
});

test("a name in the list opens the agent, with its events and YAML", async ({ page }, info) => {
  await aPerson(page, info);
  await configured(page);
  await page.goto("/admin");
  await page.getByRole("link", { name: "Release notes" }).click();
  await expect(page).toHaveURL(`${BASE_URL}/admin/agent?name=release-notes`);
  await expect(page.getByRole("heading", { name: "Release notes" })).toBeVisible();
  await page.getByRole("tab", { name: "Events" }).click();
  await expect(page.getByText("Back-off restarting the failed container")).toBeVisible();
  await page.getByRole("tab", { name: "YAML" }).click();
  await expect(page.getByRole("region", { name: "YAML of release-notes" })).toContainText(
    "kind: AgentService",
  );
  await page.getByRole("link", { name: "All agents" }).click();
  await expect(page.getByRole("heading", { name: "Builder" })).toBeVisible();
});

test("with no platformApiUrl an agent's address is not found either", async ({ page }, info) => {
  await aPerson(page, info);
  const requests = requestsOf(page);
  await page.goto("/admin/agent?name=chat");
  await expect(page.getByRole("heading", { name: "Not found" })).toBeVisible();
  expect(requests.filter((url) => url.pathname.startsWith("/v1/"))).toEqual([]);
});

const KINDS = [
  ["Models", "models", "Gateway"],
  ["Tool servers", "tool-servers", "Web search"],
  ["Environments", "environments", "large"],
  ["Security profiles", "security-profiles", "Restricted"],
  ["Tool universes", "tool-universes", "coding"],
  ["Policies", "policies", "Developers only"],
  ["Routes", "routes", "chat-public"],
] as const;

test("the keyboard walks every shared kind, from the list to one object and back", async ({
  page,
}, info) => {
  await aPerson(page, info);
  await configured(page);
  const violations = await watchCsp(page);
  await page.goto("/admin");
  const nav = page.getByRole("navigation", { name: "Admin sections" });
  for (const [label, slug, first] of KINDS) {
    await nav.getByRole("link", { name: label }).press("Enter");
    await expect(page).toHaveURL(`${BASE_URL}/admin/${slug}`);
    await page.getByRole("link", { name: first, exact: true }).press("Enter");
    await expect(page.getByRole("heading", { name: first, level: 2 })).toBeVisible();
    await page.getByRole("link", { name: `All ${label.toLowerCase()}` }).press("Enter");
    await expect(page.getByRole("heading", { name: label, level: 2 })).toBeVisible();
  }
  expect(await violations()).toEqual([]);
});

test("a shared kind with no platformApiUrl is not found and asks nothing", async ({
  page,
}, info) => {
  await aPerson(page, info);
  const requests = requestsOf(page);
  await page.goto("/admin/models");
  await expect(page.getByRole("heading", { name: "Not found" })).toBeVisible();
  expect(requests.filter((url) => url.pathname.startsWith("/v1/"))).toEqual([]);
});

for (const scheme of ["light", "dark"] as const) {
  test.describe(`accessibility (${scheme})`, () => {
    test.use({ colorScheme: scheme, contextOptions: { reducedMotion: "reduce" } });

    test("axe: each tab of an agent has no serious violations and does not scroll sideways", async ({
      page,
    }, info) => {
      await aPerson(page, info);
      await configured(page);
      await page.goto("/admin/agent?name=chat");
      for (const name of ["Status", "Events", "Revisions", "YAML"]) {
        await page.getByRole("tab", { name }).click();
        await expect(page.getByRole("tabpanel")).not.toContainText("Loading");
        await animationsDone(page);
        const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
        expect(
          results.violations.filter((v) => v.impact === "serious" || v.impact === "critical"),
        ).toEqual([]);
        expect(
          await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
        ).toBe(true);
      }
    });

    test("axe: each shared list and object is clean and does not scroll sideways", async ({
      page,
    }, info) => {
      await aPerson(page, info);
      await configured(page);
      const clean = async () => {
        await animationsDone(page);
        const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
        expect(
          results.violations.filter((v) => v.impact === "serious" || v.impact === "critical"),
        ).toEqual([]);
        expect(
          await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
        ).toBe(true);
      };
      for (const [, slug, first] of KINDS) {
        await page.goto(`/admin/${slug}`);
        await page.getByRole("link", { name: first, exact: true }).waitFor();
        await clean();
        await page.getByRole("link", { name: first, exact: true }).click();
        await page.getByRole("heading", { name: first, level: 2 }).waitFor();
        await clean();
      }
    });

    test("axe: the agents list has no serious violations and does not scroll sideways", async ({
      page,
    }, info) => {
      await aPerson(page, info);
      await configured(page);
      await page.goto("/admin");
      await expect(page.getByRole("heading", { name: "Builder" })).toBeVisible();
      await animationsDone(page);
      const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
      expect(
        results.violations.filter((v) => v.impact === "serious" || v.impact === "critical"),
      ).toEqual([]);
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
      ).toBe(true);
    });
  });
}
