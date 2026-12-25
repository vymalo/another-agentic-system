import AxeBuilder from "@axe-core/playwright";
import { test as base, expect, type Page } from "@playwright/test";
import {
  animationsDone,
  badge,
  conversation,
  expectNoHorizontalScroll,
  MOCK_URL,
  THREAD_URL,
} from "./helpers";

/*
 * The network tier in the composer (ADR 0062, docs/api/network-tier-v1/8-roles-and-the-web.md), against
 * the mock: a chip of its own beside the access tier's, by the same rules (tier.spec.ts holds those of
 * the other axis in full). The mock lists the extension for no agent until a test says so.
 */

const ORIGIN = "http://127.0.0.1:3000";
const ALL = { tiers: ["offline", "allow-list", "open"], default: "open" };

/** Calls a hook of the mock for the test's own session. */
type Hook = (path: string, data?: unknown) => Promise<void>;

const test = base.extend<{ hook: Hook }>({
  hook: async ({ context, request }, use, info) => {
    const name = `e2e-network-${info.workerIndex}-${info.testId}-${info.repeatEachIndex}`;
    await context.addCookies([{ name: "mock-registry", value: name, url: ORIGIN }]);
    await use(async (path, data) => {
      const res = await request.post(
        `${MOCK_URL}/__mock/${path}${path.includes("?") ? "&" : "?"}session=${name}`,
        data === undefined ? {} : { data },
      );
      expect(res.ok()).toBe(true);
    });
  },
});

const box = (page: Page) => page.getByLabel("Message", { exact: true });
const chip = (page: Page) => page.getByRole("button", { name: /^Network:/ });
const menu = (page: Page) => page.getByRole("menu");
const items = (page: Page) => menu(page).getByRole("menuitemradio");
const badges = (page: Page) => conversation(page).locator('[data-slot="network-badge"]');

/** The `forwardedProps` of the runs the page posted, as they go out. */
function posted(page: Page) {
  const props: Record<string, unknown>[] = [];
  page.on("request", (r) => {
    if (r.method() === "POST" && r.url().includes("/rpc/procedure.runAgent"))
      props.push(r.postDataJSON().body.forwardedProps);
  });
  return props;
}

async function pick(page: Page, name: RegExp) {
  await chip(page).click();
  await items(page).filter({ hasText: name }).click();
  await expect(menu(page)).toBeHidden();
}

async function send(page: Page, text: string) {
  await box(page).fill(text);
  await page.getByRole("button", { name: "Send" }).click();
}

async function axeViolations(page: Page) {
  await animationsDone(page);
  const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
  return results.violations.filter((v) => v.impact === "serious" || v.impact === "critical");
}

test("an agent whose card lists nothing, or lists it badly, has no chip and gets no network tier", async ({
  page,
  hook,
}) => {
  await hook("network-tiers", { agent: "adam", params: { tiers: ["open"], default: "offline" } });
  const props = posted(page);
  await page.goto("/");
  await expect(box(page)).toBeVisible();
  await expect(chip(page)).toHaveCount(0);
  await send(page, "echo hi");
  await expect(page).toHaveURL(THREAD_URL);
  expect(props[0]).not.toHaveProperty("vymalo.networkTier");
  await expect(badge(page)).toHaveText("Done");
  await expect(badges(page)).toHaveCount(0);
});

test("a pick goes with each message beside the access tier's, the bubble says it, and the thread remembers it", async ({
  page,
  hook,
}) => {
  await hook("network-tiers", { agent: "adam", params: ALL });
  await hook("tiers", {
    agent: "adam",
    params: { tiers: ["plan", "edits", "auto"], default: "auto" },
  });
  const props = posted(page);
  await page.goto("/");
  await expect(chip(page)).toHaveAccessibleName("Network: Open network (the agent's default)");
  await expect(page.getByRole("button", { name: /^Access tier:/ })).toBeVisible();
  await chip(page).click();
  await expect(items(page)).toHaveText([
    /No network\s*What it runs reaches nothing/,
    /Allowed sites\s*Only the sites its operator allows/,
    /Open network\s*default\s*Any public site/,
  ]);
  await page.keyboard.press("Escape");
  await expect(menu(page)).toBeHidden();
  await pick(page, /No network/);
  await send(page, "echo look around");
  await expect(page).toHaveURL(THREAD_URL);
  await expect(badge(page)).toHaveText("Done");
  // one axis was picked: only that one is sent
  expect(props[0]?.["vymalo.networkTier"]).toBe("offline");
  expect(props[0]).not.toHaveProperty("vymalo.tier");
  await expect(badges(page)).toHaveText(["Sent under the network tier No network"]);
  await page.reload();
  await expect(badges(page)).toHaveCount(1);
  await expect(chip(page)).toHaveAccessibleName("Network: No network");
  await expectNoHorizontalScroll(page);
});

test("a capped person is offered no more than their role allows, and runs at the cap without a pick", async ({
  page,
  hook,
}) => {
  await hook("network-tiers", { agent: "adam", params: ALL });
  await hook("config?maxNetworkTier=allow-list");
  const props = posted(page);
  await page.goto("/");
  await expect(chip(page)).toHaveAccessibleName(
    "Network: Allowed sites (the most your role allows)",
  );
  await chip(page).click();
  await expect(items(page)).toHaveText([/No network/, /Allowed sites\s*default/]);
  await page.keyboard.press("Escape");
  await send(page, "echo hi");
  await expect(page).toHaveURL(THREAD_URL);
  await expect(badge(page)).toHaveText("Done");
  expect(props[0]).not.toHaveProperty("vymalo.networkTier");
  await page.reload();
  await expect(badges(page)).toHaveText(["Sent under the network tier Allowed sites"]);
});

test("a card that stops listing the tier before the send is refused, and the text stays", async ({
  page,
  hook,
}) => {
  await hook("network-tiers", { agent: "adam", params: ALL });
  await page.goto("/");
  await pick(page, /No network/);
  await hook("network-tiers", { agent: "adam", params: { tiers: ["open"], default: "open" } });
  await send(page, "echo secret work");
  await expect(page.getByText("this agent does not take the network tier 'offline'")).toBeVisible();
  await expect(box(page)).toHaveValue("echo secret work");
});

for (const scheme of ["light", "dark"] as const) {
  test.describe(`accessibility (${scheme})`, () => {
    test.use({ colorScheme: scheme, contextOptions: { reducedMotion: "reduce" } });

    test("axe: the chip, its menu and a badge have no serious violations", async ({
      page,
      hook,
    }) => {
      await hook("network-tiers", { agent: "adam", params: ALL });
      await page.goto("/");
      await chip(page).click();
      await expect(menu(page)).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
      await items(page).filter({ hasText: "No network" }).click();
      await send(page, "echo hi");
      await expect(page).toHaveURL(THREAD_URL);
      await expect(badge(page)).toHaveText("Done");
      await expect(badges(page)).toHaveCount(1);
      expect(await axeViolations(page)).toEqual([]);
    });
  });
}
