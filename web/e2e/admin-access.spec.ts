import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { watchCsp } from "./csp";
import { animationsDone, aPerson, BASE_URL, MOCK_URL } from "./helpers";

/*
 * The Access and Deployment pages of the admin area (ADR 0045), against the mock's Platform API: by keyboard, a
 * change made meanwhile, and on a phone.
 */

// the mock's Builder is a coder, which names a Secret
const EDITOR = ["platform:agents.read", "platform:agents.write", "platform:secrets.pick"];

async function editor(page: Page, info: TestInfo) {
  const person = await aPerson(page, info);
  const session = person.cookie.split("=")[1];
  const set = async (body: unknown) => {
    const res = await page.request.post(`${MOCK_URL}/__mock/platform?session=${session}`, {
      data: body,
    });
    expect(res.ok()).toBe(true);
  };
  await set({ permissions: EDITOR });
  await page.route("**/config.json", (route) =>
    route.fulfill({ json: { platformApiUrl: BASE_URL } }),
  );
  return set;
}

const scan = async (page: Page) => {
  await animationsDone(page);
  const { violations } = await new AxeBuilder({ page }).analyze();
  expect(violations).toEqual([]);
};

const roles = (page: Page) => page.getByRole("textbox", { name: "Roles" });
const save = (page: Page) => page.getByRole("button", { name: "Save" });

test("who may use an agent is changed by keyboard alone, with more people said first", async ({
  page,
}, info) => {
  await editor(page, info);
  const violations = await watchCsp(page);
  await page.goto("/admin/access");
  await expect(page.getByRole("columnheader", { name: "Who may use it" })).toBeVisible();
  await scan(page);
  await page.getByRole("link", { name: "Change who may use Builder" }).press("Enter");
  await expect(save(page)).toBeDisabled();
  await roles(page).press("ControlOrMeta+End");
  await roles(page).pressSequentially("\nsupport");
  await expect(page.getByText(/This lets more people in/)).toContainText("support");
  await scan(page);
  await save(page).press("Enter");
  await expect(page.getByText("Saved.")).toBeFocused();
  await page.getByRole("link", { name: "Access", exact: true }).first().press("Enter");
  await expect(page.locator('[data-agent="builder"]')).toContainText("developers, support");
  expect(await violations()).toEqual([]);
});

test("a change made meanwhile is shown, and nothing is written over", async ({ page }, info) => {
  const set = await editor(page, info);
  await page.goto("/admin/access?agent=builder");
  await roles(page).fill("support");
  await set({ change: { at: "agents/builder", form: { audience: ["ops"] } } });
  await save(page).press("Enter");
  await page.getByRole("button", { name: /Load the new version/ }).press("Enter");
  await expect(page.getByRole("radio", { name: "Take theirs: ops" })).toBeVisible();
  await expect(save(page)).toBeDisabled();
  await page.getByRole("radio", { name: "Keep mine: support" }).press("Space");
  await save(page).press("Enter");
  await expect(page.getByText("Saved.")).toBeVisible();
});

test("on a phone neither page scrolls sideways", async ({ page }, info) => {
  const set = await editor(page, info);
  await set({
    agents: [
      {
        name: "a-very-long-agent-name-that-has-to-wrap",
        title: null,
        description: null,
        kind: "folder",
        state: "ready",
        suspend: false,
        deleting: false,
        managedBy: "dashboard",
        audience: ["agent.use:a-very-long-agent-name-that-has-to-wrap"],
        tags: [],
        conditions: [],
        configDigest: null,
      },
    ],
  });
  await page.setViewportSize({ width: 375, height: 700 });
  for (const [path, shown] of [
    ["/admin/access", "Who may use it"],
    ["/admin/access?agent=a-very-long-agent-name-that-has-to-wrap", "Roles"],
    ["/admin/deployment", "Version"],
  ] as const) {
    await page.goto(path);
    await expect(page.getByText(shown, { exact: true }).first()).toBeVisible();
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(wide, path).toBeLessThanOrEqual(0);
    await scan(page);
  }
});
