import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, test } from "@playwright/test";
import {
  animationsDone,
  badge,
  conversation,
  expectNoHorizontalScroll,
  MOCK_URL,
  startThread,
} from "./helpers";

/*
 * The stepper of `questions/v1` (docs/api/questions-v1.md), against the mock's `questions` script (mock/scripts.ts,
 * `OFFSITE_SET`): a set of six questions, one of every kind. The person answers one at a time, reviews, and sends; or
 * chooses Not now; or is refused (a 422 on a named question, `POST /__mock/refuse-next-answer`) and sends again.
 */

const ASK = "questions plan the offsite";

const stepper = (page: Page) => page.getByRole("region", { name: "Questions from the agent" });
const prompt = (page: Page) => stepper(page).getByRole("heading", { level: 3 });
const next = (page: Page, name = "Next") => stepper(page).getByRole("button", { name }).click();
const threadId = (page: Page) => /\/threads\/([0-9a-f-]{36})$/.exec(page.url())?.[1] ?? "";

async function axeViolations(page: Page) {
  await animationsDone(page);
  const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
  return results.violations.filter((v) => v.impact === "serious" || v.impact === "critical");
}

/** Answers the questions the script asks and stops on the review. */
async function answerAll(page: Page) {
  await stepper(page).getByText("Hotel Framotel", { exact: true }).click();
  await next(page);
  await expect(prompt(page)).toContainText("What should the team do?");
  await stepper(page).getByText("Beach clean-up", { exact: true }).click();
  await stepper(page).getByText("Hike", { exact: true }).click();
  await next(page);
  await expect(prompt(page)).toHaveText("Which day?");
  await stepper(page).getByLabel("Which day?", { exact: true }).fill("2026-11-20");
  await next(page);
  await expect(prompt(page)).toHaveText("Budget per person");
  await stepper(page).getByLabel("Budget per person", { exact: true }).fill("45000");
  await next(page);
  await expect(prompt(page)).toContainText("Anything I should know?");
  await stepper(page)
    .getByRole("textbox", { name: "Anything I should know?" })
    .fill("Vegetarian lunch");
  await next(page);
  await expect(prompt(page)).toContainText("The guest list");
  await next(page, "Review");
  await expect(prompt(page)).toHaveText("Review your answers");
}

test("the person answers a set a step at a time, reviews it, and sends it", async ({ page }) => {
  await startThread(page, ASK);
  await expect(badge(page)).toHaveText("Your turn");
  await expect(stepper(page)).toContainText("Before I book the offsite");
  await expect(prompt(page)).toHaveText("Which venue?");
  await expect(stepper(page).getByRole("progressbar")).toHaveAttribute(
    "aria-valuetext",
    "Question 1 of 6",
  );
  // the recommended option is chosen at first; the box is not the answer to a set of the agent's own
  await expect(stepper(page).getByRole("radio", { name: /Ilomba Lodge/ })).toBeChecked();
  await expect(page.getByLabel("Message", { exact: true })).toBeDisabled();

  await answerAll(page);
  await expect(stepper(page)).toContainText("Hotel Framotel");
  await expect(stepper(page)).toContainText("Beach clean-up, Hike");
  await expect(stepper(page)).toContainText("45000 EUR");
  await expectNoHorizontalScroll(page);
  expect(await axeViolations(page)).toEqual([]);

  await next(page, "Submit answers");
  await expect(badge(page)).toHaveText("Done");
  await expect(stepper(page)).toHaveCount(0);
  await expect(conversation(page)).toContainText(
    "answered: venue=Hotel Framotel activities=Beach clean-up+Hike day=2026-11-20 budget=45000 notes=Vegetarian lunch",
  );
});

test("a question that needs an answer holds the person, in words, and Back keeps what was written", async ({
  page,
}) => {
  await startThread(page, ASK);
  await next(page);
  await expect(prompt(page)).toContainText("What should the team do?");
  await stepper(page).getByRole("button", { name: "Skip" }).click();
  await expect(prompt(page)).toHaveText("Which day?");
  await next(page);
  await expect(stepper(page).getByRole("alert")).toHaveText("This question needs an answer.");
  await stepper(page).getByLabel("Which day?", { exact: true }).fill("2026-12-30");
  await next(page);
  await expect(stepper(page).getByRole("alert")).toHaveText("The latest day is 2026-11-27.");
  expect(await axeViolations(page)).toEqual([]);
  await stepper(page).getByRole("button", { name: "Back" }).click();
  await stepper(page).getByRole("button", { name: "Back" }).click();
  await expect(prompt(page)).toHaveText("Which venue?");
  await expect(stepper(page).getByRole("radio", { name: /Ilomba Lodge/ })).toBeChecked();
});

test("an option shows the code it stands for, and a click on the code chooses it", async ({
  page,
}) => {
  await startThread(page, "questions-code make the download survive");
  await expect(prompt(page)).toHaveText("Which fix?");
  // the code is in its option, not in the question's words, which are for a client that cannot draw it
  await expect(stepper(page)).toContainText("Both stop the crash.");
  await expect(stepper(page)).not.toContainText("```");
  const code = stepper(page).locator('[data-slot="question-option-code"]');
  await expect(code).toHaveCount(2);
  await expect(stepper(page).getByRole("radio", { name: /Retry three times/ })).toBeChecked();
  // the option's label covers its tile, so the click lands on the label
  await code.getByText("render(fetch(url)?)").click({ force: true });
  await expect(stepper(page).getByRole("radio", { name: "Fail at once" })).toBeChecked();
  await expectNoHorizontalScroll(page);
  expect(await axeViolations(page)).toEqual([]);
  await stepper(page).getByRole("button", { name: "Submit answer" }).click();
  await expect(badge(page)).toHaveText("Done");
});

test("the keyboard alone answers a step: Tab to the options, Space to choose, Enter to go on", async ({
  page,
}) => {
  await startThread(page, ASK);
  await expect(prompt(page)).toHaveText("Which venue?");
  await stepper(page)
    .getByRole("radio", { name: /Hotel Framotel/ })
    .focus();
  await page.keyboard.press("Space");
  await expect(stepper(page).getByRole("radio", { name: /Hotel Framotel/ })).toBeChecked();
  await page.keyboard.press("Enter");
  // the new question takes the focus, so that a screen reader says it
  await expect(prompt(page)).toContainText("What should the team do?");
  await expect(prompt(page)).toBeFocused();
});

test("Not now sends {askId, skipped: true} and the run goes on", async ({ page }) => {
  await startThread(page, ASK);
  await stepper(page).getByRole("button", { name: "Not now" }).click();
  await expect(badge(page)).toHaveText("Done");
  await expect(conversation(page)).toContainText("answered: skipped");
});

test("a refusal is shown on the question it names, the answers are kept, and a fixed answer is sent", async ({
  page,
}) => {
  await startThread(page, ASK);
  await answerAll(page);
  const armed = await fetch(
    `${MOCK_URL}/__mock/refuse-next-answer?thread=${threadId(page)}&code=above_max&question=budget&detail=${encodeURIComponent("Above the most, 150 000")}`,
    { method: "POST" },
  );
  expect(armed.status).toBe(204);
  await next(page, "Submit answers");
  await expect(prompt(page)).toHaveText("Budget per person");
  await expect(stepper(page).getByRole("alert")).toHaveText("Above the most, 150 000");
  await expect(stepper(page).getByLabel("Budget per person", { exact: true })).toHaveValue("45000");
  expect(await axeViolations(page)).toEqual([]);
  await stepper(page).getByLabel("Budget per person", { exact: true }).fill("50000");
  await expect(stepper(page).getByRole("alert")).toHaveCount(0);
  await next(page);
  await next(page);
  await next(page, "Review");
  await next(page, "Submit answers");
  await expect(badge(page)).toHaveText("Done");
  await expect(conversation(page)).toContainText("budget=50000");
});

test("a wait with no set is one text question, answered in the stepper or in the box", async ({
  page,
}) => {
  await startThread(page, "ask pick a branch");
  await expect(prompt(page)).toHaveText("Your answer");
  await expect(stepper(page).getByRole("progressbar")).toHaveCount(0);
  await stepper(page).getByRole("textbox", { name: "Your answer" }).fill("main");
  await next(page, "Submit answer");
  await expect(badge(page)).toHaveText("Done");
  await expect(conversation(page)).toContainText("answered: main");
});

test("a wait a surface asks has no stand-in question: the surface answers it, or the box", async ({
  page,
}) => {
  await startThread(page, "choices now", "Reviewer");
  await expect(
    conversation(page).getByRole("region", { name: "Interface from reviewer" }),
  ).toBeVisible();
  await expect(badge(page)).toHaveText("Your turn");
  await expect(stepper(page)).toHaveCount(0);
  await expect(page.getByLabel("Message", { exact: true })).toBeEnabled();
});

test("the stepper has no serious accessibility violation in the dark scheme", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await startThread(page, ASK);
  await expect(prompt(page)).toHaveText("Which venue?");
  expect(await axeViolations(page)).toEqual([]);
});
