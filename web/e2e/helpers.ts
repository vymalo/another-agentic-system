import { expect, type Locator, type Page, type TestInfo } from "@playwright/test";
import { uuidv7 } from "../src/lib/uuid";
import { rest } from "./rpc";

/** The app under test: the production build `pnpm test:e2e` starts. */
// nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
export const BASE_URL = "http://127.0.0.1:3000";

/** The mock orchestrator's own origin: its test hooks (`/__mock/…`) are reached here. */
// nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
export const MOCK_URL = "http://127.0.0.1:4010";

/** ADR 0008: the release channel travels in `forwardedProps` under this URI. */
export const RELEASE_CHANNELS_URI = "https://agents.vymalo.com/a2a/extensions/release-channels/v1";

export const THREAD_URL = /\/threads\/[0-9a-f-]{36}$/;

/** Start a thread from the home page with the given agent (default: the first, Adam). */
export async function startThread(page: Page, text: string, agent?: string) {
  await page.goto("/");
  await expect(agentPicker(page)).toBeVisible();
  if (agent) await chooseAgent(page, agent);
  await page.getByLabel("Message", { exact: true }).fill(text);
  await page.getByRole("button", { name: "Send" }).click();
  await expect(page).toHaveURL(THREAD_URL);
  await expectNoHorizontalScroll(page);
}

/** The page never scrolls sideways, on a phone or anywhere else. */
export async function expectNoHorizontalScroll(page: Page) {
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - window.innerWidth,
  );
  expect(overflow, "horizontal overflow in px").toBeLessThanOrEqual(0);
}

/**
 * Shared locators. Specs go through these (never a CSS selector), so a markup change touches this
 * file only. They rely on roles and accessible names: the button `Agent: <name>` (the picker in the
 * top bar, a menu), the label `Message`; buttons `Send`, `Stop`, `Threads` (phone), `Thread
 * options`, `Load older`, `Retry`; the link `New chat`; the `log` "Conversation"; the `status`
 * "Thread state: ..."; the `navigation` "Threads"; a check or CI report is a step, a `listitem`
 * named "Check: …" or "CI: …".
 */
export const badge = (page: Page) => page.getByRole("status", { name: /^Thread state:/ });

export const conversation = (page: Page) => page.getByRole("log", { name: "Conversation" });

/** The page's own error alerts (Next's route announcer is a `role="alert"` too: excluded). */
export const errorLine = (page: Page) =>
  page.getByRole("alert").and(page.locator(":not(#__next-route-announcer__)"));

/** The thread list. On a phone it is collapsed until `openThreadList` runs. */
export const threadList = (page: Page) => page.getByRole("navigation", { name: "Threads" });

/** One entry per thread in the list, in order (the "New chat" link and "Load older" excluded). */
export const threadRows = (page: Page) => threadList(page).getByRole("listitem");

/** Opens the thread list where it is a sheet (a phone); a no-op where it is always visible. */
export async function openThreadList(page: Page) {
  const toggle = page.getByRole("button", { name: "Threads", exact: true });
  if (await toggle.isVisible()) await toggle.click();
}

/** The agent turn of the log whose text contains `text` (its words, its steps and its cards). */
export const agentMessage = (page: Page, text: string) =>
  conversation(page).locator('[data-slot="agent-turn"]', { hasText: text });

/** `adam · coder-r47`: the agent's name and revision, once, at the top of its turn. */
export const actorLabel = (turn: Locator) => turn.locator('[data-slot="actor-label"]').first();

/** "Export JSON", an item of the thread's overflow menu: opens the menu and returns the item. */
export async function exportMenuItem(page: Page): Promise<Locator> {
  const item = page.getByRole("menuitem", { name: /Export JSON|Exporting…/ });
  if (!(await item.isVisible())) await page.getByRole("button", { name: "Thread options" }).click();
  await expect(item).toBeVisible();
  return item;
}

/** "Export Markdown", the item beside Export JSON: opens the menu and returns the item. */
export async function exportMarkdownItem(page: Page): Promise<Locator> {
  const item = page.getByRole("menuitem", { name: /Export Markdown|Preparing Markdown…/ });
  if (!(await item.isVisible())) await page.getByRole("button", { name: "Thread options" }).click();
  await expect(item).toBeVisible();
  return item;
}

/** The agent picker of the top bar: a button, "Agent: Adam", that opens a menu. */
export const agentPicker = (page: Page) => page.getByRole("button", { name: /^Agent:/ });

/** The open agent menu. */
export const agentMenu = (page: Page) => page.getByRole("menu");

const escapeRegExp = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** An item of the agent menu (an agent, a channel or a revision) by the start of its name. */
export const agentMenuItem = (page: Page, name: string) =>
  agentMenu(page).getByRole("menuitemradio", { name: new RegExp(`^${escapeRegExp(name)}\\b`) });

/**
 * Opens the agent menu (when it is not open) and returns it. Whether it is open is the button's
 * `aria-expanded`: a menu that was just closed stays on the page for its exit animation. (While it
 * is open the rest of the page is `aria-hidden`, the button included, hence `includeHidden`.)
 */
export async function openAgentMenu(page: Page) {
  const button = page.getByRole("button", { name: /^Agent:/, includeHidden: true });
  if ((await button.getAttribute("aria-expanded")) !== "true") await button.click();
  const menu = agentMenu(page);
  await expect(menu).toBeVisible();
  return menu;
}

/** Closes the agent menu with Escape and waits for it to be gone; the focus is back on its button. */
export async function closeAgentMenu(page: Page) {
  await page.keyboard.press("Escape");
  await expect(agentMenu(page)).toBeHidden();
  await expect(agentPicker(page)).toBeFocused();
}

/** Chooses an agent of a new chat by its name: opens the menu, clicks the agent; the menu closes. */
export async function chooseAgent(page: Page, name: string) {
  await openAgentMenu(page);
  await agentMenuItem(page, name).click();
  await expect(agentMenu(page)).toBeHidden();
}

/** Chooses a release (a channel or a revision) of the agent of a new chat. */
export async function chooseRelease(page: Page, value: string) {
  await openAgentMenu(page);
  await agentMenuItem(page, value).click();
  await expect(agentMenu(page)).toBeHidden();
}

/**
 * The right-hand panel of a thread: the header's toggle ("Thread details", `aria-expanded`), the panel
 * itself (a complementary landmark when docked, a dialog when it is a sheet; both are named "Thread
 * details"), its tabs and the separator that resizes it.
 */
export const panelToggle = (page: Page) => page.getByRole("button", { name: "Thread details" });
export const panel = (page: Page) =>
  page
    .getByRole("complementary", { name: "Thread details" })
    .or(page.getByRole("dialog", { name: "Thread details" }));
export const panelTab = (page: Page, name: "Activity" | "Sources" | "Subagents") =>
  panel(page).getByRole("tab", { name: new RegExp(`^${name}`) });
export const panelResizer = (page: Page) =>
  page.getByRole("separator", { name: "Resize the details panel" });

/**
 * The Activity tab of the panel: what the agents did, turn by turn, as a tree. The steps of a
 * turn are not in the conversation (it keeps one line per turn), so a spec that looks at a step
 * looks here: `showActivity` first, because on a phone the panel is a sheet that has to be opened.
 */
export const activityTab = (page: Page) => panel(page).getByRole("tabpanel", { name: "Activity" });

/** The failed chip of the line an agent turn keeps in the conversation: a button of its own beside the line's. */
export const turnFailedChip = (page: Page) =>
  page.locator(
    '[role="log"][aria-label="Conversation"] [data-slot="turn-summary-line"] [data-slot="failed-chip"]',
  );

/** The one line an agent turn keeps in the conversation: the button that opens its steps. */
export const turnSummaries = (page: Page) =>
  // not through the log's role: behind a phone's sheet the page is hidden from the accessibility tree
  page.locator('[role="log"][aria-label="Conversation"] [data-slot="turn-summary"]');

/** The sections of the Activity tab, one per agent turn that did something. */
export const turnSections = (page: Page) => activityTab(page).locator('[data-slot="turn-section"]');

/**
 * Makes the Activity tab show and returns it: the docked panel is open already on a wide window
 * (and is opened when the person closed it), a phone's sheet is opened by the header's toggle.
 */
export async function showActivity(page: Page): Promise<Locator> {
  if ((await panelToggle(page).getAttribute("aria-expanded")) !== "true") {
    await panelToggle(page).click();
  }
  await expect(panel(page)).toBeVisible();
  const tab = panelTab(page, "Activity");
  if ((await tab.getAttribute("aria-selected")) !== "true") await tab.click();
  return activityTab(page);
}

/** Closes the sheet of a phone, so the page behind it can be read and used again; a docked panel stays. */
export async function hideActivity(page: Page) {
  const sheet = page.getByRole("dialog", { name: "Thread details" });
  if (await sheet.isVisible()) {
    await page.keyboard.press("Escape");
    await expect(sheet).toBeHidden();
  }
}

/**
 * Waits for every finite animation on the page to end. axe reads colours as they are drawn, and a menu,
 * sheet or card that is fading in is not at its colours yet: on a loaded runner axe starts inside the
 * fade and measures muted text at 3.3:1 to 4.49:1. Infinite animations (a spinner, a caret) are left.
 */
export async function animationsDone(page: Page) {
  await page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter((a) => a.effect?.getComputedTiming().iterations !== Number.POSITIVE_INFINITY)
        .map((a) => a.finished.catch(() => undefined)),
    ),
  );
}

/**
 * A person of their own in the mock (`POST /__mock/config?user=`), with the roles of `me`: a session
 * named for the test and its try, so that the thread list is theirs alone and its order can be asserted
 * while the other tests, in parallel, write to the default person's. The page carries the session's
 * cookie, so what it makes is theirs.
 */
export type Person = { user: string; cookie: string };

export async function aPerson(
  page: Page,
  info: TestInfo,
  options: {
    me?: "user" | "read-only" | "admin" | "tool-maker" | "key-maker" | "eraser" | "linker";
    /** A second person in one test needs a name that tells them apart. */
    label?: string;
    /** Their address, where it is on show (a screenshot); by default one made of the test's own name. */
    user?: string;
  } = {},
): Promise<Person> {
  const { me = "user", label = "" } = options;
  const session = `e2e-${info.workerIndex}-${info.testId}-${info.retry}${label ? `-${label}` : ""}`;
  const user = options.user ?? `${session}@example.com`;
  const res = await page.request.post(
    `${MOCK_URL}/__mock/config?me=${me}&user=${user}&session=${session}`,
  );
  expect(res.ok()).toBe(true);
  await page.context().addCookies([{ name: "mock-registry", value: session, url: BASE_URL }]);
  return { user, cookie: `mock-registry=${session}` };
}

/**
 * A thread of `person`, made the way any AG-UI client makes one (the consumer mints the id). It is read up to
 * its end, or, for a script that works until it is told to stop (`slow …`), up to its start.
 */
export async function makeThread(
  person: Person,
  text: string,
  agent = "adam",
  /** The script works until it is told to stop: read up to its start. */
  running = text.startsWith("slow"),
): Promise<string> {
  const id = uuidv7();
  const res = await rest(`${MOCK_URL}/agui/agents/${agent}`, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Accept: "text/event-stream",
      Cookie: person.cookie,
    },
    body: JSON.stringify({
      threadId: id,
      runId: "run-1",
      messages: [{ id: "m-1", role: "user", content: text }],
    }),
  });
  expect(res.ok).toBe(true);
  if (!running) {
    await res.text();
    return id;
  }
  const reader = res.body?.getReader();
  const decoder = new TextDecoder();
  let seen = "";
  while (reader && !seen.includes("RUN_STARTED")) {
    const { value, done } = await reader.read();
    if (done) break;
    seen += decoder.decode(value);
  }
  await reader?.cancel();
  return id;
}

/**
 * "Fork from here" on the first turn of one of `person`'s threads, as the web asks for it: the fork's id.
 * A fork has its parent's title; `title` renames it, so that the two rows can be told apart.
 */
export async function forkThread(person: Person, parent: string, title?: string): Promise<string> {
  const log = await rest(`${MOCK_URL}/api/threads/${parent}/export`, {
    headers: { Cookie: person.cookie },
  });
  const events = ((await log.json()) as { events: { seq: number; kind: string }[] }).events;
  const after = events.find((e) => e.kind === "user_message")?.seq ?? 1;
  const res = await rest(`${MOCK_URL}/api/threads/${parent}/fork`, {
    method: "POST",
    headers: { "Content-Type": "application/json", Cookie: person.cookie },
    body: JSON.stringify({ after }),
  });
  expect(res.status).toBe(200);
  const id = ((await res.json()) as { id: string }).id;
  if (title) {
    const renamed = await rest(`${MOCK_URL}/api/threads/${id}`, {
      method: "PATCH",
      headers: { "Content-Type": "application/json", Cookie: person.cookie },
      body: JSON.stringify({ title }),
    });
    expect(renamed.status).toBe(200);
  }
  return id;
}

/** What a row's link says besides its title, for a screen reader (a fork, a thread that works, one that waits). */
const spoken = /\s*\((fork|working|waiting for you)\)/g;
const titled = (texts: string[]) => texts.map((t) => t.replace(spoken, "").trim());

/** The titles of the list's rows, in order, whatever section they are in. */
export const rowTitles = async (page: Page) =>
  titled(await threadList(page).locator('[data-slot="thread-row"] > a').allInnerTexts());

/** The titles of the rows under a section's heading (`Pinned`, `Chats`, `Archived`), nested ones included, in order. */
export const sectionTitles = async (page: Page, heading: "Pinned" | "Chats" | "Archived") =>
  titled(
    await threadList(page)
      .getByRole("heading", { name: heading, exact: true })
      .locator("xpath=ancestor::div[1]")
      .locator('[data-slot="thread-row"] > a')
      .allInnerTexts(),
  );

/** The row of a thread, found by its title's words. */
export const rowOf = (page: Page, title: string) =>
  threadList(page).locator('[data-slot="thread-row"]').filter({ hasText: title });

/** The three-dot button of a row, and the menu it opens. */
export const rowMenuButton = (page: Page, title: string) =>
  page.getByRole("button", { name: `More actions for ${title}` });

/** Opens a row's menu and returns it. */
export async function openRowMenu(page: Page, title: string) {
  const button = rowMenuButton(page, title);
  await button.click();
  const menu = page.getByRole("menu");
  await expect(menu).toBeVisible();
  return menu;
}

/** Chooses an item of a row's menu: the menu closes. */
export async function chooseRowAction(page: Page, title: string, item: string) {
  const menu = await openRowMenu(page, title);
  await menu.getByRole("menuitem", { name: item, exact: true }).click();
  await expect(page.getByRole("menu")).toBeHidden();
}
