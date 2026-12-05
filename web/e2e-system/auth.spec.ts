import { type APIResponse, expect, test } from "@playwright/test";
import { call } from "../e2e/rpc";
import { WEB } from "./env";
import {
  ALICE,
  agentMenu,
  agentPicker,
  BOB,
  badge,
  chooseAgent,
  errorLine,
  framesOf,
  openAgentMenu,
  resetDb,
  startThread,
  threadCount,
  threadId,
} from "./helpers";

test.beforeEach(resetDb);

/**
 * A stream that was refused before it opened: asked for JSON, it is the refusal's own 404, or a 200 whose items are the error
 * and carry no event (an item of the stream is all a refusal can be there). Either way no event of the thread reaches bob.
 */
async function expectNotOpened(res: APIResponse) {
  if (res.status() === 404) return;
  expect(res.status()).toBe(200);
  const items = (await res.json()) as { kind?: string }[];
  expect(items.filter((i) => i.kind === "event")).toEqual([]);
}

test("the proxy identity reaches the orchestrator", async ({ page }) => {
  await page.goto("/");
  // listAgents answered 200 through the app's rewrite, with the identity header
  await expect(agentPicker(page)).toBeVisible();
  await openAgentMenu(page);
  await expect(
    agentMenu(page).getByRole("group", { name: "Agents" }).getByRole("menuitemradio"),
  ).toContainText(["Coder", "Plain", "Gated"]);

  await chooseAgent(page, "Plain");
  await page.getByLabel("Message").fill("echo hello");
  await page.getByRole("button", { name: "Send" }).click();
  // the connect stream carries the header too: the events arrive and the badge follows
  await expect(badge(page)).toHaveText("Done");

  const frames = await framesOf(page.request, threadId(page));
  const user = frames.find((f) => f.event.type === "TEXT_MESSAGE_START");
  // the actor exactly, and when it was said (the event's own time, an RFC 3339 instant)
  expect(user?.event.metadata).toEqual({
    "vymalo.actor": { type: "user", name: ALICE },
    "vymalo.at": expect.stringMatching(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z$/),
  });
});

test.describe("without the proxy header", () => {
  test.use({ extraHTTPHeaders: {} });

  test("without the proxy header the UI shows the 401 problem, not a crash", async ({ page }) => {
    await page.goto("/");
    const alert = errorLine(page).filter({ hasText: "Could not load agents" });
    await expect(errorLine(page).filter({ hasText: "Could not load threads" })).toBeVisible();
    await expect(alert).toContainText("Could not load agents: missing X-Auth-Request-Email");
    await expect(alert.getByRole("button", { name: "Retry" })).toBeVisible();
    await expect(page.getByLabel("Message")).toBeVisible();
    expect(await threadCount()).toBe(0);

    // the app itself is still fine: nothing threw, Retry only asks again
    await alert.getByRole("button", { name: "Retry" }).click();
    await expect(alert).toContainText("Could not load agents:");
  });
});

test("bob does not see alice's threads", async ({ page, browser }) => {
  await startThread(page, "echo alice only", "Plain");
  await expect(badge(page)).toHaveText("Done");
  const id = threadId(page);

  const bob = await browser.newContext({
    baseURL: WEB,
    extraHTTPHeaders: { "X-Auth-Request-Email": BOB },
  });
  try {
    const bobPage = await bob.newPage();
    await bobPage.goto("/");
    await expect(bobPage.getByText("Your chats will show up here.")).toBeVisible();
    await expect(bobPage.getByText("echo alice only")).toHaveCount(0);

    await bobPage.goto(`/threads/${id}`);
    await expect(bobPage.getByText("Thread not found.")).toBeVisible();
    expect((await call(bob.request, "getThread", { threadId: id })).status()).toBe(404);
    await expectNotOpened(await call(bob.request, "connectThread", { threadId: id, mode: "run" }));
    // nor can bob run into it with the same id: existence is not leaked, the id is his to mint
    await expectNotOpened(
      await call(bob.request, "runAgent", {
        agentId: "plain",
        body: {
          threadId: id,
          runId: "run-x",
          messages: [{ id: "m-x", role: "user", content: "echo hijack" }],
        },
      }),
    );
  } finally {
    await bob.close();
  }
});
