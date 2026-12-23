import { type BrowserContext, expect, type Page, test } from "@playwright/test";
import { uuidv7 } from "../src/lib/uuid";
import {
  agentPicker,
  animationsDone,
  aPerson,
  badge,
  chooseAgent,
  conversation,
  forkThread,
  hideActivity,
  MOCK_URL,
  makeThread,
  openAgentMenu,
  openThreadList,
  panel,
  panelTab,
  panelToggle,
  rowMenuButton,
  rowOf,
  showActivity,
  startThread,
  turnSections,
  turnSummaries,
} from "./helpers";
import { rest } from "./rpc";

/*
 * `pnpm screens`: the screenshots of every state a person meets, for both color schemes, on a
 * desktop (1440×900) and a phone (390×844), written to e2e/__screens__/<device>-<scheme>-<state>.png.
 * They are for reading, not asserting: each waits for its state, then takes the viewport. The
 * scenarios are the mock's coder scripts (mock/scripts.ts, `Fix …`, `Make …` and so on).
 */

const DIR = "e2e/__screens__";

/**
 * The instant the dates in a still read: noon UTC, so the day is the same in every zone a runner may have. A screen that
 * shows a date the run made (a hit's day, the current month) would otherwise change its text, and its width, every day.
 */
const PINNED_AT = "2026-12-03T12:00:00.000Z";

/** Rewrites the `at` of every message hit that `searchThreads` answers to {@link PINNED_AT}; the rest of the answer is untouched. */
async function pinSearchDates(page: Page) {
  await page.route("**/rpc/procedure.searchThreads", async (route) => {
    const response = await route.fetch();
    if (!response.ok()) return route.fulfill({ response });
    const body = await response.json();
    for (const thread of body.results ?? []) {
      for (const hit of thread.hits ?? []) if (hit.at !== undefined) hit.at = PINNED_AT;
    }
    return route.fulfill({ response, json: body });
  });
}

// each color scheme of each device starts from an empty mock, so its sidebar holds the threads of
// its own scenarios, as many in the dark shots as in the light ones (a doc shows the pair)
async function resetMock() {
  await fetch(`${MOCK_URL}/__mock/reset`, { method: "POST" });
}

/**
 * Scrolls the transcript so that an element is at its top, once the element has stopped moving. An image takes its height when it
 * decodes, and a text above it can wrap one line later: a scroll to the place the element has at that moment lands a pixel or four
 * from where the next draw's lands, and a still of it is not the same twice. The page-side function takes no closure.
 */
async function scrollToStart(el: Element): Promise<void> {
  const viewport = el.closest('[data-slot="aui_thread-viewport"]');
  let last = Number.NaN;
  let same = 0;
  for (let frame = 0; frame < 600 && same < 30; frame += 1) {
    await new Promise((resolve) => requestAnimationFrame(() => resolve(null)));
    const at = el.getBoundingClientRect().top + (viewport?.scrollTop ?? 0);
    same = at === last ? same + 1 : 0;
    last = at;
  }
  el.scrollIntoView({ block: "start" });
}

async function shot(page: Page, name: string, { hovering = false, full = false } = {}) {
  const device = test.info().project.name;
  const dark = await page.evaluate(() => matchMedia("(prefers-color-scheme: dark)").matches);
  const scheme = dark ? "dark" : "light";
  // the caret and the scroll-to-bottom button's fade are noise in a still
  // (a still of something the pointer is resting on keeps the pointer there)
  if (!hovering) await page.mouse.move(0, 0);
  // A still is only reproducible when the page has stopped moving: the fonts are in, every animation and transition
  // has finished (a dialog, a menu, a panel still opening is the common case), and two frames have been painted since.
  // A fixed wait was tried and is not enough on a slower runner: at 250 ms `tools-add-form`'s card corner differed
  // between runs by one level, and at 500 ms a CI draw still differed from a local one on 38 images (ANR-1004).
  await page.evaluate(() => document.fonts.ready);
  await page.evaluate(async () => {
    for (let round = 0; round < 20; round += 1) {
      // an endless animation (a spinner, a pulse) never finishes: the screenshot's `animations: "disabled"` freezes it,
      // so waiting on it would hang the still instead
      const running = document
        .getAnimations()
        .filter(
          (a) =>
            a.playState === "running" &&
            a.effect?.getComputedTiming().iterations !== Number.POSITIVE_INFINITY,
        );
      if (running.length === 0) break;
      await Promise.all(running.map((a) => a.finished.catch(() => undefined)));
    }
    await new Promise((resolve) =>
      requestAnimationFrame(() => requestAnimationFrame(() => resolve(null))),
    );
  });
  // The transcript is still settling after a scroll to a card or a picture: an image takes its height when it decodes, and the
  // scroll position follows by a pixel or four, a different one in each draw. Wait until the transcript's scroll position and
  // the heights of the page have been the same for thirty frames in a row.
  await page.evaluate(async () => {
    const viewport = document.querySelector('[data-slot="aui_thread-viewport"]');
    let last = "";
    let same = 0;
    for (let frame = 0; frame < 600 && same < 30; frame += 1) {
      await new Promise((resolve) => requestAnimationFrame(() => resolve(null)));
      const key = [
        viewport?.scrollTop,
        viewport?.scrollHeight,
        document.documentElement.scrollHeight,
      ].join();
      same = key === last ? same + 1 : 0;
      last = key;
    }
  });
  await page.waitForTimeout(250);
  // The screenshot's own `animations: "disabled"` would act at the instant of capture, and on a slow runner the capture
  // can come before the page has repainted (`mobile-light-follow-up`: the text of a turn that has just replaced the
  // optimistic one, about 5 % lighter in ink). So the endless animations are cancelled here, two frames are let to
  // paint, and the finished one-shot ones, which hold their end state (a `turn-in` fill), are left as they are: the
  // committed stills are of that state, and cancelling them changed a later still by a pixel (`description-open`).
  await page.evaluate(async () => {
    for (const a of document.getAnimations()) {
      if (a.effect?.getComputedTiming().iterations === Number.POSITIVE_INFINITY) a.cancel();
    }
    await new Promise((resolve) =>
      requestAnimationFrame(() => requestAnimationFrame(() => resolve(null))),
    );
  });
  // A scroll position is fractional when the content's height is, and a glyph drawn at a fractional offset is one
  // rasterisation step away from the next run's: a still is of a whole-pixel scroll position.
  await page.evaluate(() => {
    for (const el of [document.scrollingElement, ...document.querySelectorAll("*")]) {
      if (!el) continue;
      if (el.scrollTop % 1 !== 0) el.scrollTop = Math.round(el.scrollTop);
      if (el.scrollLeft % 1 !== 0) el.scrollLeft = Math.round(el.scrollLeft);
    }
  });
  // a page that scrolled itself (the document, not the chat) is a still with its header cut off
  expect(await page.evaluate(() => document.scrollingElement?.scrollTop ?? 0)).toBe(0);
  await page.screenshot({
    path: `${DIR}/${device}-${scheme}-${name}.png`,
    animations: "allow",
    fullPage: full,
    caret: "hide",
    // one pixel per CSS pixel keeps the files small; the phone renders at 2x and is scaled down
    scale: "css",
  });
}

/**
 * The turn as the log has it. While a job runs the conversation draws an optimistic turn (`data-turn-id`
 * `__optimistic__…`); when the job ends the log's turn takes its place under another id, and everything inside it
 * is mounted again (a graph drawn again, the cards and the answer new elements). The badge says Done in the same
 * commit, so a locator resolved on Done can still hold the old turn's element when it is detached
 * ("Element is not attached to the DOM", ANR-1004). Scroll to or shoot only what is inside the log's own turn.
 */
async function finalTurn(page: Page) {
  const turn = conversation(page).locator(
    '[data-slot="agent-turn"]:not([data-turn-id^="__optimistic__"])',
  );
  await expect(turn).toHaveCount(1);
  return turn;
}

async function send(page: Page, text: string) {
  await page.getByLabel("Message", { exact: true }).fill(text);
  await page.getByRole("button", { name: "Send" }).click();
}

for (const scheme of ["light", "dark"] as const) {
  test.describe(scheme, () => {
    test.use({ colorScheme: scheme });
    test.beforeAll(resetMock);

    test("empty thread", async ({ page }) => {
      await page.goto("/");
      await expect(agentPicker(page)).toBeVisible();
      await shot(page, "empty-thread");
    });

    test("starting", async ({ page }) => {
      await startThread(page, "Upgrade the dependencies to their latest minor versions");
      await expect(badge(page)).toBeVisible();
      await page.waitForTimeout(600);
      await shot(page, "starting");
      await page.getByRole("button", { name: "Stop" }).click();
      await expect(badge(page)).toHaveText("Stopped");
    });

    test("agent working", async ({ page }) => {
      await startThread(page, "Refactor the session store behind a trait");
      await expect(conversation(page).getByText("cargo test -p auth login::")).toBeVisible();
      await shot(page, "agent-working");
      await page.getByRole("button", { name: "Stop" }).click();
      await expect(badge(page)).toHaveText("Stopped");
    });

    test("reply writing", async ({ page }) => {
      // the words of the reply as the agent writes them: a draft after the turn's parts, with its caret
      await startThread(page, "Write the plan for the login redirect");
      const draft = conversation(page).locator('[data-slot="agent-draft"]');
      await expect(draft).toContainText("fix the off-by-one in the loop"); // the last piece the mock writes
      await shot(page, "reply-writing");
      await page.getByRole("button", { name: "Stop" }).click();
      await expect(badge(page)).toHaveText("Stopped");
    });

    test("your turn", async ({ page }) => {
      await startThread(page, "Deploy the new login page");
      await expect(badge(page)).toHaveText("Your turn");
      await shot(page, "your-turn");
    });

    test("done with a pull request", async ({ page }) => {
      await startThread(page, "Fix the redirect loop after signing in");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await shot(page, "done-pull-request");
      await (await finalTurn(page)).getByText("I fixed the redirect loop").scrollIntoViewIfNeeded();
      await shot(page, "done-answer");
    });

    test("follow-up after done", async ({ page }) => {
      await startThread(page, "Fix the redirect loop after signing in");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await send(page, "Also add an entry to the changelog");
      await expect(conversation(page).getByText("Added a changelog entry")).toBeVisible({
        timeout: 20_000,
      });
      await expect(badge(page)).toHaveText("Done");
      await shot(page, "follow-up");
    });

    test("rework with failed checks", async ({ page }) => {
      test.setTimeout(60_000);
      await startThread(page, "Make sessions expire after 30 idle minutes");
      await expect(badge(page)).toHaveText("Done", { timeout: 30_000 });
      await shot(page, "rework-done");
      // the rework is a step of the turn: the panel's (a sheet on a phone)
      const tab = await showActivity(page);
      await tab.getByText(/trying again/).scrollIntoViewIfNeeded();
      await shot(page, "rework");
    });

    test("error", async ({ page }) => {
      await startThread(page, "Migrate the legacy repository to the new CI");
      await expect(badge(page)).toHaveText("Failed", { timeout: 20_000 });
      await shot(page, "error");
    });

    test("agent menu", async ({ page }) => {
      await page.goto("/");
      await openAgentMenu(page);
      await expect(page.getByRole("menuitemradio", { name: /^production/ })).toBeChecked();
      await shot(page, "agent-menu");
    });

    test("tools picker", async ({ page }) => {
      // the servers the deployment offers for the coder, two of them attached to the chat that is about to start
      await page.goto("/");
      await expect(agentPicker(page)).toBeVisible();
      await page.getByRole("button", { name: "Tools", exact: true }).click();
      await page.getByRole("menuitemcheckbox", { name: /^Web search/ }).click();
      await page.getByRole("menuitemcheckbox", { name: /^Team docs/ }).click();
      await expect(page.getByRole("menuitemcheckbox", { name: /^Team docs/ })).toBeChecked();
      await shot(page, "tools-picker");
    });

    test("tools on the steps", async ({ page }) => {
      // a chat that started with two servers: the line that says so, and in Activity each call with its server's icon
      await page.goto("/");
      await page.getByRole("button", { name: "Tools", exact: true }).click();
      await page.getByRole("menuitemcheckbox", { name: /^Web search/ }).click();
      await page.getByRole("menuitemcheckbox", { name: /^Team docs/ }).click();
      await page.keyboard.press("Escape");
      await send(page, "relay please");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await expect(page.locator('[data-slot="tools-line"]')).toHaveText(
        "Team docs and Web search attached",
      );
      await showActivity(page);
      await expect(
        turnSections(page).first().locator('img[data-slot="step-server-icon"]'),
      ).toHaveCount(2);
      await shot(page, "tools-steps");
    });

    test("agent menu on a thread", async ({ page }) => {
      await startThread(page, "Fix the redirect loop after signing in");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await openAgentMenu(page);
      await expect(page.getByRole("group", { name: "Agents" })).toBeVisible();
      await expect(page.getByText(/A chat keeps its agent\./)).toBeVisible();
      await shot(page, "agent-menu-thread");
    });

    test("continue with another agent", async ({ page }) => {
      // choosing another agent on a thread is a fork: the question, before anything is made
      await startThread(page, "Fix the redirect loop after signing in");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await chooseAgent(page, "Reviewer");
      await expect(page.getByRole("alertdialog")).toBeVisible();
      await shot(page, "fork-continue");
      await page.getByRole("button", { name: "Cancel" }).click();
    });

    test("fork", async ({ page }) => {
      // "Fork from here" under the coder's answer: the new chat opens with the conversation as it
      // was, the divider that says where it was forked from, and its row in the list
      await startThread(page, "Fix the redirect loop after signing in");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await conversation(page).getByRole("button", { name: "Fork from here" }).click();
      await expect(conversation(page).locator('[data-slot="fork-divider"]')).toBeVisible();
      await expect(badge(page)).toHaveText("Done");
      await conversation(page).locator('[data-slot="fork-divider"]').scrollIntoViewIfNeeded();
      await shot(page, "fork");
    });

    test("cards and a graph, with the panel", async ({ page }) => {
      // the answer of words, three cards and a drawn graph, in the narrower column the panel leaves
      await startThread(page, "cards-mermaid please", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      const turn = await finalTurn(page);
      const graph = turn.locator('[data-slot="mermaid-image"]');
      await expect(graph).toBeVisible();
      await graph.scrollIntoViewIfNeeded();
      await shot(page, "cards-mermaid");
      // the answer is taller than the screen: the cards (their heading at the top) are above the graph
      await turn
        .getByRole("heading", { name: "Three ways to keep a session" })
        .scrollIntoViewIfNeeded();
      await shot(page, "cards");
    });

    test("panel", async ({ page }) => {
      // beside the chat on a desktop (open by itself on a wide window), a sheet from the bottom on a phone
      await startThread(page, "sources the login redirect");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      if ((await panelToggle(page).getAttribute("aria-expanded")) !== "true") {
        await panelToggle(page).click();
      }
      await expect(panel(page)).toBeVisible();
      await shot(page, "panel-activity");
      await panelTab(page, "Sources").click();
      await expect(panel(page).getByRole("region", { name: "Links" })).toBeVisible();
      await shot(page, "panel-sources");
    });

    test("steps: a delegation to OpenCode, one line in the chat and the tree in the panel", async ({
      page,
    }) => {
      test.setTimeout(60_000);
      await startThread(page, "Delegate the login fix to OpenCode");
      await expect(badge(page)).toHaveText("Done", { timeout: 30_000 });
      await expect(turnSummaries(page)).toHaveCount(1);
      // the conversation: the line, the answer, the pull request (the panel docked beside it on a desktop)
      await shot(page, "steps-chat");
      await turnSummaries(page).click();
      const turn = turnSections(page).first();
      await expect(turn.getByRole("heading", { level: 3 })).toBeFocused();
      await shot(page, "steps-collapsed");
      await turn.getByRole("button", { name: /^OpenCode/ }).click();
      await expect(turn.getByRole("list", { name: "Steps of OpenCode" })).toBeVisible();
      await shot(page, "steps-opened");
      await turn.getByRole("button", { name: /^Show 10 more steps of OpenCode/ }).click();
      await expect(
        turn.getByRole("list", { name: "Steps of OpenCode" }).getByRole("listitem"),
      ).toHaveCount(13);
      await shot(page, "steps-more");
    });

    test("step input and output: a tool step opened, and the one that failed", async ({ page }) => {
      test.setTimeout(60_000);
      await startThread(page, "steps-io please");
      await expect(badge(page)).toHaveText("Done", { timeout: 30_000 });
      await expect(turnSummaries(page)).toHaveCount(1);
      await showActivity(page);
      const turn = turnSections(page).first();
      const search = turn.getByRole("button", {
        name: /^Web search from search Stephane Segning$/,
      });
      await search.click();
      await expect(turn.locator('[data-slot="step-output"]').first()).toBeVisible();
      await turn.getByRole("button", { name: /^Failed: Command failed/ }).click();
      await expect(turn.getByRole("heading", { name: "Error" })).toBeVisible();
      // the sheet of a phone covers the chat, so the still is of the panel on both devices
      await shot(page, "step-io");
    });

    test("working text: one answer in the chat, what was said on the way in Activity", async ({
      page,
    }) => {
      test.setTimeout(60_000);
      await startThread(page, "Draw a picture in Node.js and show me the export");
      await expect(badge(page)).toHaveText("Done", { timeout: 30_000 });
      await expect(conversation(page).getByText("What the drawing holds")).toBeVisible();
      // the chat holds the surface and the answer; the sentences said before each tool call are not there
      await expect(conversation(page).locator('[data-slot="agent-message"]')).toHaveCount(1);
      // from the top of the turn: its line, the surface, the answer
      await conversation(page).locator('[data-slot="turn-header"]').first().evaluate(scrollToStart);
      await shot(page, "working");
      // the sheet of a phone covers the chat, so the still is of the panel on both devices
      const tab = await showActivity(page);
      await expect(tab.locator('li[data-kind="note"]')).toHaveCount(6);
      await shot(page, "working-activity");
    });

    test("working text while the agent works: its last sentence is a quiet line", async ({
      page,
    }) => {
      test.setTimeout(60_000);
      await startThread(page, "Sketch a picture in Node.js and show me the export");
      await expect(conversation(page).locator('[data-slot="turn-ticker"]')).toHaveText(
        "All 7 tests pass. Now I'll export the drawing.",
        { timeout: 30_000 },
      );
      await expect(conversation(page).locator('[data-slot="agent-message"]')).toHaveCount(0);
      await shot(page, "working-running");
      await page.getByRole("button", { name: "Stop" }).click();
      await expect(badge(page)).toHaveText("Stopped");
    });

    test("steps while the agent works", async ({ page }) => {
      await startThread(page, "Investigate the login redirect");
      await expect(turnSummaries(page)).toContainText("Running cargo test -p auth");
      await expect(turnSummaries(page).locator('[data-glyph="spinner"]')).toBeVisible();
      await page.waitForTimeout(400);
      await shot(page, "steps-running");
      if (await panelToggle(page).isVisible()) {
        if ((await panelToggle(page).getAttribute("aria-expanded")) !== "true") {
          await panelToggle(page).click();
        }
        await expect(panel(page)).toBeVisible();
        await expect(turnSections(page).first()).toBeVisible();
        await shot(page, "steps-running-panel");
        if (await page.getByRole("dialog", { name: "Thread details" }).isVisible()) {
          await page.keyboard.press("Escape");
        }
      }
      await page.getByRole("button", { name: "Stop" }).click();
      await expect(badge(page)).toHaveText("Stopped");
    });

    test("sidebar", async ({ page, isMobile }) => {
      await page.goto("/");
      await expect(agentPicker(page)).toBeVisible();
      if (isMobile) {
        await openThreadList(page);
        await expect(page.getByRole("dialog", { name: "Threads" })).toBeVisible();
      } else {
        await page.getByRole("button", { name: "Close sidebar" }).click();
        await expect(page.getByRole("button", { name: "Open sidebar" })).toBeVisible();
      }
      await shot(page, "sidebar");
    });

    test("branches", async ({ page }) => {
      // the second message said again: the editor in its place, then the new chat with `‹ 2/2 ›`
      // under the new words (the conversation shows once in the list, its first thread highlighted)
      await startThread(page, "Fix the redirect loop after signing in");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await send(page, "echo and now the tests as well");
      await expect(
        conversation(page).getByText("echo: echo and now the tests as well"),
      ).toBeVisible();
      await expect(badge(page)).toHaveText("Done");
      const second = conversation(page)
        .locator('[data-slot="user-message"]')
        .filter({ hasText: "and now the tests as well" });
      await second.hover();
      await second.getByRole("button", { name: "Edit what you said" }).click();
      const editor = page.getByRole("textbox", { name: "What you said" });
      await expect(editor).toBeFocused();
      await editor.fill("echo and now the docs as well");
      await shot(page, "branches-edit");
      await editor.press("Control+Enter");
      await expect(
        conversation(page).getByText("echo: echo and now the docs as well"),
      ).toBeVisible();
      await expect(badge(page)).toHaveText("Done");
      const edited = conversation(page)
        .locator('[data-slot="user-message"]')
        .filter({ hasText: "the docs as well" });
      await expect(edited.locator('[data-slot="branch-picker"]')).toContainText("2/2");
      await expect(edited).toBeFocused();
      // where the browser put it is the browser's business; the still is of the message at a known place
      await edited.evaluate((el) => el.scrollIntoView({ block: "center" }));
      await shot(page, "branches");
    });

    test("files the agent made, and the picture placed in its answer", async ({ page }) => {
      // an image, a text file and an archive: a card each (the picture and the text shown, a download beside every name)
      await startThread(page, "files make some", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      await expect(page.locator('[data-slot="file-text"]')).toContainText("Results of the run");
      const picture = page.locator('[data-slot="file-card"] [data-slot="file-image"]');
      await expect
        .poll(() => picture.evaluate((el) => (el as HTMLImageElement).naturalWidth))
        .toBeGreaterThan(0);
      // the answer's words at the top of the column, the three cards under them
      await page.getByText("I made three files").evaluate(scrollToStart);
      await shot(page, "files");
      // the Sources panel lists the same files, each with a download
      if ((await panelToggle(page).getAttribute("aria-expanded")) !== "true") {
        await panelToggle(page).click();
      }
      await expect(panel(page)).toBeVisible();
      await panelTab(page, "Sources").click();
      await expect(panel(page).getByRole("region", { name: "Files" })).toBeVisible();
      await shot(page, "panel-files");
      // the catalog's Image: the same file, placed in the answer by its hash with its caption
      await startThread(page, "file-image make a chart", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      const placed = page
        .getByRole("region", { name: "Interface from reviewer" })
        .getByRole("img", { name: "A chart of the results of the run" });
      await expect
        .poll(() => placed.evaluate((el) => (el as HTMLImageElement).naturalWidth))
        .toBeGreaterThan(0);
      await page.getByText("I drew the chart of the results").evaluate(scrollToStart);
      await shot(page, "file-image");
    });

    // last: the thread it makes is one more row in the list of the screens after it
    test("description: the line under the header, opened, and the hover card in the list", async ({
      page,
      isMobile,
    }) => {
      // the mock's model describes the thread (three sentences) a moment after the job ends
      await startThread(page, "Plan the session expiry test");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      const line = page.locator('[data-slot="thread-description"]');
      // the mock plays a step every 400 ms and describes the thread after the last
      await expect(line).toContainText("The person wants a plan for adding a test", {
        timeout: 20_000,
      });
      await shot(page, "description");
      await line.getByRole("button", { name: "Show more" }).click();
      await expect(line.getByRole("button", { name: "Show less" })).toBeVisible();
      await shot(page, "description-open");
      if (isMobile) return; // a phone has no hover
      await line.getByRole("button", { name: "Show less" }).click();
      await page
        .getByRole("navigation", { name: "Threads" })
        .getByRole("link", { name: "Plan the session expiry test" })
        .hover();
      await expect(page.locator('[data-slot="thread-description-card"]')).toBeVisible();
      await shot(page, "description-card", { hovering: true });
    });

    // after the description: the thread it makes belongs to the person nobody else is, and is handed to a role
    // that reads and does not write
    test("roles: a thread read only, and no access", async ({ page, context }) => {
      const session = `screens-${uuidv7()}`;
      const mockAs = async (profile: string) => {
        await fetch(`${MOCK_URL}/__mock/config?me=${profile}&session=${session}`, {
          method: "POST",
        });
        await context.addCookies([
          { name: "mock-registry", value: session, url: "http://127.0.0.1:3000" },
        ]);
      };
      // a thread of the default person (dev@example.com), then handed to the person who may read and not write
      const id = uuidv7();
      const made = await rest(`${MOCK_URL}/agui/agents/adam`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Accept: "text/event-stream" },
        body: JSON.stringify({
          threadId: id,
          runId: "run-1",
          messages: [
            { id: "m-1", role: "user", content: "Fix the redirect loop after signing in" },
          ],
        }),
      });
      await made.text();
      await fetch(`${MOCK_URL}/__mock/owner?thread=${id}&owner=viewer@example.com`, {
        method: "POST",
      });

      await mockAs("read-only");
      await page.goto(`/threads/${id}`);
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await expect(page.locator('[data-slot="read-only"]')).toBeVisible();
      await shot(page, "read-only");

      await mockAs("no-access");
      await page.goto("/");
      await expect(page.getByRole("heading", { level: 1, name: "No access" })).toBeVisible();
      await shot(page, "no-access");
    });

    test("account menu", async ({ page, isMobile }) => {
      await page.goto("/");
      await expect(agentPicker(page)).toBeVisible();
      if (isMobile) {
        await openThreadList(page);
        await expect(page.getByRole("dialog", { name: "Threads" })).toBeVisible();
      }
      await page.getByRole("button", { name: /^Account: / }).click();
      await expect(
        page.getByRole("menuitem", { name: "Sign out" }).or(page.getByRole("menu")),
      ).toBeVisible();
      await shot(page, "account-menu");
    });

    // deleting the account (ADR 0098): the dialog that warns and asks for the key, and what it says once the account is erased
    test("delete account dialog", async ({ page }, info) => {
      const person = await aPerson(page, info, { me: "eraser", user: "ada@example.com" });
      await makeThread(person, "echo a chat of this account");
      await page.goto("/");
      await expect(agentPicker(page)).toBeVisible();
      await openThreadList(page);
      await page.getByRole("button", { name: /^Account: / }).click();
      await page.getByRole("menuitem", { name: "Delete my account" }).click();
      const box = page.getByRole("alertdialog", { name: "Delete your account?" });
      await expect(box).toBeVisible();
      await expect(box.getByRole("textbox")).toBeFocused();
      await shot(page, "delete-account-dialog");
      await box.getByRole("textbox").fill("ada@example.com");
      await box.getByRole("button", { name: "Delete my account" }).click();
      await expect(
        page.getByRole("alertdialog", { name: "Your account is deleted" }),
      ).toBeVisible();
      await shot(page, "delete-account-erased");
    });

    // the admin area's agents (ADR 0045): the deployment has a Platform API, and the mock serves its fixtures
    test("admin agents", async ({ page }) => {
      await page.route("**/config.json", (route) =>
        route.fulfill({ json: { platformApiUrl: "http://127.0.0.1:3000" } }),
      );
      await page.goto("/admin");
      await expect(page.getByRole("heading", { name: "Builder" })).toBeVisible();
      await shot(page, "admin-agents", { full: true });
    });

    test("admin agent", async ({ page }) => {
      await page.route("**/config.json", (route) =>
        route.fulfill({ json: { platformApiUrl: "http://127.0.0.1:3000" } }),
      );
      await page.goto("/admin/agent?name=release-notes");
      await expect(page.getByText("Agent conditions")).toBeVisible();
      await shot(page, "admin-agent", { full: true });
    });

    // one list and one object stand for the shared kinds, which are drawn by the same two components
    test("admin shared kinds", async ({ page }) => {
      await page.route("**/config.json", (route) =>
        route.fulfill({ json: { platformApiUrl: "http://127.0.0.1:3000" } }),
      );
      await page.goto("/admin/models");
      await expect(page.getByRole("heading", { name: "Gateway" })).toBeVisible();
      await shot(page, "admin-models", { full: true });
      await page.goto("/admin/tool-servers?name=search");
      await expect(page.getByText("Tools the server lists")).toBeVisible();
      await shot(page, "admin-tool-server", { full: true });
    });

    test("admin access and deployment", async ({ page }) => {
      const session = `screens-admin-access-${uuidv7()}`;
      await page
        .context()
        .addCookies([{ name: "mock-registry", value: session, url: "http://127.0.0.1:3000" }]);
      await page.request.post(`${MOCK_URL}/__mock/platform?session=${session}`, {
        // the mock's Builder is a coder, which names a Secret
        data: {
          permissions: ["platform:agents.read", "platform:agents.write", "platform:secrets.pick"],
        },
      });
      await page.route("**/config.json", (route) =>
        route.fulfill({ json: { platformApiUrl: "http://127.0.0.1:3000" } }),
      );
      await page.goto("/admin/access");
      await expect(page.getByRole("columnheader", { name: "Agent" })).toBeVisible();
      await shot(page, "admin-access", { full: true });
      await page.goto("/admin/access?agent=builder");
      await page.getByRole("textbox", { name: "Roles" }).fill("developers\nsupport");
      await shot(page, "admin-access-edit", { full: true });
      await page.goto("/admin/deployment");
      await expect(page.getByText("Version", { exact: true })).toBeVisible();
      await shot(page, "admin-deployment", { full: true });
    });

    test("admin model edit", async ({ page }) => {
      const session = `screens-admin-edit-${uuidv7()}`;
      const set = (body: unknown) =>
        page.request.post(`${MOCK_URL}/__mock/platform?session=${session}`, { data: body });
      await page
        .context()
        .addCookies([{ name: "mock-registry", value: session, url: "http://127.0.0.1:3000" }]);
      await set({
        permissions: ["platform:agents.read", "platform:models.write", "platform:secrets.pick"],
      });
      await page.route("**/config.json", (route) =>
        route.fulfill({ json: { platformApiUrl: "http://127.0.0.1:3000" } }),
      );
      await page.goto("/admin/models?name=gateway&edit");
      await expect(page.getByRole("textbox", { name: "Title" })).toHaveValue("Gateway");
      await shot(page, "admin-model-edit", { full: true });
      await page.getByRole("textbox", { name: "Title" }).fill("Mine");
      await set({ change: { at: "models/gateway", form: { title: "Theirs" } } });
      await page.getByRole("button", { name: "Save" }).click();
      await page.getByRole("button", { name: /Load the new version/ }).click();
      await expect(page.getByRole("radio", { name: "Take theirs: Theirs" })).toBeVisible();
      await expect(page.getByRole("button", { name: "Save" })).toBeDisabled();
      // on a phone the Save button is below the fold, and pressing it scrolled the page
      await page.evaluate(() => window.scrollTo(0, 0));
      await shot(page, "admin-model-conflict", { full: true });
    });

    // the usage page (ADR 0065): a month with a model and a sandbox shape the deployment does not price, so the total reads "at least"
    test("usage page", async ({ page, context }) => {
      const session = `screens-usage-${uuidv7()}`;
      const price = (model: string, input: number, output: number, price: string | null) => ({
        provider: "zai",
        model,
        inputTokens: input,
        outputTokens: output,
        totalTokens: input + output,
        price,
      });
      const hook = await fetch(`${MOCK_URL}/__mock/my-usage?session=${session}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          "*": {
            month: "x",
            currency: "EUR",
            prices: "sha256:0123456789abcdef",
            tasks: 12,
            models: [
              { ...price("glm-5.3", 1_250_000, 310_500, "3.141593"), cachedInputTokens: 400_000 },
              price("glm-5.3-mini", 48_200, 9_100, null),
            ],
            sandbox: [
              {
                environment: "kubernetes",
                cpuMillis: 2000,
                memoryBytes: 4 * 2 ** 30,
                commands: 41,
                milliseconds: 4_320_000,
                price: "0.250000",
              },
            ],
            unmeasured: [],
            total: {
              amount: "3.391593",
              currency: "EUR",
              complete: false,
              unpriced: {
                models: [{ provider: "zai", model: "glm-5.3-mini" }],
                sandbox: 0,
                unmeasured: 0,
              },
            },
          },
        }),
      });
      expect(hook.status).toBe(204);
      // the breakdown of the month: by conversation (one thread with no title, and the erased ones as one group) and by day
      const group = (over: object) => ({
        tasks: 2,
        inputTokens: 40_000,
        outputTokens: 8_000,
        totalTokens: 48_000,
        sandboxCommands: 12,
        sandboxMilliseconds: 600_000,
        unmeasuredTasks: 0,
        ...over,
      });
      const cuts = await fetch(`${MOCK_URL}/__mock/my-usage-breakdown?session=${session}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          conversation: {
            month: "x",
            by: "conversation",
            more: false,
            groups: [
              group({
                totalTokens: 1_300_000,
                tasks: 5,
                conversation: { id: "t-1", title: "Plan the trip to Lisbon" },
              }),
              group({ totalTokens: 48_200, conversation: { id: "t-2" } }),
              group({ totalTokens: 9_100, tasks: 3, sandboxMilliseconds: 0, sandboxCommands: 0 }),
            ],
          },
          day: {
            month: "x",
            by: "day",
            more: false,
            groups: [
              group({ day: "2026-12-02", totalTokens: 900_000 }),
              group({ day: "2026-12-03", totalTokens: 457_300, unmeasuredTasks: 1 }),
            ],
          },
        }),
      });
      expect(cuts.status).toBe(204);
      await context.addCookies([
        { name: "mock-registry", value: session, url: "http://127.0.0.1:3000" },
      ]);
      // the page names the current UTC month: pin the browser's clock, so the still is of the same month on every run
      await page.clock.setFixedTime(PINNED_AT);
      await page.goto("/usage");
      await expect(page.getByRole("region", { name: "Total" })).toContainText("At least");
      const breakdown = page.getByRole("region", { name: "Breakdown" });
      await expect(breakdown.getByRole("table", { name: "Usage by conversation" })).toBeVisible();
      // the page is taller than the screen now: the still is of all of it
      await shot(page, "usage-page", { full: true });
      await breakdown.getByRole("button", { name: "Day" }).click();
      await expect(breakdown.getByRole("table", { name: "Usage by day" })).toBeVisible();
      // the click scrolled the button into view, and a still is never of a scrolled page: the whole page is the still
      await page.evaluate(() => window.scrollTo(0, 0));
      await shot(page, "usage-breakdown-day", { full: true });
    });

    // the person's schedules (issue #414): a repeating one that has fired, one that has not, and a one-time one that is done;
    // the dates are fixed, so the stills do not move from one run to the next
    async function schedulesSession(context: BrowserContext, items: unknown[]) {
      const session = `screens-schedules-${uuidv7()}`;
      const headers = { "Content-Type": "application/json", Cookie: `mock-registry=${session}` };
      const post = (path: string, body?: unknown) =>
        fetch(`${MOCK_URL}${path}`, {
          method: "POST",
          headers,
          ...(body === undefined ? {} : { body: JSON.stringify(body) }),
        });
      expect((await post(`/__mock/schedules?session=${session}`, { items })).status).toBe(204);
      await context.addCookies([
        { name: "mock-registry", value: session, url: "http://127.0.0.1:3000" },
      ]);
      return post;
    }
    const SCHEDULES = [
      {
        id: "s-aaaaaaaaaaaa",
        agent: "adam",
        prompt: "Summarise the pull requests merged last week",
        timetable: { kind: "cron", cron: "0 9 * * mon", zone: "Europe/Paris" },
        createdAt: "2026-12-01T10:00:00Z",
        nextDue: "2026-12-14T08:00:00Z",
        lastFired: "2026-12-07T08:00:00Z",
      },
      {
        id: "s-bbbbbbbbbbbb",
        agent: "reviewer",
        prompt: "Check the dependency advisories and open an issue for each new one",
        timetable: { kind: "cron", cron: "30 6 1 * *", zone: "UTC" },
        createdAt: "2026-12-01T10:05:00Z",
        nextDue: "2027-01-01T06:30:00Z",
      },
      {
        id: "s-cccccccccccc",
        agent: "adam",
        prompt: "Remind me to cut the 1.4 release",
        timetable: { kind: "at", at: "2026-12-03T07:30:00Z" },
        createdAt: "2026-12-01T10:10:00Z",
        lastFired: "2026-12-03T07:30:00Z",
      },
    ];

    test("schedules: the list and the delete dialog", async ({ page, context }) => {
      await schedulesSession(context, SCHEDULES);
      await page.goto("/schedules");
      await expect(page.locator('[data-slot="schedule-row"]')).toHaveCount(3);
      await shot(page, "schedules-page");
      await page
        .locator('[data-slot="schedule-row"]')
        .first()
        .getByRole("button", { name: "Delete" })
        .click();
      await expect(page.getByRole("alertdialog")).toBeVisible();
      await shot(page, "schedules-delete");
    });

    test("schedules: a refusal beside its field", async ({ page, context }) => {
      await schedulesSession(context, []);
      await page.goto("/schedules");
      await page.getByLabel("Prompt").fill("Post the build status to the team");
      await page.getByLabel("Cron expression").fill("99 9 * * *");
      await page.getByRole("button", { name: "Add schedule" }).click();
      await expect(page.locator('[data-slot="field-error"]')).toContainText(
        "not a cron expression",
      );
      // the form is taller than a phone: the whole page is the still
      await page.evaluate(() => window.scrollTo(0, 0));
      await shot(page, "schedules-refused", { full: true });
    });

    test("schedules: the label on a message a schedule sent", async ({ page, context }) => {
      const post = await schedulesSession(context, SCHEDULES);
      // the first firing makes the thread
      const fired = await post("/__mock/schedules/fire?id=s-aaaaaaaaaaaa");
      expect(fired.status).toBe(200);
      const { threadId } = (await fired.json()) as { threadId: string };
      await page.goto(`/threads/${threadId}`);
      await expect(page.locator('[data-slot="origin-badge"]')).toHaveText("Scheduled");
      await shot(page, "schedules-scheduled-message");
    });

    // a schedule that stopped, one that is held for the person and one held for the key's sake, and one that lost its last time;
    // the dates are fixed
    test("schedules: a stopped schedule with its reason, and the held ones with what to do", async ({
      page,
      context,
    }) => {
      await schedulesSession(context, [
        {
          id: "s-stoppedaaaa",
          agent: "adam",
          prompt: "Post the nightly build status to the team",
          timetable: { kind: "cron", cron: "0 22 * * *", zone: "UTC" },
          createdAt: "2026-12-01T10:00:00Z",
          lastFired: "2026-12-07T22:00:00Z",
          credential: { kind: "api_key", id: "0198c2d4-0000-7000-8000-000000000111" },
          state: "stopped",
          stoppedReason: "key_gone",
          stoppedAt: "2026-12-08T09:30:00Z",
        },
        {
          id: "s-heldblocked",
          agent: "adam",
          prompt: "Summarise the pull requests merged last week",
          timetable: { kind: "cron", cron: "0 9 * * mon", zone: "Europe/Paris" },
          createdAt: "2026-12-01T10:05:00Z",
          nextDue: "2026-12-14T08:00:00Z",
          lastFired: "2026-12-07T08:00:00Z",
          lastRefusal: "blocked",
          lastRefusalAt: "2026-12-14T08:00:00Z",
        },
        {
          id: "s-heldstale",
          agent: "reviewer",
          prompt: "Check the dependency advisories and open an issue for each new one",
          timetable: { kind: "cron", cron: "30 6 1 * *", zone: "UTC" },
          createdAt: "2026-12-01T10:10:00Z",
          nextDue: "2027-01-01T06:30:00Z",
          credential: { kind: "api_key", id: "0198c2d4-0000-7000-8000-000000000222" },
          lastRefusal: "roles_stale",
          lastRefusalAt: "2026-12-14T06:30:00Z",
        },
      ]);
      await page.goto("/schedules");
      await expect(page.locator('[data-slot="schedule-row"]')).toHaveCount(3);
      const states = page.locator('[data-slot="schedule-state"]');
      await expect(states).toHaveCount(3);
      await expect(states.filter({ hasText: "Stopped." })).toHaveCount(1);
      await expect(states.filter({ hasText: "Held." })).toHaveCount(2);
      await shot(page, "schedules-stopped-and-held", { full: true });
    });

    // the key card's choice of roles (docs/api/api-keys.md): what each means, the usual one chosen, then the other
    test("api key card: the choice between the roles of today and the roles at each use", async ({
      page,
      context,
    }, info) => {
      const person = await aPerson(page, info, { me: "key-maker" });
      const enabled = await fetch(`${MOCK_URL}/__mock/api-keys`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Cookie: person.cookie },
        body: JSON.stringify({ enabled: true }),
      });
      expect(enabled.status).toBe(204);
      await context.addCookies([
        {
          name: "mock-registry",
          value: person.cookie.split("=")[1] ?? "",
          url: "http://127.0.0.1:3000",
        },
      ]);
      await page.goto("/");
      await page
        .getByLabel("Message", { exact: true })
        .fill("trusted-key make a key for my pipeline");
      await page.getByRole("button", { name: "Send" }).click();
      const card = conversation(page).getByRole("region", { name: "Trusted request from adam" });
      await expect(card.getByRole("radiogroup")).toBeVisible();
      await expect(card.getByLabel(/The roles you hold today/)).toBeChecked();
      await card.getByRole("radiogroup").scrollIntoViewIfNeeded();
      await shot(page, "api-key-roles-choice");
      await card.getByLabel(/The roles you hold each time it is used/).check();
      await expect(card.getByLabel(/The roles you hold each time it is used/)).toBeChecked();
      await shot(page, "api-key-roles-follow");
    });

    // the person's API keys (Q184): a key that keeps its roles and one that follows them, with the limit named, then the revoke dialog;
    // a key's ends day is its making plus its days and its last four are drawn, so the mock's clock is pinned (and its draw fixed),
    // and so is the page's: no still then depends on the day it is taken
    test("keys: the list and the revoke dialog", async ({ page, context }, info) => {
      const person = await aPerson(page, info, { me: "key-maker" });
      const headers = { "Content-Type": "application/json", Cookie: person.cookie };
      const post = (path: string, body: unknown) =>
        rest(`${MOCK_URL}${path}`, { method: "POST", headers, body: JSON.stringify(body) });
      expect((await post("/__mock/api-keys", { enabled: true, now: PINNED_AT })).status).toBe(204);
      for (const [name, roles] of [
        ["Release pipeline", "snapshot"],
        ["Nightly report", "follow"],
      ] as const) {
        const made = await post("/api/me/api-keys", {
          name,
          scopes: ["agent.read", "thread.read"],
          expiresInDays: 30,
          roles,
        });
        expect(made.ok).toBe(true);
      }
      await context.addCookies([
        {
          name: "mock-registry",
          value: person.cookie.split("=")[1] ?? "",
          url: "http://127.0.0.1:3000",
        },
      ]);
      await page.clock.setFixedTime(PINNED_AT);
      await page.goto("/keys");
      await expect(page.locator("li[data-key]")).toHaveCount(2);
      await shot(page, "keys-page", { full: true });
      await page.getByRole("button", { name: "Revoke Nightly report" }).click();
      await expect(page.getByRole("alertdialog")).toBeVisible();
      await shot(page, "keys-revoke");
    });

    // the person's linked GitHub account (ADR 0064): not linked yet, then linked, then the unlink dialog; the mock's clock is pinned
    // (the day a link was made), and so is the page's, so no still depends on the day it is taken
    test("links: not linked, linked, and the unlink dialog", async ({ page, context }, info) => {
      const person = await aPerson(page, info, { me: "linker" });
      const headers = { "Content-Type": "application/json", Cookie: person.cookie };
      const post = (path: string, body: unknown) =>
        rest(`${MOCK_URL}${path}`, { method: "POST", headers, body: JSON.stringify(body) });
      expect((await post("/__mock/links", { now: PINNED_AT })).status).toBe(204);
      await context.addCookies([
        {
          name: "mock-registry",
          value: person.cookie.split("=")[1] ?? "",
          url: "http://127.0.0.1:3000",
        },
      ]);
      await page.clock.setFixedTime(PINNED_AT);
      await page.goto("/links");
      await expect(page.getByText("Not linked.")).toBeVisible();
      await shot(page, "links-page-unlinked", { full: true });
      expect((await post("/__mock/links", { link: {} })).status).toBe(204);
      await page.reload();
      await expect(page.getByText("octocat")).toBeVisible();
      await shot(page, "links-page", { full: true });
      await page.getByRole("button", { name: "Unlink GitHub" }).click();
      await expect(page.getByRole("alertdialog")).toBeVisible();
      await shot(page, "links-unlink");
    });

    // the person's team presets (ADR 0074): two saved teams, and the form; the dates are fixed, so the stills do not move
    async function teamsSession(context: BrowserContext, items: unknown[]) {
      const session = `screens-teams-${uuidv7()}`;
      const res = await fetch(`${MOCK_URL}/__mock/teams?session=${session}`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Cookie: `mock-registry=${session}` },
        body: JSON.stringify({ items }),
      });
      expect(res.status).toBe(204);
      await context.addCookies([
        { name: "mock-registry", value: session, url: "http://127.0.0.1:3000" },
      ]);
    }
    const TEAMS = [
      {
        id: "t-aaaaaaaaaaaa",
        revision: "1",
        updatedAt: "2026-12-04T09:30:00Z",
        name: "docs-crew",
        title: "Docs crew",
        lead: "writer",
        members: [
          { name: "writer", target: { agentId: "adam" }, role: "Drafts the page" },
          { name: "checker", target: { agentId: "reviewer" }, role: "Checks every claim" },
        ],
        charter: "Keep each page short and plain.",
        maxHandoffs: 6,
        pushTokens: 24_000,
      },
      {
        id: "t-bbbbbbbbbbbb",
        revision: "2",
        updatedAt: "2026-12-06T16:10:00Z",
        name: "release-desk",
        title: "Release desk",
        lead: "lead",
        members: [
          { name: "lead", target: { agentId: "adam" }, role: "" },
          { name: "tester", target: { agentId: "verifier" }, role: "Runs the checks" },
          { name: "reader", target: { agentId: "reviewer" }, role: "" },
        ],
        charter: "",
        maxHandoffs: 10,
        pushTokens: 24_000,
      },
    ];

    test("teams: the list and the delete dialog", async ({ page, context }) => {
      await teamsSession(context, TEAMS);
      await page.goto("/teams");
      await expect(page.locator('[data-slot="team-row"]')).toHaveCount(2);
      await shot(page, "teams-page");
      await page
        .locator('[data-slot="team-row"]')
        .first()
        .getByRole("button", { name: "Delete" })
        .click();
      await expect(page.getByRole("alertdialog")).toBeVisible();
      await shot(page, "teams-delete");
    });

    test("teams: the form, and a refusal beside its field", async ({ page, context }) => {
      await teamsSession(context, TEAMS);
      await page.goto("/teams");
      await page.getByRole("button", { name: "Edit Docs crew" }).click();
      await expect(page.locator('[data-slot="team-form"]')).toBeVisible();
      await expect(page.getByLabel("Agent").first()).toHaveValue("adam");
      // the form is taller than a phone: the whole page is the still
      await shot(page, "teams-form", { full: true });

      await page.getByLabel("Most hand-offs for one message").fill("99");
      await page.getByRole("button", { name: "Save changes" }).click();
      await expect(page.getByText(/The most hand-offs for one message is 6 to 20/)).toBeVisible();
      // the refused field sits low in the form, and a still is never of a scrolled page: the whole page is the still
      await page.evaluate(() => window.scrollTo(0, 0));
      await shot(page, "teams-form-refused", { full: true });
    });

    // the person's own MCP servers (ADR 0046): one ready, one that wants a sign-in, one whose address the deployment now refuses
    test("my tool servers: the page, Connect and the picker", async ({ page, context }) => {
      const session = `screens-tools-${uuidv7()}`;
      const origin = "http://127.0.0.1:3000";
      const hook = (path: string, body?: unknown) =>
        fetch(`${MOCK_URL}${path}${path.includes("?") ? "&" : "?"}session=${session}`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          ...(body === undefined ? {} : { body: JSON.stringify(body) }),
        });
      expect((await hook("/__mock/config?me=tool-maker")).status).toBe(204);
      expect(
        (await hook("/__mock/user-tools", { issuer: "https://login.notion-mcp.example" })).status,
      ).toBe(204);
      await context.addCookies([{ name: "mock-registry", value: session, url: origin }]);
      const add = async (body: unknown) => {
        const res = await rest(`${MOCK_URL}/api/user-tool-servers`, {
          method: "POST",
          headers: { "Content-Type": "application/json", Cookie: `mock-registry=${session}` },
          body: JSON.stringify(body),
        });
        expect(res.status).toBe(200); // a procedure answers 200 for a create, it was 201
      };
      await add({
        name: "Team search",
        url: "https://search.example.com/mcp",
        auth: { kind: "bearer" },
        secret: "FAKE-not-a-real-token-0000",
      });
      await add({
        name: "Notes",
        url: "https://notes.example.com/mcp",
        auth: { kind: "oauth2", scopes: ["read"] },
      });
      await add({
        name: "Wiki",
        url: "https://wiki.example.com/mcp",
        auth: { kind: "api_key", header: "X-Api-Key" },
        secret: "FAKE-not-a-real-key-0000",
      });
      expect((await hook("/__mock/user-tools", { denyHosts: ["wiki.example.com"] })).status).toBe(
        204,
      );

      await page.goto("/tools");
      await expect(page.locator('[data-slot="server-row"]')).toHaveCount(3);
      await shot(page, "tools-page");

      await page.getByRole("button", { name: "Connect Notes" }).click();
      await expect(page.getByRole("alertdialog")).toContainText("login.notion-mcp.example");
      await shot(page, "tools-connect");

      await page.goto("/");
      await expect(agentPicker(page)).toBeVisible();
      await page.getByRole("button", { name: "Tools", exact: true }).click();
      await expect(page.getByRole("menu")).toContainText("Yours");
      await shot(page, "tools-picker-own");
    });

    // the first server: the empty list and the form, with a key's header named and the secret not yet typed
    test("my tool servers: the form of a first server", async ({ page, context }) => {
      const session = `screens-tools-form-${uuidv7()}`;
      await fetch(`${MOCK_URL}/__mock/config?me=tool-maker&session=${session}`, { method: "POST" });
      await context.addCookies([
        { name: "mock-registry", value: session, url: "http://127.0.0.1:3000" },
      ]);
      await page.goto("/tools");
      await page.getByLabel("Name", { exact: true }).fill("Docs");
      await page.getByLabel("Address").fill("https://docs.example.com/mcp");
      await page.getByLabel("Authentication").selectOption("api_key");
      await page.getByLabel("Header name").fill("X-Api-Key");
      await expect(page.getByLabel("API key")).toHaveValue("");
      await shot(page, "tools-add-form");
    });

    // a person's prompt library (ADR 0070): a session of its own, as the people's own tool servers have
    async function promptsSession(context: BrowserContext, me: string) {
      const session = `screens-prompts-${uuidv7()}`;
      const hook = (path: string, body?: unknown) =>
        fetch(`${MOCK_URL}${path}${path.includes("?") ? "&" : "?"}session=${session}`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          ...(body === undefined ? {} : { body: JSON.stringify(body) }),
        });
      expect((await hook(`/__mock/config?me=${me}`)).status).toBe(204);
      await context.addCookies([
        { name: "mock-registry", value: session, url: "http://127.0.0.1:3000" },
      ]);
      const make = async (body: unknown) => {
        const res = await rest(`${MOCK_URL}/api/prompts`, {
          method: "POST",
          headers: { "Content-Type": "application/json", Cookie: `mock-registry=${session}` },
          body: JSON.stringify(body),
        });
        expect(res.status, await res.clone().text()).toBe(200); // a procedure answers 200 for a create, it was 201
      };
      const share = async (prompts: unknown[]) =>
        expect((await hook("/__mock/prompts/shared", prompts)).status).toBe(204);
      return { hook, make, share };
    }

    test("my prompts: the page, the empty page and the shared prompt", async ({
      page,
      context,
    }) => {
      await promptsSession(context, "user");
      await page.goto("/prompts");
      await expect(page.getByText("You have no prompts yet.")).toBeVisible();
      await shot(page, "prompts-empty");

      // a prompt shared by its owner (who holds `prompts.share`), then the person is a plain user: the shelf is the session's
      const lib = await promptsSession(context, "prompt-sharer");
      await lib.make({
        name: "review",
        title: "Review a change",
        description: "Reviews a change for one concern, at the depth you pick.",
        body: "Review this change for {{focus}} at depth {{depth}}.",
        variables: [
          {
            id: "focus",
            question: "What should the review focus on?",
            options: [
              { value: "security", label: "Security" },
              { value: "speed", label: "Speed" },
            ],
          },
          { id: "depth", question: "How deep?", type: "number", unit: "levels" },
        ],
      });
      await lib.make({
        name: "standup",
        title: "Write my standup",
        description: "A short note of what I did, what is next and what blocks me.",
        body: "Write my standup from {{notes}}.",
        variables: [{ id: "notes", question: "Your notes", type: "longText" }],
        audience: ["user"],
      });
      await lib.make({
        name: "translate",
        title: "Translate to French",
        body: "Translate what follows into French, keeping its tone.",
      });
      await lib.share([
        {
          name: "release-notes",
          title: "Release notes",
          description: "Turns merged pull requests into release notes.",
          body: "Write release notes for {{version}}.",
          variables: [{ id: "version", question: "Which version?", type: "text" }],
          audience: ["*"],
        },
        {
          name: "incident",
          title: "Incident summary",
          description: "A blameless summary of an incident for the team.",
          body: "Summarise the incident described below without blaming anyone.",
          audience: ["*"],
        },
      ]);
      await lib.hook("/__mock/config?me=user");
      await page.goto("/prompts");
      await expect(page.locator('[data-slot="prompt-row"]')).toHaveCount(5);
      await shot(page, "prompts-page");

      await page.getByRole("button", { name: "View “Release notes”" }).click();
      await expect(page.getByRole("heading", { name: "Release notes", level: 2 })).toBeVisible();
      await shot(page, "prompts-shared-view");

      // the sharing control (P4): the same session, as the holder of `prompts.share` it is, with the dialog open
      await lib.hook("/__mock/config?me=prompt-sharer");
      await page.goto("/prompts");
      await page.getByRole("button", { name: "Change sharing “Write my standup”" }).click();
      await expect(page.getByRole("dialog")).toBeVisible();
      await expect(page.getByLabel("Roles who can read it")).toHaveValue("user");
      await shot(page, "prompts-share");
    });

    test("my prompts: the form, and a refusal in the text", async ({ page, context }) => {
      const lib = await promptsSession(context, "user");
      await lib.make({
        name: "trip",
        title: "Plan a trip",
        description: "Plans a short trip for a team.",
        body: "Plan a {{budget}} trip to {{place}} for {{people}} people, starting on {{day}}.",
        variables: [
          {
            id: "place",
            question: "Where to?",
            options: [
              { value: "lisbon", label: "Lisbon" },
              { value: "prague", label: "Prague" },
            ],
          },
          {
            id: "people",
            question: "How many people?",
            type: "number",
            minValue: "1",
            maxValue: "40",
            unit: "people",
          },
          { id: "day", question: "Which day do you start?", type: "date" },
          // a kind the page keeps and does not edit
          {
            id: "budget",
            question: "How big a budget?",
            type: "scale",
            to: 5,
            fromLabel: "Small",
            toLabel: "Large",
          },
        ],
      });
      await page.goto("/prompts");
      await page.getByRole("button", { name: "Edit “Plan a trip”" }).click();
      await expect(page.locator('[data-slot="question-editor"]')).toHaveCount(3);
      await expect(page.locator('[data-slot="kept-question"]')).toHaveCount(1);
      await shot(page, "prompts-form", { full: true });

      // the text is refused at the braces that do not start a blank, which are selected
      await page
        .getByLabel("Text", { exact: true })
        .fill("Plan a {{budget}} trip to {{place}} for {{ people }} people, starting on {{day}}.");
      await page.getByRole("button", { name: "Save changes" }).click();
      await expect(page.getByText(/These braces do not start a blank/)).toBeVisible();
      await page.getByLabel("Text", { exact: true }).scrollIntoViewIfNeeded();
      await page.evaluate(() => window.scrollTo(0, 0));
      await shot(page, "prompts-form-refused");
    });

    test("prompts in the composer: the / menu and the fill form", async ({ page, context }) => {
      const lib = await promptsSession(context, "user");
      await lib.make({
        name: "review",
        title: "Review a change",
        description: "Reviews a change for one concern, at the depth you pick.",
        body: "Review this change for {{focus}} at depth {{depth}}.",
        variables: [
          {
            id: "focus",
            question: "What should the review focus on?",
            options: [
              { value: "security", label: "Security" },
              { value: "speed", label: "Speed" },
            ],
          },
          { id: "depth", question: "How deep?", type: "number", unit: "levels" },
        ],
      });
      await lib.make({
        name: "standup",
        title: "Write my standup",
        description: "A short note of what I did, what is next and what blocks me.",
        body: "Write my standup from {{notes}}.",
        variables: [{ id: "notes", question: "Your notes", type: "longText" }],
      });
      await page.goto("/");
      const box = page.getByLabel("Message", { exact: true });
      await expect(box).toBeVisible();
      await box.fill("/rev");
      await expect(page.getByRole("listbox", { name: "Commands and prompts" })).toBeVisible();
      await shot(page, "prompts-menu");

      await page.keyboard.press("Enter");
      const dialog = page.getByRole("dialog");
      await expect(dialog).toBeVisible();
      await shot(page, "prompts-fill");

      await dialog.getByText("Security", { exact: true }).click();
      await dialog.getByRole("textbox", { name: /How deep\?/ }).fill("3");
      await dialog.getByRole("button", { name: "Use prompt" }).click();
      await expect(box).toHaveValue("Review this change for Security at depth 3.");
      await shot(page, "prompts-filled");
    });

    test("the agent's own commands: the / menu", async ({ page, context }) => {
      const lib = await promptsSession(context, "user");
      // the "Your prompts" group is drawn only for a person who has one: this session starts with none
      await lib.make({
        name: "standup",
        title: "Write my standup",
        description: "A short note of what I did, what is next and what blocks me.",
        body: "Write my standup from {{notes}}.",
        variables: [{ id: "notes", question: "Your notes", type: "longText" }],
      });
      expect(
        (
          await lib.hook("/__mock/commands", {
            agent: "adam",
            params: {
              commands: [
                {
                  name: "explain",
                  description: "Explains a file, in words a newcomer can follow.",
                },
                {
                  name: "review",
                  description: "Reviews a change and reports what it finds.",
                  argumentHint: "<repo>",
                },
                { name: "test", description: "Runs the project's tests and reports what failed." },
              ],
            },
          })
        ).status,
      ).toBe(204);
      await page.goto("/");
      const box = page.getByLabel("Message", { exact: true });
      await expect(box).toBeVisible();
      await box.fill("/");
      await expect(page.getByRole("group", { name: "Agent commands" })).toBeVisible();
      await expect(page.getByRole("group", { name: "Your prompts" })).toBeVisible();
      await shot(page, "commands-menu");
    });

    test("sign-in screen, and the same after a sign-in lapsed (browser mode)", async ({ page }) => {
      // the mock is an edge deployment: the page is told it is a browser-mode one, whose issuer is never reached here
      const issuer = "https://auth.example.com/realms/acme";
      await page.route("**/public/rpc/procedure.getPublicAuth", (route) =>
        route.fulfill({
          json: { issuer, clientId: "web", scope: "openid email profile offline_access" },
        }),
      );
      await page.goto("/");
      const screen = page.locator('[data-slot="sign-in"]');
      await expect(screen).toBeVisible();
      await shot(page, "sign-in");
      // a sign-in this browser held, which the issuer has refused since: the row the web leaves (`lib/auth/tokens.ts`)
      await page.evaluate(
        (id) =>
          new Promise<void>((resolve, reject) => {
            const open = indexedDB.open("another-agentic-auth", 10);
            open.onupgradeneeded = () => {
              const db = open.result;
              db.createObjectStore("keys", { keyPath: "id" });
              db.createObjectStore("session", { keyPath: "id" });
              db.createObjectStore("pending", { keyPath: "state" }).createIndex(
                "createdAt",
                "createdAt",
              );
            };
            open.onsuccess = () => {
              const tx = open.result.transaction("session", "readwrite");
              tx.objectStore("session").put({
                id,
                accessToken: "",
                expiresAt: 0,
                claims: { sub: "s" },
                ended: true,
              });
              tx.oncomplete = () => {
                open.result.close();
                resolve();
              };
              tx.onerror = () => reject(tx.error);
            };
            open.onerror = () => reject(open.error);
          }),
        `${issuer} web`,
      );
      await page.reload();
      await expect(screen).toContainText("Your session has ended");
      await shot(page, "sign-in-ended");
    });

    // last: the threads they make are one more row in the list of the screens after them (none are)
    test("steer: the menu of the running composer, then the message sent while the agent worked", async ({
      page,
    }) => {
      // `gate …` holds the run until released: the agent works while the person writes
      await startThread(page, "gate refactor the parser");
      await expect(badge(page)).toHaveText("Working…");
      await expect(conversation(page).getByText("gate refactor the parser")).toBeVisible();
      await page.getByLabel("Message", { exact: true }).fill("echo you were wrong since line 1");
      await page.getByRole("button", { name: "Delivery options" }).click();
      await expect(page.getByRole("menu")).toBeVisible();
      await shot(page, "steer-menu");
      await page.getByRole("menuitem", { name: /^Send/ }).click();
      await expect(page.locator('[data-slot="delivery-note"]')).toHaveText(
        "Sent while Adam was working · read at its next step",
      );
      await shot(page, "steer-sent");
      const id = /\/threads\/([0-9a-f-]{36})$/.exec(page.url())?.[1];
      await fetch(`${MOCK_URL}/__mock/release?thread=${id}`, { method: "POST" });
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
    });

    test("steer: Stop and send", async ({ page }) => {
      await startThread(page, "slow refactor the parser");
      await expect(badge(page)).toHaveText("Working…");
      await expect(conversation(page).getByText("slow refactor the parser")).toBeVisible();
      await page.getByLabel("Message", { exact: true }).fill("echo do X instead");
      await page.getByLabel("Message", { exact: true }).press("ControlOrMeta+Shift+Enter");
      await expect(page.locator('[data-slot="delivery-note"]')).toHaveText(
        "Stopped Adam · it starts again from here",
      );
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await expect(conversation(page).getByText("echo: echo do X instead")).toBeVisible();
      await shot(page, "steer-stopped");
    });

    // last: the threads they make are one more row in the list of the screens after them (none are)
    test("mentions: the agents offered after an @, then the message with its mentions", async ({
      page,
    }) => {
      await startThread(page, "echo plan the football season");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      const box = page.getByLabel("Message", { exact: true });
      await box.focus();
      await page.keyboard.type("echo ask @");
      await expect(page.getByRole("listbox", { name: "Agents to mention" })).toBeVisible();
      await shot(page, "mentions-list");
      // a pick writes the label into the controlled box a render later, and puts the caret after it a
      // frame after that: a key typed before either goes into the old text or lands before the caret
      // that is about to move, so each pick is waited for, caret included, before the next key
      const afterTheFrame = () =>
        page.evaluate(() => new Promise<void>((done) => requestAnimationFrame(() => done())));
      await page.keyboard.press("Enter"); // the Reviewer
      await expect(box).toHaveValue("echo ask @reviewer ");
      await afterTheFrame();
      await page.keyboard.type("to check the data and @ver");
      await expect(box).toHaveValue("echo ask @reviewer to check the data and @ver");
      await page.keyboard.press("Enter"); // the Verifier
      await expect(box).toHaveValue("echo ask @reviewer to check the data and @verifier ");
      await afterTheFrame();
      await page.keyboard.type("to sign it off");
      await expect(box).toHaveValue(
        "echo ask @reviewer to check the data and @verifier to sign it off",
      );
      await expect(page.getByRole("list", { name: "Mentioned agents" })).toBeVisible();
      await page.keyboard.press("Enter");
      await expect(
        conversation(page).getByText(
          "echo: echo ask @reviewer to check the data and @verifier to sign it off",
        ),
      ).toBeVisible({ timeout: 20_000 });
      await expect(conversation(page).locator('[data-slot="mention"]')).toHaveCount(2);
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await shot(page, "mentions-sent");
    });

    test("mentions: the warning when the agent does not use them", async ({ page }) => {
      await startThread(page, "echo review the plan", "Reviewer");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      const box = page.getByLabel("Message", { exact: true });
      await box.focus();
      await page.keyboard.type("echo please @cod");
      await page.keyboard.press("Enter");
      // a pick writes the label a render later and moves the caret a frame after that: a key typed before goes
      // into the old text or before the caret (two draws once showed "look at it" and "ook at itl")
      await expect(box).toHaveValue("echo please @adam ");
      await page.evaluate(() => new Promise<void>((done) => requestAnimationFrame(() => done())));
      await page.keyboard.type("look at it");
      await expect(box).toHaveValue("echo please @adam look at it");
      await expect(page.locator('[data-slot="mentions-warning"]')).toBeVisible();
      await shot(page, "mentions-warning");
    });

    test("asks: an agent asked agents, while they run and when they ended", async ({ page }) => {
      test.setTimeout(60_000);
      await startThread(page, "ask-hold coordinate the football season with the other agents");
      const turn = (await showActivity(page)).locator('[data-slot="turn-section"]').first();
      const reviewer = turn.getByRole("button", { name: /^Asked Reviewer/ });
      await reviewer.click();
      const verifier = turn.getByRole("button", { name: /^Asked Verifier/ }).first();
      await verifier.click();
      await expect(turn.getByRole("list", { name: "Steps of Asked Verifier" })).toBeVisible();
      await shot(page, "asks-running");
      // the run goes on: both answer, the Verifier is asked again and fails
      const id = /\/threads\/([0-9a-f-]{36})$/.exec(page.url())?.[1] ?? "";
      expect(
        (await fetch(`${MOCK_URL}/__mock/release?thread=${id}`, { method: "POST" })).status,
      ).toBe(204);
      await hideActivity(page);
      await expect(badge(page)).toHaveText("Done", { timeout: 30_000 });
      await showActivity(page);
      await expect(turn.locator('[data-ask-state="failed"]')).toHaveCount(1);
      await shot(page, "asks-ended");
    });

    test("thinking: the block open while the model writes it, and closed above the answer", async ({
      page,
    }) => {
      // `think-gate …` holds the model while it is still thinking: the block is a closed line with the shimmer, then opened
      await startThread(page, "think-gate write fibonacci in Rust");
      const block = conversation(page).locator('[data-slot="thinking"]');
      await expect(block).toHaveAttribute("data-streaming", "true");
      await block.getByRole("button", { name: "Thinking" }).click();
      await expect(conversation(page).locator('[data-slot="thinking-text"]')).toContainText(
        "I should write the iterative version,",
      );
      await shot(page, "thinking-open");
      const id = /\/threads\/([0-9a-f-]{36})$/.exec(page.url())?.[1] ?? "";
      expect(
        (await fetch(`${MOCK_URL}/__mock/release?thread=${id}`, { method: "POST" })).status,
      ).toBe(204);
      await expect(badge(page)).toHaveText("Done", { timeout: 30_000 });
      // the answer, with its reasoning folded away above it
      await block.getByRole("button", { name: "Thinking" }).click();
      await expect(conversation(page).locator('[data-slot="thinking-text"]')).toHaveCount(0);
      await shot(page, "thinking");
    });

    // last: its thread is one more row in the list of the screens after it (only sharing's, which makes its own)
    test("usage: the token ring beside Send, amber, and its details", async ({ page, context }) => {
      // the details also say what the conversation used this month: a session of its own is answered with the month's cuts
      const session = `screens-ring-${uuidv7()}`;
      await context.addCookies([
        { name: "mock-registry", value: session, url: "http://127.0.0.1:3000" },
      ]);
      // `Summarize …`: the agent's last call fills 82 % of the window; a sub-agent and an asked agent spent too
      await startThread(page, "Summarize the release notes for the next version");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      const id = new URL(page.url()).pathname.split("/").pop() ?? "";
      const month = (by: string, groups: unknown[]) => ({ month: "x", by, groups, more: false });
      const line = {
        tasks: 1,
        inputTokens: 0,
        outputTokens: 0,
        sandboxCommands: 0,
        sandboxMilliseconds: 0,
        unmeasuredTasks: 0,
      };
      const cuts = await fetch(`${MOCK_URL}/__mock/my-usage-breakdown?session=${session}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          conversation: month("conversation", [
            {
              ...line,
              conversation: { id, title: "Release notes" },
              tasks: 3,
              inputTokens: 96_000,
              outputTokens: 24_000,
              totalTokens: 120_000,
              sandboxCommands: 14,
              sandboxMilliseconds: 252_000,
            },
          ]),
          kind: month("kind", [{ ...line, kind: "agent", totalTokens: 1_000_000 }]),
        }),
      });
      expect(cuts.status).toBe(204);
      const ring = page.getByRole("button", { name: /^Token usage:/ });
      await expect(ring).toHaveAttribute("data-level", "warn");
      await ring.click();
      await expect(page.getByRole("dialog", { name: "Token usage" })).toBeVisible();
      await expect(page.getByText("12 % of your tokens this month")).toBeVisible();
      await animationsDone(page);
      await shot(page, "usage-ring");
      await page.keyboard.press("Escape");
    });

    // no thread: a session of its own whose Adam lists access-tier/v1 (the mock lists it for no agent until a test says so)
    test("access tier: the chip and its menu, and Bypass picked", async ({ page, context }) => {
      const session = `screens-tier-${uuidv7()}`;
      const origin = "http://127.0.0.1:3000";
      const hook = await fetch(`${MOCK_URL}/__mock/tiers?session=${session}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          agent: "adam",
          params: { tiers: ["plan", "edits", "auto", "bypass"], default: "auto" },
        }),
      });
      expect(hook.status).toBe(204);
      await context.clearCookies({ name: "mock-registry" });
      await context.addCookies([{ name: "mock-registry", value: session, url: origin }]);
      await page.goto("/");
      const chip = page.getByRole("button", { name: /^Access tier:/ });
      await expect(chip).toHaveAccessibleName("Access tier: Auto (the agent's default)");
      await page.getByLabel("Message", { exact: true }).fill("Fix the failing test in the parser");
      await chip.click();
      const menu = page.getByRole("menu");
      await expect(menu.getByRole("menuitemradio")).toHaveCount(4);
      await animationsDone(page);
      await shot(page, "tier-menu");
      await menu.getByRole("menuitemradio", { name: /^Bypass/ }).click();
      await expect(menu).toBeHidden();
      await expect(chip).toHaveAccessibleName("Access tier: Bypass");
      // the chip's own tooltip is not the still: the focus goes back to the box
      await page.getByLabel("Message", { exact: true }).focus();
      await animationsDone(page);
      await shot(page, "tier-bypass");
    });

    // last: its threads are one more row in the list of the screens after it (none are)
    test("sharing: the dialog, the chip and the mark, the page of a link, a link that does not work", async ({
      page,
      context,
      isMobile,
    }) => {
      const session = `screens-share-${uuidv7()}`;
      const origin = "http://127.0.0.1:3000";
      const mockAs = async (query: string) => {
        await fetch(`${MOCK_URL}/__mock/config?${query}&sharing=public&session=${session}`, {
          method: "POST",
        });
        await context.clearCookies({ name: "mock-registry" });
        await context.addCookies([{ name: "mock-registry", value: session, url: origin }]);
      };
      const cookie = `mock-registry=${session}`;
      const made = async (text: string) => {
        const id = uuidv7();
        const res = await rest(`${MOCK_URL}/agui/agents/adam`, {
          method: "POST",
          headers: { "Content-Type": "application/json", Accept: "text/event-stream", cookie },
          body: JSON.stringify({
            threadId: id,
            runId: "run-1",
            messages: [{ id: "m-1", role: "user", content: text }],
          }),
        });
        await res.text();
        return id;
      };
      // a few conversations in the list, the first of them shared with signed-in people
      await mockAs("me=user");
      const shared = await made("Fix the redirect loop after signing in");
      await made("echo notes for the release");
      await made("echo the copy of the login page");
      const put = await rest(`${MOCK_URL}/api/threads/${shared}/share`, {
        method: "PUT",
        headers: { "Content-Type": "application/json", cookie },
        body: JSON.stringify({ visibility: "internal" }),
      });
      const token = ((await put.json()) as { url: string }).url.replace("/s/", "");

      // the chip in the top bar and the mark in the list
      await page.goto(`/threads/${shared}`);
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await expect(page.locator('[data-slot="share-chip"]')).toHaveText("Shared · signed-in");
      await shot(page, "share-badge");

      // the dialog: three choices, the link with Copy, New link and Stop sharing
      await page.getByRole("button", { name: "Thread options" }).click();
      await page.getByRole("menuitem", { name: /Share…/ }).click();
      const dialog = page.getByRole("dialog", { name: "Share this conversation" });
      await expect(dialog.getByLabel("Link", { exact: true })).toBeVisible();
      await animationsDone(page);
      await shot(page, "share-dialog");
      await page.keyboard.press("Escape");
      await expect(dialog).toBeHidden();

      // the page of the link, for another signed-in person
      await mockAs("me=admin");
      await page.goto(`/s/${token}`);
      await expect(page.locator('[data-slot="shared-banner"]')).toBeVisible();
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await expect(conversation(page).getByText("I fixed the redirect loop")).toBeVisible();
      if (isMobile && (await panelToggle(page).getAttribute("aria-expanded")) === "true") {
        await hideActivity(page);
      }
      // the answer's code block is highlighted by a chunk that loads on the first block: a still taken before it is in
      // shows plain text one run and colours the next
      await expect(page.locator("pre code [data-token]").first()).toBeVisible();
      await shot(page, "shared-page");

      // a link that does not work
      await page.goto(`/s/${"A".repeat(43)}`);
      await expect(
        page.getByRole("heading", { level: 1, name: "This link does not work" }),
      ).toBeVisible();
      await shot(page, "shared-gone");
    });

    // a person of their own, so that the list is short and is the one the shots are about: a pinned chat, two
    // others (one with a fork nested under it), one archived, and one that works
    test("the person's own list: sections, the row's menu, Archived, and the delete dialog", async ({
      page,
      isMobile,
    }, info) => {
      const person = await aPerson(page, info, { user: "ada@example.com" });
      const pinned = "Review the migration plan for the orders service";
      const parent = "Add a dark mode toggle to the settings page";
      const fork = "Try the toggle as a switch instead";
      const archived = "Plan the quarterly dependency upgrade";
      const working = "Refactor the notification queue behind a trait";
      const tidy = await makeThread(person, archived);
      const pin = await makeThread(person, pinned);
      const root = await makeThread(person, parent);
      await makeThread(person, "Summarize last week's incidents");
      await forkThread(person, root, fork);
      await makeThread(person, working, "adam", true);
      const arrange = (id: string, body: unknown) =>
        rest(`${MOCK_URL}/api/threads/${id}/rail`, {
          method: "PATCH",
          body: JSON.stringify(body),
          headers: { "Content-Type": "application/json", Cookie: person.cookie },
        });
      expect((await arrange(pin, { pinned: true })).ok).toBe(true);
      expect((await arrange(tidy, { archived: true })).ok).toBe(true);

      await page.goto("/");
      await expect(agentPicker(page)).toBeVisible();
      await openThreadList(page);
      await expect(rowOf(page, fork)).toBeVisible();
      // the pointer rests on a row: its three dots show (a phone has no hover, and shows them always)
      if (!isMobile) await rowOf(page, parent).hover();
      await expect(rowMenuButton(page, parent)).toBeVisible();
      await shot(page, "rail", { hovering: true });

      const archivedToggle = page
        .getByRole("navigation", { name: "Threads" })
        .getByRole("button", { name: "Archived" });
      await archivedToggle.click();
      await expect(rowOf(page, archived)).toBeVisible();
      await rowOf(page, archived).scrollIntoViewIfNeeded();
      await shot(page, "rail-archived");
      await archivedToggle.click();

      await rowMenuButton(page, parent).click();
      await expect(page.getByRole("menu")).toBeVisible();
      await animationsDone(page);
      await shot(page, "rail-menu", { hovering: true });
      await page.keyboard.press("Escape");
      await expect(page.getByRole("menu")).toBeHidden();

      await rowMenuButton(page, pinned).click();
      await page.getByRole("menuitem", { name: "Delete", exact: true }).click();
      await expect(page.getByRole("alertdialog")).toBeVisible();
      await animationsDone(page);
      await shot(page, "delete-dialog");
      await page.getByRole("button", { name: "Cancel" }).click();
      await expect(page.getByRole("alertdialog")).toBeHidden();

      await rowMenuButton(page, working).click();
      await page.getByRole("menuitem", { name: "Delete", exact: true }).click();
      await expect(page.getByRole("alertdialog")).toContainText("still working");
      await animationsDone(page);
      await shot(page, "delete-working");
      await page.getByRole("button", { name: "Cancel" }).click();
    });

    test("search: the hits of a title, a description and messages, and a query with no match", async ({
      page,
    }, info) => {
      const person = await aPerson(page, info, { user: "ada@example.com" });
      const old = await makeThread(person, "Plan the quarterly dependency upgrade");
      await makeThread(person, "Review the migration plan for the orders service");
      // the mock's `Plan …` script: an answer that says "Plan: add a test", and a description a model wrote
      await makeThread(person, "Plan the session expiry test");
      await makeThread(person, "Summarize last week's incidents");
      const archive = await rest(`${MOCK_URL}/api/threads/${old}/rail`, {
        method: "PATCH",
        body: JSON.stringify({ archived: true }),
        headers: { "Content-Type": "application/json", Cookie: person.cookie },
      });
      expect(archive.ok).toBe(true);

      await pinSearchDates(page);
      await page.goto("/");
      await expect(agentPicker(page)).toBeVisible();
      await openThreadList(page);
      const box = page.getByRole("combobox", { name: "Search chats" });
      await box.fill("plan");
      await expect(page.getByRole("option").first()).toBeVisible();
      await expect(page.locator("mark").first()).toBeVisible();
      // the hits show the pinned day, not the day of the run
      await expect(page.getByRole("option").getByText("Dec 3").first()).toBeVisible();
      await animationsDone(page);
      await shot(page, "search");

      await box.fill("kiwi");
      await expect(page.getByText("No chats match “kiwi”.").first()).toBeVisible();
      await animationsDone(page);
      await shot(page, "search-empty");
    });

    // last: its thread is one more row in the list of the screens after it (none are)
    test("inline images: the pictures in the answer, the placeholder, the file that is left as a card", async ({
      page,
    }) => {
      // images in the words that mean files the agent shared with share_file: drawn in place, the file not
      // repeated as a card, a path nobody shared a small placeholder, the file no image names a card
      await startThread(page, "inline-images show me", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      for (const name of ["The list of people", "Matches list with percentages"]) {
        const inline = page.locator('[data-slot="agent-message"]').getByRole("img", { name });
        await expect
          .poll(() => inline.evaluate((el) => (el as HTMLImageElement).naturalWidth))
          .toBeGreaterThan(0);
      }
      // where the panel is docked, its Sources tab beside the answer lists all three files
      if (await panel(page).isVisible()) {
        await panelTab(page, "Sources").click();
        await expect(panel(page).getByRole("region", { name: "Files" })).toBeVisible();
      }
      await page.getByText("I checked the matches feature").evaluate(scrollToStart);
      // the chat scrolls, not the page: `scrollIntoView` moves every scrollable ancestor
      await page.evaluate(() => document.scrollingElement?.scrollTo(0, 0));
      await shot(page, "inline-images");
    });

    // last too: its thread is one more row in the list of the screens after it (none are)
    test("read aloud: the actions under a finished answer", async ({ page }) => {
      await startThread(page, "Fix the redirect loop after signing in");
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      // Hover only when the answer has come to rest. The log's turn replaces the optimistic one just after "Done" and slides
      // in. A `hover()` that meets it moving tries again with another scroll alignment, the transcript scrolls smoothly
      // after `hover()` has returned, and a scroll closes the tooltip.
      await finalTurn(page);
      await animationsDone(page);
      await conversation(page).getByRole("button", { name: "Read aloud" }).hover();
      // The tooltip is the hover state in the still. It opens on the pointer's move, a frame or more after `hover()` returns,
      // and then fades in: a still taken before it mounts has no tooltip (a fixed 120550 px of 1296000 differ). Wait for it
      // to be there, then for its fade to end (`shot` waits for the animations that exist when it looks, so the tooltip
      // must exist first).
      const tip = page.locator('[data-slot="tooltip-content"]').filter({ hasText: "Read aloud" });
      await expect(tip).toBeVisible();
      await expect(tip).toHaveAttribute("data-state", /open/);
      await animationsDone(page);
      await shot(page, "read-aloud", { hovering: true });
    });

    // last too: a session of its own, whose deployment serves only a newer application (ADR 0076)
    test("update required: the screen that takes the page", async ({ page, context }) => {
      const session = `screens-update-${uuidv7()}`;
      await fetch(`${MOCK_URL}/__mock/config?minClient=999.0.0&session=${session}`, {
        method: "POST",
      });
      await context.clearCookies({ name: "mock-registry" });
      await context.addCookies([
        { name: "mock-registry", value: session, url: "http://127.0.0.1:3000" },
      ]);
      await page.goto("/");
      await expect(page.locator('[data-slot="update-required"]')).toBeVisible();
      await shot(page, "update-required");
    });
  });
}
