import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, test } from "@playwright/test";
import {
  animationsDone,
  aPerson,
  badge,
  expectNoHorizontalScroll,
  MOCK_URL,
  type Person,
} from "./helpers";

/*
 * A team's thread (ADR 0074), against the mock: the hand-off card and the checkpoint card a member's ask makes
 * (`vymalo.handoff`, `vymalo.checkpoint`), the answers through `decideHandoff` and `decideCheckpoint`, and the preset picker of a
 * new chat. The mock seeds a team thread with a hand-off or a checkpoint that waits (`POST /__mock/team-thread`, "Nothing of the
 * mock writes these events by itself, as nothing of the orchestrator does yet") and applies the answer to the log the way the
 * orchestrator does, so a reload is a replay of what the answer wrote. A member's words are plain text.
 */

async function teamThread(person: Person, body: Record<string, unknown> = {}) {
  const res = await fetch(`${MOCK_URL}/__mock/team-thread?session=${person.cookie.split("=")[1]}`, {
    method: "POST",
    headers: { "Content-Type": "application/json", Cookie: person.cookie },
    body: JSON.stringify(body),
  });
  expect(res.status).toBe(201);
  return (await res.json()) as { threadId: string; proposal: number; checkpoint?: number };
}

const handoff = (page: Page) => page.locator('[data-slot="handoff-card"]');
const checkpoint = (page: Page) => page.locator('[data-slot="checkpoint-card"]');

test("a hand-off that waits is a card with the member's note as text and four answers", async ({
  page,
}, info) => {
  const person = await aPerson(page, info);
  const { threadId } = await teamThread(person, {
    note: "take the parser, then report <b>done</b> and [open](https://example.com)",
    autoAfter: 600,
    expiresAfter: 1800,
  });
  await page.goto(`/threads/${threadId}`);
  const card = handoff(page);
  await expect(card).toBeVisible();
  await expect(card).toContainText("@lead hands off to @a, @b");
  // plain text: no element came out of the member's words
  await expect(card.locator('[data-slot="handoff-note"]')).toHaveText(
    "take the parser, then report <b>done</b> and [open](https://example.com)",
  );
  await expect(card.locator("b, a")).toHaveCount(0);
  await expect(card.locator('[data-slot="handoff-timers"]')).toContainText("Goes on by itself in");
  await expect(card.locator('[data-slot="handoff-timers"]')).toContainText("Expires in");
  for (const name of ["Approve", "Edit", "Redirect", "Stop"]) {
    await expect(card.getByRole("button", { name })).toBeVisible();
  }
  await expectNoHorizontalScroll(page);
  const results = await new AxeBuilder({ page }).include('[data-slot="handoff-card"]').analyze();
  expect(results.violations).toEqual([]);
});

test("approving ends the card with the words of how it ended, and a reload says the same", async ({
  page,
}, info) => {
  const person = await aPerson(page, info);
  const { threadId } = await teamThread(person);
  await page.goto(`/threads/${threadId}`);
  await handoff(page).getByRole("button", { name: "Approve" }).click();
  const outcome = handoff(page).locator('[data-slot="handoff-outcome"]');
  await expect(outcome).toHaveText("You approved the hand-off to @a, @b");
  await expect(handoff(page).getByRole("button", { name: "Approve" })).toHaveCount(0);
  await expect(badge(page)).not.toHaveText(/Your turn/);
  await page.reload();
  await expect(handoff(page).locator('[data-slot="handoff-outcome"]')).toHaveText(
    "You approved the hand-off to @a, @b",
  );
  await expect(handoff(page)).toHaveCount(1);
});

test("an edit sends the person's note and the card says it was edited", async ({ page }, info) => {
  const person = await aPerson(page, info);
  const { threadId } = await teamThread(person);
  await page.goto(`/threads/${threadId}`);
  await handoff(page).getByRole("button", { name: "Edit" }).click();
  await handoff(page).getByLabel("The note the members are given").fill("only the parser");
  await handoff(page).getByRole("button", { name: "Send edited note" }).click();
  await expect(handoff(page).locator('[data-slot="handoff-outcome"]')).toHaveText(
    "You edited the note and sent the hand-off to @a, @b",
  );
  await expect(handoff(page).locator('[data-slot="handoff-note"]')).toHaveText("only the parser");
});

test("a redirect is picked from the team's members, and goes to the one picked", async ({
  page,
}, info) => {
  const person = await aPerson(page, info);
  const { threadId } = await teamThread(person, { members: ["lead", "a", "b", "reviewer"] });
  await page.goto(`/threads/${threadId}`);
  await handoff(page).getByRole("button", { name: "Redirect" }).click();
  const picker = handoff(page).getByRole("group", { name: "Send it to these members instead" });
  // a stranger cannot be picked, and neither can the member that handed off
  await expect(picker.getByRole("checkbox", { name: /@stranger/ })).toHaveCount(0);
  await expect(picker.getByRole("checkbox", { name: /@lead/ })).toHaveCount(0);
  await expect(handoff(page).getByRole("button", { name: "Redirect" })).toBeDisabled();
  await picker.getByRole("checkbox", { name: /@reviewer/ }).check();
  await handoff(page).getByRole("button", { name: "Redirect" }).click();
  await expect(handoff(page).locator('[data-slot="handoff-outcome"]')).toHaveText(
    "You sent the hand-off to @reviewer instead",
  );
});

test("a stop gives the floor back to the person", async ({ page }, info) => {
  const person = await aPerson(page, info);
  const { threadId } = await teamThread(person);
  await page.goto(`/threads/${threadId}`);
  await handoff(page).getByRole("button", { name: "Stop" }).click();
  await expect(handoff(page).locator('[data-slot="handoff-outcome"]')).toContainText("You stopped");
});

test("a checkpoint is a card with the member's reason as text and one answer, Continue", async ({
  page,
}, info) => {
  const person = await aPerson(page, info);
  const { threadId } = await teamThread(person, { checkpoint: "the schema changed, <i>look</i>" });
  await page.goto(`/threads/${threadId}`);
  const card = checkpoint(page);
  await expect(card).toContainText("@lead asked for a checkpoint");
  await expect(card.locator('[data-slot="checkpoint-reason"]')).toHaveText(
    "the schema changed, <i>look</i>",
  );
  await expect(card.locator("i")).toHaveCount(0);
  const results = await new AxeBuilder({ page }).include('[data-slot="checkpoint-card"]').analyze();
  expect(results.violations).toEqual([]);
  await card.getByRole("button", { name: "Continue" }).click();
  await expect(card.locator('[data-slot="checkpoint-outcome"]')).toContainText("You continued");
  await expect(card.getByRole("button", { name: "Continue" })).toHaveCount(0);
});

test("a new chat offers the person's presets, and none when they have none", async ({
  page,
}, info) => {
  const person = await aPerson(page, info);
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Tools" })).toBeVisible();
  await expect(page.getByRole("button", { name: /^Team:/ })).toHaveCount(0);
  const session = person.cookie.split("=")[1];
  const res = await fetch(`${MOCK_URL}/__mock/teams?session=${session}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({
      items: [
        {
          name: "docs-crew",
          title: "Docs crew",
          lead: "writer",
          members: [
            { name: "writer", target: { agentId: "adam" }, role: "Drafts the page" },
            { name: "checker", target: { agentId: "reviewer" }, role: "Checks every claim" },
          ],
          charter: "",
          maxHandoffs: 6,
          pushTokens: 24_000,
        },
      ],
    }),
  });
  expect(res.status).toBe(204);
  await page.goto("/");
  const picker = page.getByRole("button", { name: "Team: none" });
  await picker.click();
  await page.getByRole("menuitemradio", { name: /Docs crew/ }).click();
  await expect(page.getByRole("button", { name: "Team: Docs crew" })).toBeVisible();
  await page.getByRole("textbox", { name: "Message" }).fill("echo with a team");
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page).toHaveURL(/\/threads\/[0-9a-f-]{36}$/);
});

test("a member that failed has its reason quoted as its own words, and a hostile one is only text", async ({
  page,
}, info) => {
  const person = await aPerson(page, info);
  const { threadId } = await teamThread(person, {
    failed: `out of quota <img src=x onerror="alert(1)"> **not bold** ${"long ".repeat(150)}`,
  });
  await page.goto(`/threads/${threadId}`);
  const quote = page.locator('[data-slot="member-reason"]');
  await expect(quote).toBeVisible();
  await expect(quote.locator("figcaption")).toHaveText("@lead said:");
  await expect(quote.locator("blockquote")).toContainText('<img src=x onerror="alert(1)">');
  await expect(quote.locator("img, strong")).toHaveCount(0);
  await quote.getByText("Show details").click();
  await animationsDone(page);
  await expectNoHorizontalScroll(page);
  const scan = await new AxeBuilder({ page }).include('[data-slot="error-callout"]').analyze();
  expect(scan.violations).toEqual([]);
});

test("a member that failed without a reason adds no quote", async ({ page }, info) => {
  const person = await aPerson(page, info);
  const { threadId } = await teamThread(person, { failed: null });
  await page.goto(`/threads/${threadId}`);
  await expect(page.locator('[data-slot="error-callout"]')).toHaveCount(1);
  await expect(page.locator('[data-slot="member-reason"]')).toHaveCount(0);
});
