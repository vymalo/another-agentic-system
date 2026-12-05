import AxeBuilder from "@axe-core/playwright";
import { test as base, expect, type Page } from "@playwright/test";
import { uuidv7 } from "../src/lib/uuid";
import { animationsDone, conversation, expectNoHorizontalScroll, MOCK_URL } from "./helpers";

/*
 * The schedules page (issue #414), against the mock's `/api/schedules`: a person's own schedules, created with a cron and a
 * zone or with one instant, each refusal said beside its field, a link to the thread the first firing made, a delete behind
 * a confirmation, and, in that thread, the label on the message a schedule sent. A test has a session of its own
 * (`mock-registry`), so the specs beside it, which share the mock, do not see its schedules. Nothing fires by itself:
 * `POST /__mock/schedules/fire` is a firing.
 */

const ORIGIN = "http://127.0.0.1:3000";

const test = base.extend<{
  mock: {
    seed: (items: unknown[]) => Promise<void>;
    fire: (id: string) => Promise<string>;
    off: () => Promise<void>;
  };
}>({
  mock: async ({ context }, use) => {
    const session = `schedules-${uuidv7()}`;
    await context.addCookies([{ name: "mock-registry", value: session, url: ORIGIN }]);
    const cookie = { "Content-Type": "application/json", Cookie: `mock-registry=${session}` };
    await use({
      seed: async (items) => {
        const res = await fetch(`${MOCK_URL}/__mock/schedules?session=${session}`, {
          method: "POST",
          headers: cookie,
          body: JSON.stringify({ items }),
        });
        expect(res.status).toBe(204);
      },
      fire: async (id) => {
        const res = await fetch(`${MOCK_URL}/__mock/schedules/fire?id=${id}`, {
          method: "POST",
          headers: cookie,
        });
        expect(res.status).toBe(200);
        return ((await res.json()) as { threadId: string }).threadId;
      },
      off: async () => {
        const res = await fetch(`${MOCK_URL}/__mock/schedules?session=${session}`, {
          method: "POST",
          headers: cookie,
          body: JSON.stringify({ enabled: false }),
        });
        expect(res.status).toBe(204);
      },
    });
  },
});

const MONDAYS = { kind: "cron", cron: "0 9 * * mon", zone: "Europe/Paris" };
const items = [
  {
    id: "s-aaaaaaaaaaaa",
    agent: "adam",
    prompt: "Summarise the pull requests merged last week",
    timetable: MONDAYS,
    createdAt: "2026-12-01T10:00:00Z",
    nextDue: "2026-12-14T08:00:00Z",
  },
  {
    id: "s-bbbbbbbbbbbb",
    agent: "reviewer",
    prompt: "Check the dependency advisories",
    timetable: { kind: "at", at: "2026-12-03T07:30:00Z" },
    createdAt: "2026-12-01T10:05:00Z",
    lastFired: "2026-12-03T07:30:00Z",
    threadId: "00000000-0000-7000-8000-000000000000",
  },
];

const prompt = (page: Page) => page.getByLabel("Prompt");
const fieldError = (page: Page) => page.locator('[data-slot="field-error"]');
const rows = (page: Page) => page.locator('[data-slot="schedule-row"]');

test("creates a repeating schedule, lists it, and deletes it after a confirmation", async ({
  page,
  mock,
}) => {
  await mock.seed([]);
  await page.goto("/schedules");
  await expect(page.getByRole("heading", { level: 1, name: "My schedules" })).toBeVisible();
  await expect(page.getByText("You have no schedules yet.")).toBeVisible();

  await page.getByLabel("Agent", { exact: true }).selectOption("reviewer");
  await prompt(page).fill("Review the open pull requests");
  await page.getByLabel("Cron expression").fill("30 8 * * mon-fri");
  await page.getByLabel("Time zone").fill("Europe/Paris");
  await page.getByRole("button", { name: "Add schedule" }).click();

  await expect(page.getByText("Schedule added.")).toBeVisible();
  const row = rows(page);
  await expect(row).toHaveCount(1);
  await expect(row.getByRole("heading", { level: 3, name: "Reviewer" })).toBeVisible();
  await expect(row).toContainText("Review the open pull requests");
  await expect(row.locator('[data-slot="timetable"]')).toHaveText(
    "30 8 * * mon-fri (Europe/Paris)",
  );
  await expect(row.locator('[data-slot="next"]')).not.toBeEmpty();
  await expect(row).toContainText("No chat yet");
  await expect(page.getByRole("heading", { level: 2, name: /Your schedules/ })).toContainText(
    "1 of 50",
  );
  await expectNoHorizontalScroll(page);

  // it is still there after a reload: the server holds it
  await page.reload();
  await expect(rows(page)).toHaveCount(1);

  await rows(page).getByRole("button", { name: "Delete" }).click();
  const dialog = page.getByRole("alertdialog");
  await expect(dialog).toContainText("Reviewer will not be sent");
  await dialog.getByRole("button", { name: "Cancel" }).click();
  await expect(rows(page)).toHaveCount(1);

  await rows(page).getByRole("button", { name: "Delete" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Delete" }).click();
  await expect(rows(page)).toHaveCount(0);
  await expect(page.getByText("You have no schedules yet.")).toBeVisible();
});

test("creates a one-time schedule from a date and time", async ({ page, mock }) => {
  await mock.seed([]);
  await page.goto("/schedules");
  await prompt(page).fill("Remind me to cut the release");
  await page.getByRole("radio", { name: "Once" }).check();
  await page.getByLabel("Date and time").fill("2999-01-01T09:30");
  await page.getByRole("button", { name: "Add schedule" }).click();
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page).locator('[data-slot="timetable"]')).toContainText("Once, 1 Jan 2999");
});

test("a refusal of the server is said beside its field, and the form keeps what was typed", async ({
  page,
  mock,
}) => {
  await mock.seed([]);
  await page.goto("/schedules");
  await prompt(page).fill("go");
  // five fields, so the page sends it; 99 is not a minute, so the server refuses it
  await page.getByLabel("Cron expression").fill("99 9 * * *");
  await page.getByRole("button", { name: "Add schedule" }).click();
  const alert = fieldError(page);
  await expect(alert).toContainText("not a cron expression");
  const field = page.getByLabel("Cron expression");
  await expect(field).toHaveAttribute("aria-invalid", "true");
  await expect(field).toBeFocused();
  await expect(field).toHaveValue("99 9 * * *");
  await expect(prompt(page)).toHaveValue("go");

  // the zone, by the server too
  await field.fill("0 9 * * *");
  await page.getByLabel("Time zone").fill("Mars/Base");
  await page.getByRole("button", { name: "Add schedule" }).click();
  await expect(fieldError(page)).toContainText("time zone is not known");
  await expect(page.getByLabel("Time zone")).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByLabel("Time zone")).toBeFocused();

  // a cron that matches no day
  await page.getByLabel("Time zone").fill("UTC");
  await field.fill("0 0 30 2 *");
  await page.getByRole("button", { name: "Add schedule" }).click();
  await expect(fieldError(page)).toContainText("never fires");
  await expect(field).toBeFocused();
  await expect(rows(page)).toHaveCount(0);
});

test("an `at` that is past is said beside the date and time", async ({ page, mock }) => {
  await mock.seed([]);
  await page.goto("/schedules");
  await prompt(page).fill("go");
  await page.getByRole("radio", { name: "Once" }).check();
  // the page already sees a time in the past, and says so beside the field without asking
  await page.getByLabel("Date and time").fill("2001-01-01T09:30");
  await page.getByRole("button", { name: "Add schedule" }).click();
  await expect(fieldError(page)).toContainText("in the past");
  await expect(page.getByLabel("Date and time")).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByLabel("Date and time")).toBeFocused();
});

test("an empty prompt is said beside the prompt", async ({ page, mock }) => {
  await mock.seed([]);
  await page.goto("/schedules");
  await page.getByLabel("Cron expression").fill("0 9 * * *");
  await page.getByRole("button", { name: "Add schedule" }).click();
  await expect(fieldError(page)).toContainText("cannot be empty");
  await expect(prompt(page)).toBeFocused();
});

test("narrows the list to one agent", async ({ page, mock }) => {
  await mock.seed(items);
  await page.goto("/schedules");
  await expect(rows(page)).toHaveCount(2);
  await page.getByLabel("Show agent").selectOption("reviewer");
  await expect(rows(page)).toHaveCount(1);
  await expect(rows(page)).toContainText("Check the dependency advisories");
  // the count is the person's, whatever the filter
  await expect(page.getByRole("heading", { level: 2, name: /Your schedules/ })).toContainText(
    "2 of 50",
  );
  await page.getByLabel("Show agent").selectOption("");
  await expect(rows(page)).toHaveCount(2);
});

test("a schedule that has fired links to its chat, where the message it sent is labelled", async ({
  page,
  mock,
}) => {
  await mock.seed([items[0]]);
  await page.goto("/schedules");
  await expect(rows(page).getByRole("link", { name: /Open chat/ })).toHaveCount(0);
  const threadId = await mock.fire("s-aaaaaaaaaaaa");

  // the list is read again when the window regains focus: a firing shows without a reload
  await page.reload();
  const link = rows(page).getByRole("link", { name: /Open chat/ });
  await expect(link).toHaveAttribute("href", `/threads/${threadId}`);
  await expect(rows(page).locator('[data-slot="last"]')).not.toBeEmpty();
  await link.click();
  await expect(page).toHaveURL(new RegExp(`/threads/${threadId}$`));
  await expect(
    conversation(page).getByText("Summarise the pull requests merged last week"),
  ).toBeVisible();
  const badge = page.locator('[data-slot="origin-badge"]');
  await expect(badge).toHaveCount(1);
  await expect(badge).toContainText("Scheduled");
  // the answer is the agent's, with no label
  await expect(
    conversation(page).getByText("this is the answer to the scheduled prompt"),
  ).toBeVisible();
});

test("a message the person typed has no label", async ({ page }) => {
  await page.goto("/");
  await page.getByLabel("Message", { exact: true }).fill("Fix the typo in the README");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(conversation(page).getByText("Fix the typo in the README")).toBeVisible();
  await expect(page.locator('[data-slot="origin-badge"]')).toHaveCount(0);
});

test("a deployment without schedules says so", async ({ page, mock }) => {
  await mock.off();
  await page.goto("/schedules");
  await expect(page.getByText("This deployment does not offer schedules.")).toBeVisible();
  await expect(page.getByRole("button", { name: "Add schedule" })).toHaveCount(0);
});

test("the account menu leads to it, and Back to chat leads home", async ({
  page,
  isMobile,
  mock,
}) => {
  await mock.seed(items);
  await page.goto("/");
  if (isMobile) {
    await page.getByRole("button", { name: "Threads", exact: true }).click();
    await expect(page.getByRole("dialog", { name: "Threads" })).toBeVisible();
  }
  await page.getByRole("button", { name: /^Account: / }).click();
  await page.getByRole("menuitem", { name: "My schedules" }).click();
  await expect(page).toHaveURL(/\/schedules$/);
  await expect(rows(page)).toHaveCount(2);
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

    test("axe: the list, the form with a refusal and the delete dialog have no serious violations", async ({
      page,
      mock,
    }) => {
      await mock.seed(items);
      await page.goto("/schedules");
      await expect(rows(page)).toHaveCount(2);
      expect(await serious(page)).toEqual([]);
      await page.getByRole("button", { name: "Add a schedule" }).click();
      await prompt(page).fill("go");
      await page.getByLabel("Cron expression").fill("99 9 * * *");
      await page.getByRole("button", { name: "Add schedule" }).click();
      await expect(fieldError(page)).toBeVisible();
      expect(await serious(page)).toEqual([]);
      await rows(page).first().getByRole("button", { name: "Delete" }).click();
      await expect(page.getByRole("alertdialog")).toBeVisible();
      expect(await serious(page)).toEqual([]);
    });
  });
}
