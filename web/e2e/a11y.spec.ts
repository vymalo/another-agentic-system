import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import AxeBuilder from "@axe-core/playwright";
import { chromium, expect, test } from "@playwright/test";
import lighthouse from "lighthouse";
import { uuidv7 } from "../src/lib/uuid";
import {
  agentPicker,
  animationsDone,
  aPerson,
  BASE_URL,
  badge,
  closeAgentMenu,
  conversation,
  MOCK_URL,
  makeThread,
  openAgentMenu,
  openThreadList,
  startThread,
} from "./helpers";
import { rest } from "./rpc";

async function finishedThreadUrl(): Promise<string> {
  // A thread the way any AG-UI client makes one: the consumer mints the id, the POST runs it.
  const id = uuidv7();
  const res = await rest(`${BASE_URL}/agui/agents/adam`, {
    method: "POST",
    headers: { "Content-Type": "application/json", Accept: "text/event-stream" },
    body: JSON.stringify({
      threadId: id,
      runId: "run-1",
      messages: [{ id: "m-1", role: "user", content: "Implement the thing" }],
    }),
  });
  if (!res.ok) throw new Error(`run refused: ${res.status}`);
  await res.text(); // the response ends with the run
  for (let i = 0; i < 100; i++) {
    const t = (await (await rest(`${BASE_URL}/api/threads/${id}`)).json()) as { state: string };
    if (t.state === "done") return `${BASE_URL}/threads/${id}`;
    await new Promise((r) => setTimeout(r, 200));
  }
  throw new Error("thread never finished");
}

async function axeViolations(page: import("@playwright/test").Page) {
  await animationsDone(page);
  const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
  return results.violations.filter((v) => v.impact === "serious" || v.impact === "critical");
}

for (const scheme of ["light", "dark"] as const) {
  test.describe(`accessibility (${scheme})`, () => {
    // a turn fades in for 160 ms: axe would read colours that are not at rest yet
    test.use({ colorScheme: scheme, contextOptions: { reducedMotion: "reduce" } });

    test("axe: new thread page has no serious violations", async ({ page }) => {
      await page.goto("/");
      await expect(agentPicker(page)).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: the search results (with a hit in each field, an archived thread and a mark) and the empty state have no serious violations", async ({
      page,
    }, info) => {
      const person = await aPerson(page, info);
      const first = await makeThread(person, "talk lantern alpha");
      await makeThread(person, "talk lantern bravo");
      const archive = await rest(`${MOCK_URL}/api/threads/${first}/rail`, {
        method: "PATCH",
        headers: { "Content-Type": "application/json", Cookie: person.cookie },
        body: JSON.stringify({ archived: true }),
      });
      expect(archive.ok).toBe(true);
      await page.goto("/");
      await expect(agentPicker(page)).toBeVisible();
      await openThreadList(page);
      const box = page.getByRole("combobox", { name: "Search chats" });
      await box.fill("lantern");
      await expect(page.getByRole("option").first()).toBeVisible();
      // a hit that is walked to has the selected colours
      await box.press("ArrowDown");
      await expect(page.getByRole("option").first()).toHaveAttribute("aria-selected", "true");
      expect(await axeViolations(page)).toEqual([]);
      await box.fill("qqqzzzvvv");
      await expect(page.getByText("No chats match “qqqzzzvvv”.").first()).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: the agent menu (open, on a new chat and on a thread) has no serious violations", async ({
      page,
    }) => {
      await page.goto("/");
      await openAgentMenu(page);
      await expect(page.getByRole("menuitemradio", { name: /^Adam/ })).toBeChecked();
      expect(await axeViolations(page)).toEqual([]);
      await closeAgentMenu(page);

      await startThread(page, "Implement the thing");
      await expect(badge(page)).toHaveText("Done");
      await openAgentMenu(page);
      await expect(page.getByRole("group", { name: "Agents" })).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a thread's agent menu while the agent works (the other agents disabled, with the reason) has no serious violations", async ({
      page,
    }) => {
      await startThread(page, "Refactor the module");
      await expect(badge(page)).toHaveText("Working…");
      await openAgentMenu(page);
      await expect(page.getByText(/The agent is working/)).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: the turn's actions (shown, and the fork one disabled), the question about another agent and a fork with its divider have no serious violations", async ({
      page,
    }) => {
      // a turn that is going on: Fork from here is disabled
      await startThread(page, "Refactor the module");
      await expect(badge(page)).toHaveText("Working…");
      const fork = conversation(page).getByRole("button", { name: "Fork from here" });
      await expect(fork).toBeDisabled();
      await fork.focus();
      expect(await axeViolations(page)).toEqual([]);
      await page.getByRole("button", { name: "Stop" }).click();
      await expect(badge(page)).toHaveText("Stopped");

      // the question before a fork onto another agent
      await expect(fork).toBeEnabled();
      await openAgentMenu(page);
      await page.getByRole("menuitemradio", { name: /^Reviewer/ }).click();
      // the menu has faded out and the question has faded in: axe reads the colours as they are drawn
      await expect(page.getByRole("menu")).toBeHidden();
      await expect(page.getByRole("alertdialog")).toHaveCSS("opacity", "1");
      expect(await axeViolations(page)).toEqual([]);
      await page.getByRole("button", { name: "Cancel" }).click();
      await expect(page.getByRole("alertdialog")).toBeHidden();

      // the fork: the copied conversation, the divider, the turn's actions
      await fork.click();
      await expect(conversation(page).locator('[data-slot="fork-divider"]')).toBeVisible();
      await expect(badge(page)).toHaveText("Done");
      await conversation(page).getByRole("button", { name: "Fork from here" }).first().focus();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a finished thread (its composer open) has no serious violations", async ({
      page,
    }) => {
      await startThread(page, "Implement the thing");
      await expect(badge(page)).toHaveText("Done");
      // a thread never locks: the box is there to be checked with the rest of the page
      await expect(page.getByLabel("Message", { exact: true })).toBeEnabled();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a thread on its second job has no serious violations", async ({ page }) => {
      await startThread(page, "echo first");
      await expect(badge(page)).toHaveText("Done");
      await page.getByLabel("Message", { exact: true }).fill("echo and now more");
      await page.getByRole("button", { name: "Send" }).click();
      await expect(conversation(page).getByText("echo and now more")).toBeVisible();
      await expect(badge(page)).toHaveText("Done");
      await expect(page.getByLabel("Message", { exact: true })).toBeEnabled();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a blocked thread has no serious violations", async ({ page }) => {
      await startThread(page, "ask which branch");
      await expect(badge(page)).toHaveText("Your turn");
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a thread being verified (pending check, counter) has no serious violations", async ({
      page,
    }) => {
      await startThread(page, "verify-wait ship it", "Reviewer");
      await expect(badge(page)).toHaveText("Checking the work…");
      await expect(
        page.getByRole("listitem", { name: "Check: CI, attempt 1, pending" }),
      ).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a thread waiting for its verifier agent has no serious violations", async ({
      page,
    }) => {
      await startThread(page, "verify-reviewed-wait ship it", "Reviewer");
      await expect(badge(page)).toHaveText("Checking the work…");
      await expect(
        page.getByRole("listitem", { name: "Check: Verifier, attempt 1, pending" }),
      ).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a finished thread with a replaced and a stale check has no serious violations", async ({
      page,
    }) => {
      await startThread(page, "verify-ci-stale ship it", "Reviewer");
      // eleven steps 400 ms apart: about the default wait, too close under a loaded runner
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      await expect(
        page.getByRole("listitem", { name: "Check: CI, attempt 1, failed, stale" }),
      ).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a finished thread with CI report cards (red, then green, with links) has no serious violations", async ({
      page,
    }) => {
      test.setTimeout(60_000);
      await startThread(page, "verify-ci fix the login", "Reviewer");
      await expect(badge(page)).toHaveText("Done", { timeout: 30_000 });
      await expect(page.getByRole("listitem", { name: "CI: ci/build, failure" })).toBeVisible();
      await expect(page.getByRole("listitem", { name: "CI: ci/build, success" })).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a thread that failed its checks (findings, stale-free) has no serious violations", async ({
      page,
    }) => {
      test.setTimeout(60_000);
      await startThread(page, "verify-red fix the login", "Reviewer");
      await expect(badge(page)).toHaveText("Failed", { timeout: 30_000 });
      await expect(page.getByText("Checks failed after 3 attempts")).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a refused A2UI surface has no serious violations", async ({ page }) => {
      await startThread(page, "ui-bad now", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      await page.getByText("Raw operations").click();
      await expect(page.getByText(/Interface not shown:/)).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: the placeholder of a surface that needs a newer version of the app has no serious violations", async ({
      page,
    }) => {
      await startThread(page, "catalog-newer now", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      await expect(
        page.getByRole("group", { name: "Interface needs a newer version of the app" }),
      ).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a Choices (unanswered, answered but not sent, and the person's answers) has no serious violations", async ({
      page,
    }) => {
      await startThread(page, "choices now", "Reviewer");
      await expect(badge(page)).toHaveText("Your turn");
      await expect(page.getByRole("radiogroup", { name: "Which database?" })).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
      await page.getByText("Postgres", { exact: true }).click();
      await page.getByText("Keycloak", { exact: true }).click();
      await page.getByLabel("Your own answer to: Where does it run?").fill("bare metal");
      await expect(page.getByRole("button", { name: "Send answers" })).toBeEnabled();
      expect(await axeViolations(page)).toEqual([]);
      await page.getByRole("button", { name: "Send answers" }).click();
      await expect(badge(page)).toHaveText("Done");
      await expect(page.locator('[data-slot="answer-bubble"]')).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a form of version 5 (typed answers, a free box, limits) and an image deck with a searchable list have no serious violations", async ({
      page,
    }) => {
      await startThread(page, "choices-v5 now", "Reviewer");
      await expect(badge(page)).toHaveText("Your turn");
      await expect(page.getByRole("radiogroup", { name: "Which database?" })).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
      await page.getByText("Development", { exact: true }).click();
      await page.getByLabel("What is the project called?").fill("Quokka");
      expect(await axeViolations(page)).toEqual([]);

      await startThread(page, "choices-deck now", "Reviewer");
      await expect(badge(page)).toHaveText("Your turn");
      await expect(page.getByRole("radiogroup", { name: "Which layout?" })).toBeVisible();
      await page.getByRole("combobox", { name: "Which ways to log in?" }).click();
      await expect(page.getByRole("listbox")).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: the five kinds of question of version 7 (open, with answers held back, answered, and read back) have no serious violations", async ({
      page,
    }) => {
      await startThread(page, "choices-v7 now", "Reviewer");
      await expect(badge(page)).toHaveText("Your turn");
      await expect(page.getByRole("radiogroup", { name: "Delete the old branch?" })).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
      // a number that is out of range, with its words under it, and the held button
      const budget = page.getByRole("textbox", { name: /What is the monthly budget/ });
      await budget.fill("1500");
      await expect(page.getByText("The most is 1000 EUR.")).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
      // a day out of range, a point of the scale chosen, a rank moved
      await page.getByLabel(/When should it ship/).fill("2027-01-02");
      await expect(page.getByText("The latest day is 2026-12-31.")).toBeVisible();
      await page.getByText("7", { exact: true }).click();
      await page.getByRole("button", { name: "Move Risk up" }).click();
      expect(await axeViolations(page)).toEqual([]);
      // all valid, sent, and read back: the form as it was answered and the person's answer
      await budget.fill("250.5");
      await page.getByLabel(/When should it ship/).fill("2026-12-15");
      await page.getByRole("button", { name: "Send answers" }).click();
      await expect(badge(page)).toHaveText("Done");
      await expect(page.locator('[data-slot="answer-bubble"]')).toBeVisible();
      await expect(page.locator('[data-slot="answer-rank"]')).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a question that shows a picture, a diagram, cards and a chart has no serious violations (open, and answered)", async ({
      page,
    }) => {
      await startThread(page, "choices-v8 now", "Reviewer");
      await expect(badge(page)).toHaveText("Your turn");
      const group = page.getByRole("radiogroup", { name: "Which layout should I keep?" });
      await expect(group.getByRole("img", { name: /^The people screen today/ })).toBeVisible();
      await expect(group.locator('[data-slot="mermaid-image"]')).toBeVisible();
      await expect(
        page.getByRole("radiogroup", { name: "Ship the list behind a flag?" }).getByText("Data", {
          exact: true,
        }),
      ).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
      // answered: the form no longer takes input and what it showed is still there to read
      await group.getByText("The list", { exact: true }).click();
      await page.getByRole("button", { name: "Send answers" }).click();
      await expect(badge(page)).toHaveText("Done", { timeout: 15_000 });
      await expect(group.getByRole("img", { name: /^The people screen today/ })).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a plan (one checklist, a dropped step with its note, the Plan tab) and a surface refused by version 8 have no serious violations", async ({
      page,
    }) => {
      await startThread(page, "plan now", "Reviewer");
      await expect(badge(page)).toHaveText("Your turn");
      await expect(page.getByRole("region", { name: "Plan from reviewer" }).last()).toContainText(
        "1 of 4 done",
      );
      expect(await axeViolations(page)).toEqual([]);
      await page.getByLabel("Message", { exact: true }).fill("carry on");
      await page.getByRole("button", { name: "Send" }).click();
      await expect(badge(page)).toHaveText("Done", { timeout: 20_000 });
      // the person wrote in between: two drawings, the first as they saw it, and axe reads both
      await expect(page.getByRole("region", { name: "Plan from reviewer" })).toHaveCount(2);
      const plan = page.getByRole("region", { name: "Plan from reviewer" }).last();
      await expect(plan).toContainText("2 of 5 done");
      await expect(plan.locator('li[data-state="dropped"]')).toContainText("Dropped");
      expect(await axeViolations(page)).toEqual([]);
      // the same plan pinned in the panel (a sheet on a phone, docked beside the chat elsewhere)
      const toggle = page.getByRole("button", { name: "Thread details" });
      if ((await toggle.getAttribute("aria-expanded")) !== "true") await toggle.click();
      await page.getByRole("tab", { name: /^Plan/ }).click();
      await expect(page.getByRole("tabpanel")).toContainText("2 of 5 done");
      expect(await axeViolations(page)).toEqual([]);
      await startThread(page, "choices-v8-bad now", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      await expect(page.locator("[data-rule]")).toHaveCount(2);
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: an answer of words, cards and a graph has no serious violations (the graph drawn, its source open)", async ({
      page,
    }) => {
      await startThread(page, "cards-mermaid please", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      const ui = page.getByRole("region", { name: "Interface from reviewer" });
      await expect(ui.getByRole("img", { name: "How a request meets a session" })).toBeVisible();
      await expect(ui.getByRole("list").getByRole("listitem")).toHaveCount(3);
      expect(await axeViolations(page)).toEqual([]);
      await ui.getByText("Diagram source").click();
      await expect(ui.locator('[data-slot="mermaid-code"]')).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: files the agent made (an image, a text preview, an archive), the Sources panel and an Image in an answer have no serious violations", async ({
      page,
    }) => {
      await startThread(page, "files make some", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      await expect(page.locator('[data-slot="file-text"]')).toContainText("Results of the run");
      await expect(page.getByRole("img", { name: "results.png" })).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
      // open by itself on a wide window, a sheet to open on a phone
      const toggle = page.getByRole("button", { name: "Thread details" });
      if ((await toggle.getAttribute("aria-expanded")) !== "true") await toggle.click();
      await page.getByRole("tab", { name: /^Sources/ }).click();
      await expect(page.getByRole("region", { name: "Files" })).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);

      await startThread(page, "file-image make a chart", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      const ui = page.getByRole("region", { name: "Interface from reviewer" });
      await expect(
        ui.getByRole("img", { name: "A chart of the results of the run" }),
      ).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a file that was not kept (the card, the error) and a refused Image have no serious violations", async ({
      page,
    }) => {
      await startThread(page, "file-lost now", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      await expect(page.getByText("the file is too large to keep")).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
      await startThread(page, "file-image-foreign now", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      await expect(page.getByText(/Interface not shown:/)).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a graph that does not parse, and a refused Cards, have no serious violations", async ({
      page,
    }) => {
      await startThread(page, "mermaid-bad now", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      await expect(page.getByText("The graph could not be drawn.")).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
      await startThread(page, "cards-bad now", "Reviewer");
      await expect(badge(page)).toHaveText("Done");
      await expect(page.getByText(/Interface not shown:/)).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });

    test("axe: a thread with an A2UI surface has no serious violations (waiting, then finished)", async ({
      page,
    }) => {
      await startThread(page, "ui pick one", "Reviewer");
      await expect(badge(page)).toHaveText("Your turn");
      const ui = page.getByRole("region", { name: "Interface from reviewer" });
      await expect(ui.getByRole("button", { name: "Go" })).toBeEnabled();
      expect(await axeViolations(page)).toEqual([]);
      await ui.getByRole("button", { name: "Go" }).click();
      await expect(badge(page)).toHaveText("Done");
      await expect(ui.getByRole("button", { name: "Go" })).toBeDisabled();
      expect(await axeViolations(page)).toEqual([]);
    });
  });
}

/*
 * The theme is the person's choice, FORCED (not only emulated through the media feature): "dark chosen on a light device"
 * and "light chosen on a dark device" must pass axe on the main screens, with the account menu (and its Theme group) open.
 */
for (const [device, chosen] of [
  ["light", "dark"],
  ["dark", "light"],
] as const) {
  test.describe(`accessibility (${chosen} chosen on a ${device} device)`, () => {
    test.use({ colorScheme: device, contextOptions: { reducedMotion: "reduce" } });
    test.beforeEach(async ({ page }) => {
      await page.addInitScript((value) => localStorage.setItem("chat.theme", value), chosen);
    });

    test("axe: a new thread, a finished thread and the account menu have no serious violations", async ({
      page,
      isMobile,
    }) => {
      await page.goto("/");
      await expect(agentPicker(page)).toBeVisible();
      await expect(page.locator("html")).toHaveAttribute("data-theme", chosen);
      expect(await axeViolations(page)).toEqual([]);

      await startThread(page, "Implement the thing");
      await expect(badge(page)).toHaveText("Done");
      await expect(page.locator("html")).toHaveAttribute("data-theme", chosen);
      expect(await axeViolations(page)).toEqual([]);

      if (isMobile) {
        await page.getByRole("button", { name: "Threads", exact: true }).click();
        await expect(page.getByRole("dialog", { name: "Threads" })).toBeVisible();
      }
      await page.getByRole("button", { name: /^Account: / }).click();
      await expect(page.getByRole("group", { name: "Theme" })).toBeVisible();
      await expect(page.getByRole("menuitemradio", { name: "System" })).toBeVisible();
      expect(await axeViolations(page)).toEqual([]);
    });
  });
}

/**
 * Lighthouse's accessibility audit of `url` in a browser of the given colour scheme and form factor.
 * `watch` is a selector that must have been on the audited page at some point of the audit.
 */
async function lighthouseScore(opts: {
  url: string;
  scheme: "light" | "dark";
  port: number;
  mobile?: boolean;
  watch?: string;
}): Promise<{ score: number; failing: string[]; saw: boolean }> {
  const { url, scheme, port, mobile = false, watch } = opts;
  // A persistent context is the browser's default context, which is where Lighthouse opens
  // its tab, so the colour scheme emulated here applies to the audited page.
  const userDataDir = mkdtempSync(path.join(tmpdir(), "lh-"));
  const context = await chromium.launchPersistentContext(userDataDir, {
    args: [`--remote-debugging-port=${port}`],
    colorScheme: scheme,
  });
  try {
    const audited: boolean[] = [];
    let saw = false;
    const watchers: ReturnType<typeof setInterval>[] = [];
    context.on("page", (p) => {
      p.on("load", () => {
        if (p.url() !== url) return;
        void p
          .evaluate(() => matchMedia("(prefers-color-scheme: dark)").matches)
          .then((dark) => audited.push(dark))
          .catch(() => {});
        if (!watch) return;
        watchers.push(
          setInterval(() => {
            void p
              .evaluate((selector) => document.querySelector(selector) !== null, watch)
              .then((found) => {
                if (found) saw = true;
              })
              .catch(() => {});
          }, 250),
        );
      });
    });
    const result = await lighthouse(
      url,
      { port, onlyCategories: ["accessibility"], output: "json", logLevel: "error" },
      {
        extends: "lighthouse:default",
        settings: mobile
          ? { formFactor: "mobile" }
          : { formFactor: "desktop", screenEmulation: { disabled: true } },
      },
    );
    for (const w of watchers) clearInterval(w);
    expect(audited.length, "Lighthouse loaded the page in the emulated context").toBeGreaterThan(0);
    expect(audited.every((dark) => dark === (scheme === "dark"))).toBe(true);
    const lhr = result?.lhr;
    const failing = Object.values(lhr?.audits ?? {})
      .filter((a) => a.score !== null && a.score < 1 && a.scoreDisplayMode === "binary")
      .map((a) => `${a.id}: ${a.title}`);
    return { score: lhr?.categories.accessibility?.score ?? 0, failing, saw };
  } finally {
    await context.close();
    rmSync(userDataDir, { recursive: true, force: true });
  }
}

test.describe("Lighthouse accessibility on the thread page", () => {
  test.describe.configure({ mode: "serial" });

  const runs = [
    { scheme: "light", port: 9222 },
    { scheme: "dark", port: 9223 },
  ] as const;

  for (const { scheme, port } of runs) {
    test(`score is at least 95 (${scheme})`, async () => {
      test.setTimeout(120_000);
      const url = await finishedThreadUrl();
      const { score, failing } = await lighthouseScore({ url, scheme, port });
      test.info().annotations.push({ type: "score", description: `${scheme}: ${score}` });
      expect(score, `failing audits: ${failing.join("; ")}`).toBeGreaterThanOrEqual(0.95);
    });
  }
});

/** A thread whose agent is writing its reply and never finishes (until Stop): the draft is on the page. */
async function writingThreadUrl(): Promise<{ url: string; id: string }> {
  const id = uuidv7();
  const res = await rest(`${BASE_URL}/agui/agents/adam`, {
    method: "POST",
    headers: { "Content-Type": "application/json", Accept: "text/event-stream" },
    body: JSON.stringify({
      threadId: id,
      runId: "run-1",
      messages: [{ id: "m-1", role: "user", content: "stream-hold write the plan" }],
    }),
  });
  if (!res.ok) throw new Error(`run refused: ${res.status}`);
  await res.body?.cancel();
  return { url: `${BASE_URL}/threads/${id}`, id };
}

// The words of a reply that is still being written (live text, ADR 0027) are on the page: a draft
// the page was told by the sender's refresh a moment after it connected, with its caret.
test.describe("Lighthouse accessibility with a reply being written", () => {
  test.describe.configure({ mode: "serial" });

  const runs = [
    { scheme: "light", mobile: false, port: 9224 },
    { scheme: "dark", mobile: false, port: 9225 },
    { scheme: "light", mobile: true, port: 9226 },
    { scheme: "dark", mobile: true, port: 9227 },
  ] as const;

  for (const { scheme, mobile, port } of runs) {
    const device = mobile ? "phone" : "desktop";
    test(`score is at least 95 (${scheme}, ${device})`, async () => {
      test.setTimeout(120_000);
      const { url, id } = await writingThreadUrl();
      try {
        const { score, failing, saw } = await lighthouseScore({
          url,
          scheme,
          port,
          mobile,
          watch: '[data-slot="agent-draft"]',
        });
        expect(saw, "the audited page showed the draft").toBe(true);
        test
          .info()
          .annotations.push({ type: "score", description: `${scheme} ${device}: ${score}` });
        expect(score, `failing audits: ${failing.join("; ")}`).toBeGreaterThanOrEqual(0.95);
      } finally {
        await rest(`${BASE_URL}/api/threads/${id}/cancel`, { method: "POST" });
      }
    });
  }
});
