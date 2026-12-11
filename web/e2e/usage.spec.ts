import AxeBuilder from "@axe-core/playwright";
import { type APIRequestContext, expect, type Locator, type Page, test } from "@playwright/test";
import { uuidv7 } from "../src/lib/uuid";
import {
  animationsDone,
  badge,
  conversation,
  expectNoHorizontalScroll,
  MOCK_URL,
  startThread,
} from "./helpers";

/*
 * The token ring (ADR 0056, docs/api/usage-v1.md), against the mock's `usage*` scripts (mock/scripts.ts),
 * whose `model_usage` and `model_usage_total` events the mock projects as the orchestrator does
 * (`vymalo.usage`, `vymalo.usage_total`). The ring is a button beside Send: it fills with how full the
 * context of the agent's latest call is, amber from 80 %, red from 95 %, and opens the thread's totals
 * per model and what the agent and each sub-agent spent, apart. A thread with no usage has no ring.
 */

const ring = (page: Page) => page.getByRole("button", { name: /^Token usage:/ });
const details = (page: Page) => page.getByRole("dialog", { name: "Token usage" });

/** The row of a details table whose name is exactly `name`. */
const row = (page: Page, table: Locator, name: string) =>
  table.getByRole("row").filter({ has: page.getByText(name, { exact: true }) });

const threadOf = (page: Page) => new URL(page.url()).pathname.split("/").pop() ?? "";

async function release(page: Page, request: APIRequestContext) {
  const res = await request.post(`${MOCK_URL}/__mock/release?thread=${threadOf(page)}`);
  expect(res.status(), "the release of a held run").toBe(204);
}

test("the ring fills with the agent's last call and opens the totals per model and per agent", async ({
  page,
}) => {
  await startThread(page, "usage count the tokens");
  await expect(badge(page)).toHaveText("Done");
  await expect(conversation(page).getByText("Done.")).toBeVisible();

  // the agent's last call: 2,400 of 131,072 tokens, under 80 %
  await expect(ring(page)).toHaveAccessibleName(
    "Token usage: context 2 % full, 2,400 of 131,072 tokens",
  );
  await expect(ring(page)).toHaveAttribute("data-level", "normal");
  await expectNoHorizontalScroll(page);

  // the details, by the keyboard: the task's totals per model, and the agent and its sub-agent apart
  await ring(page).focus();
  await page.keyboard.press("Enter");
  await expect(details(page)).toBeVisible();
  const byModel = details(page).getByRole("table", { name: "This thread, by model" });
  const big = row(page, byModel, "glm-5.3");
  await expect(big).toContainText("openai");
  await expect(big).toContainText("3,600 in");
  await expect(big).toContainText("1,000 cached");
  await expect(big).toContainText("200 out");
  await expect(big).toContainText("20 reasoning");
  await expect(row(page, byModel, "glm-5.3-mini")).toContainText("600 in");
  const byWho = details(page).getByRole("table", { name: "By who spent it" });
  await expect(row(page, byWho, "Adam")).toContainText("Agent · 2 calls");
  await expect(row(page, byWho, "Adam")).toContainText("3,600 in");
  await expect(row(page, byWho, "Researcher")).toContainText("Sub-agent · 1 call");
  await expect(row(page, byWho, "Researcher")).toContainText("600 in");
  await expectNoHorizontalScroll(page);
  await page.keyboard.press("Escape");
  await expect(details(page)).toHaveCount(0);
  await expect(ring(page)).toBeFocused();

  // a reload replays the log: the same ring
  await page.reload();
  await expect(ring(page)).toHaveAccessibleName(
    "Token usage: context 2 % full, 2,400 of 131,072 tokens",
  );
});

test("the ring turns red from 95 % and has no fill for a call with no context window", async ({
  page,
}) => {
  await startThread(page, "usage-full fill it");
  await expect(badge(page)).toHaveText("Done");
  await expect(ring(page)).toHaveAttribute("data-level", "danger");
  await expect(ring(page)).toHaveAccessibleName(
    "Token usage: context 96 % full, 126,000 of 131,072 tokens",
  );

  await startThread(page, "usage-nowindow count it");
  await expect(badge(page)).toHaveText("Done");
  await expect(ring(page)).toHaveAttribute("data-level", "none");
  await expect(ring(page)).toHaveAccessibleName(
    "Token usage: last call 5,000 input tokens, no context window known",
  );
  await expect(ring(page).locator('[data-slot="usage-fill"]')).toHaveCount(0);
  // a ring with no fill still opens the totals
  await ring(page).click();
  await expect(details(page)).toContainText("its context window is not known");
  await expect(details(page).getByRole("table", { name: "This thread, by model" })).toContainText(
    "5,000 in",
  );
});

test("the ring moves while the agent works, and a thread with no usage has none", async ({
  page,
  request,
}) => {
  await startThread(page, "talk to me");
  await expect(badge(page)).toHaveText("Done");
  await expect(ring(page)).toHaveCount(0);

  await startThread(page, "usage-hold hold on");
  await expect(ring(page)).toHaveAttribute("data-level", "normal");
  await release(page, request);
  await expect(ring(page)).toHaveAttribute("data-level", "warn");
  await expect(ring(page)).toHaveAccessibleName(
    "Token usage: context 84 % full, 110,000 of 131,072 tokens",
  );
  await expect(badge(page)).toHaveText("Done");
});

test("the ring and its details have no accessibility violations", async ({ page }) => {
  await startThread(page, "usage count the tokens");
  await expect(badge(page)).toHaveText("Done");
  await ring(page).click();
  await expect(details(page)).toBeVisible();
  await animationsDone(page);
  const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
  const serious = results.violations.filter(
    (v) => v.impact === "serious" || v.impact === "critical",
  );
  expect(serious).toEqual([]);
});

/*
 * This conversation's month (ADR 0065 amended 2026-12-11, epic 338 slice 3): the ring's details also say what the
 * thread used in the UTC month and its share of the person's tokens, read from the caller's own breakdown
 * (`/api/me/usage/breakdown`, the mock's `POST /__mock/my-usage-breakdown`). Each test has a mock session of its own.
 */
const ORIGIN = "http://127.0.0.1:3000";

async function sessionOf(context: import("@playwright/test").BrowserContext) {
  const session = `usage-thread-${uuidv7()}`;
  await context.addCookies([{ name: "mock-registry", value: session, url: ORIGIN }]);
  return session;
}

async function setBreakdowns(session: string, answers: unknown) {
  const res = await fetch(`${MOCK_URL}/__mock/my-usage-breakdown?session=${session}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(answers),
  });
  expect(res.status).toBe(204);
}

const group = (over: Record<string, unknown>) => ({
  tasks: 1,
  inputTokens: 0,
  outputTokens: 0,
  totalTokens: 0,
  sandboxCommands: 0,
  sandboxMilliseconds: 0,
  unmeasuredTasks: 0,
  ...over,
});

/** A thread that has run, and the month's breakdown it is in: 12 % of 10,000 tokens, with a sandbox. */
async function threadWithMonth(page: Page, context: import("@playwright/test").BrowserContext) {
  const session = await sessionOf(context);
  await startThread(page, "usage count the tokens");
  await expect(badge(page)).toHaveText("Done");
  const id = threadOf(page);
  await setBreakdowns(session, {
    conversation: {
      month: "x",
      by: "conversation",
      more: false,
      groups: [
        group({ conversation: { id: "t-other", title: "Another" }, totalTokens: 8_800 }),
        group({
          conversation: { id, title: "This one" },
          tasks: 3,
          inputTokens: 800,
          outputTokens: 400,
          totalTokens: 1_200,
          sandboxCommands: 7,
          sandboxMilliseconds: 200_000,
        }),
      ],
    },
    kind: {
      month: "x",
      by: "kind",
      more: false,
      groups: [group({ kind: "agent", totalTokens: 10_000 })],
    },
  });
}

test("the details say what the conversation used this month and its share of it", async ({
  page,
  context,
}) => {
  await threadWithMonth(page, context);
  await ring(page).click();
  const month = details(page).getByRole("region", { name: "This conversation this month" });
  await expect(month).toContainText("12 % of your tokens this month");
  await expect(month).toContainText("1,200 (800 in, 400 out)");
  await expect(month).toContainText("3 min 20 s");
  await expect(month).toContainText("7 commands");
  // the ring's own tables are still there
  await expect(details(page).getByRole("table", { name: "This thread, by model" })).toBeVisible();
  await expectNoHorizontalScroll(page);
});

test("a conversation the month does not count says so", async ({ page, context }) => {
  await sessionOf(context);
  await startThread(page, "usage count the tokens");
  await expect(badge(page)).toHaveText("Done");
  await ring(page).click();
  await expect(details(page)).toContainText("Nothing of it is counted this month.");
});

for (const scheme of ["light", "dark"] as const) {
  test.describe(`${scheme} colours`, () => {
    test.use({ colorScheme: scheme, contextOptions: { reducedMotion: "reduce" } });
    test("the month in the details has no accessibility violations", async ({ page, context }) => {
      await threadWithMonth(page, context);
      await ring(page).click();
      await expect(details(page)).toContainText("of your tokens this month");
      await animationsDone(page);
      const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
      const serious = results.violations.filter(
        (v) => v.impact === "serious" || v.impact === "critical",
      );
      expect(serious).toEqual([]);
    });
  });
}
