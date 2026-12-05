import { expect, test } from "@playwright/test";
import {
  agentMenu,
  agentMenuItem,
  agentPicker,
  chooseAgent,
  chooseRelease,
  closeAgentMenu,
  openAgentMenu,
  RELEASE_CHANNELS_URI,
} from "./helpers";

test("the release group appears in the menu only for an agent with releases", async ({ page }) => {
  await page.goto("/");
  await chooseAgent(page, "Reviewer");
  await expect(agentPicker(page)).toHaveText(/Reviewer/);
  const menu = await openAgentMenu(page);
  await expect(menu.getByRole("group", { name: "Release" })).toHaveCount(0);
  await closeAgentMenu(page);

  await chooseAgent(page, "Adam");
  // the trigger names the release that will be used, so it is not a surprise
  await expect(agentPicker(page)).toHaveText(/Adam\s*·\s*production/);
  await openAgentMenu(page);
  const group = agentMenu(page).getByRole("group", { name: "Release" });
  await expect(group).toBeVisible();
  await expect(agentMenuItem(page, "production")).toBeChecked();
  await expect(agentMenuItem(page, "production")).toHaveAccessibleName("production — coder-r47");
  await expect(agentMenuItem(page, "staging")).not.toBeChecked();
  // the revisions are listed after the channels: 3 of them
  await expect(group.getByRole("menuitemradio", { name: /^coder-r\d+$/ })).toHaveCount(3);
});

test("the selected release is sent with the new thread", async ({ page }) => {
  await page.goto("/");
  await chooseRelease(page, "staging");
  await page.getByLabel("Message", { exact: true }).fill("Use staging");
  const request = page.waitForRequest(
    (r) => r.url().endsWith("/rpc/procedure.runAgent") && r.postDataJSON().agentId === "adam",
  );
  await page.getByRole("button", { name: "Send" }).click();
  const body = (await request).postDataJSON().body;
  // the release travels in forwardedProps under the extension URI (ADR 0008); the text is the message
  // (and the UI catalog, which every new thread is told about: e2e/catalog.spec.ts, and the tag of the
  // page the message was written on, ADR 0085: every message carries it)
  expect(body.forwardedProps).toMatchObject({ [RELEASE_CHANNELS_URI]: { release: "staging" } });
  expect(Object.keys(body.forwardedProps).sort()).toEqual(
    [RELEASE_CHANNELS_URI, "vymalo.locale", "vymalo.uiCatalog"].sort(),
  );
  expect(body.messages).toMatchObject([{ role: "user", content: "Use staging" }]);
  await expect(page).toHaveURL(/\/threads\//);
  // the agent picker of the top bar names the release, the turn names its revision
  await expect(page.getByText("adam · staging").first()).toBeVisible();
  await expect(page.getByText("adam · coder-r51").first()).toBeVisible();
});

test("an agent without releases sends no release", async ({ page }) => {
  await page.goto("/");
  await chooseAgent(page, "Reviewer");
  await page.getByLabel("Message", { exact: true }).fill("Review please");
  const request = page.waitForRequest(
    (r) => r.url().endsWith("/rpc/procedure.runAgent") && r.postDataJSON().agentId === "reviewer",
  );
  await page.getByRole("button", { name: "Send" }).click();
  // no release; the tag of the page the message was written on (ADR 0085) and the UI catalog, which
  // every new thread is told about, are what a new thread's first run carries
  expect(Object.keys((await request).postDataJSON().body.forwardedProps)).toEqual([
    "vymalo.locale",
    "vymalo.uiCatalog",
  ]);
});
