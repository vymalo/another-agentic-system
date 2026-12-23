import AxeBuilder from "@axe-core/playwright";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { watchCsp } from "./csp";
import { animationsDone, aPerson, BASE_URL, MOCK_URL } from "./helpers";

/*
 * Editing a model in the admin area (ADR 0045), by keyboard, against the mock's Platform API: save, a change made
 * meanwhile, and leaving with unsaved changes.
 */

const WRITER = ["platform:agents.read", "platform:models.write", "platform:secrets.pick"];
const EDIT = "/admin/models?name=gateway&edit";
const EVERY = [...WRITER, "platform:toolproviders.write", "platform:policies.write"];
const PODS = [...WRITER, "platform:environments.write", "platform:securityprofiles.write"];
const REACH = [...WRITER, "platform:tooluniverses.write", "platform:routes.write"];

async function writer(page: Page, info: TestInfo) {
  const person = await aPerson(page, info);
  const session = person.cookie.split("=")[1];
  const set = async (body: unknown) => {
    const res = await page.request.post(`${MOCK_URL}/__mock/platform?session=${session}`, {
      data: body,
    });
    expect(res.ok()).toBe(true);
  };
  await set({ permissions: WRITER });
  await page.route("**/config.json", (route) =>
    route.fulfill({ json: { platformApiUrl: BASE_URL } }),
  );
  return set;
}

const title = (page: Page) => page.getByRole("textbox", { name: "Title" });

async function retitle(page: Page, text: string) {
  await title(page).press("ControlOrMeta+a");
  await title(page).pressSequentially(text);
}

test("a model is edited and saved by keyboard alone", async ({ page }, info) => {
  await writer(page, info);
  const violations = await watchCsp(page);
  await page.goto("/admin/models?name=gateway");
  await page.getByRole("link", { name: "Edit" }).press("Enter");
  await retitle(page, "Main gateway");
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page).toHaveURL(`${BASE_URL}/admin/models?name=gateway`);
  await expect(page.getByRole("heading", { name: "Main gateway" })).toBeVisible();
  // the extra history entry of the unsaved changes is gone: back is the page before the form
  await page.goBack();
  await expect(page).toHaveURL(`${BASE_URL}/admin/models?name=gateway`);
  await expect(page.getByRole("button", { name: "Save" })).toHaveCount(0);
  expect(await violations()).toEqual([]);
});

test("a change made meanwhile is shown, and nothing typed is lost", async ({ page }, info) => {
  const set = await writer(page, info);
  await page.goto(EDIT);
  await retitle(page, "Mine");
  await set({ change: { at: "models/gateway", form: { title: "Theirs" } } });
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await page.getByRole("button", { name: /Load the new version/ }).press("Enter");
  await expect(title(page)).toHaveValue("Mine");
  await expect(page.getByRole("button", { name: "Save" })).toBeDisabled();
  await page.getByRole("radio", { name: "Take theirs: Theirs" }).press("Space");
  await expect(title(page)).toHaveValue("Theirs");
  await page.getByRole("radio", { name: "Keep mine: Mine" }).press("Space");
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page.getByRole("heading", { name: "Mine" })).toBeVisible();
});

test("leaving with changes asks first: a link and the browser's back", async ({ page }, info) => {
  await writer(page, info);
  await page.goto("/admin/models");
  await page.getByRole("link", { name: "Gateway", exact: true }).press("Enter");
  await page.getByRole("link", { name: "Edit" }).press("Enter");
  await retitle(page, "Mine");
  const asked = page.getByRole("alertdialog", { name: "Leave without saving?" });
  for (const leave of [
    () => page.getByRole("link", { name: "Policies" }).press("Enter"),
    () => page.goBack(),
  ]) {
    await leave();
    await expect(asked).toBeVisible();
    await asked.getByRole("button", { name: "Stay" }).press("Enter");
    await expect(asked).toBeHidden();
    await expect(title(page)).toHaveValue("Mine");
  }
  await page.goBack();
  await asked.getByRole("button", { name: "Leave" }).press("Enter");
  await expect(page.getByRole("button", { name: "Save" })).toHaveCount(0);
  await page.getByRole("link", { name: "Edit" }).press("Enter");
  await retitle(page, "Again");
  await page.getByRole("link", { name: "Policies" }).press("Enter");
  await asked.getByRole("button", { name: "Leave" }).press("Enter");
  await expect(page).toHaveURL(`${BASE_URL}/admin/policies`);
});

test("a model is created and deleted by keyboard alone", async ({ page }, info) => {
  await writer(page, info);
  await page.goto("/admin/models");
  await page.getByRole("link", { name: "New model" }).press("Enter");
  await page.getByRole("textbox", { name: "Name" }).pressSequentially("spare");
  await title(page).pressSequentially("Spare");
  await page.getByRole("textbox", { name: "Base URL" }).pressSequentially("https://a.example/v1");
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page.getByRole("heading", { name: "Spare" })).toBeVisible();
  await page.getByRole("button", { name: "Delete" }).press("Enter");
  const dialog = page.getByRole("alertdialog", { name: "Delete model spare?" });
  await dialog.getByRole("textbox").pressSequentially("spare");
  await animationsDone(page);
  const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
  expect(
    results.violations.filter((v) => v.impact === "serious" || v.impact === "critical"),
  ).toEqual([]);
  await dialog.getByRole("textbox").press("Enter");
  await expect(page).toHaveURL(`${BASE_URL}/admin/models`);
  await expect(page.getByRole("link", { name: "Spare" })).toHaveCount(0);
});

test("a tool server and a policy are edited by keyboard, and the forms pass axe", async ({
  page,
}, info) => {
  const set = await writer(page, info);
  await set({ permissions: EVERY });
  const clean = async () => {
    await animationsDone(page);
    const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
    expect(
      results.violations.filter((v) => v.impact === "serious" || v.impact === "critical"),
    ).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
  };
  await page.goto("/admin/tool-servers?name=search&edit");
  await page.getByRole("textbox", { name: "New header name" }).pressSequentially("X-Api-Key");
  await page.keyboard.press("Enter");
  const key = page.getByRole("combobox", { name: "Secret key for X-Api-Key" });
  await key.selectOption({ label: "local-model / URL" });
  await page.getByRole("checkbox", { name: /starts without it/ }).press("Space");
  await clean();
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page.getByText("X-Api-Key: Secret local-model, key URL")).toBeVisible();

  await page.goto("/admin/policies");
  await page.getByRole("link", { name: "New policy" }).press("Enter");
  await page.getByRole("textbox", { name: "Name" }).pressSequentially("ops");
  await title(page).pressSequentially("Operators");
  await page.getByRole("textbox", { name: "Audience" }).pressSequentially("agent.use:ops");
  await clean();
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page.getByRole("heading", { name: "Operators" })).toBeVisible();
});

test("an environment and a security profile are made by keyboard, and their forms pass axe", async ({
  page,
}, info) => {
  const set = await writer(page, info);
  await set({ permissions: PODS });
  const clean = async () => {
    await animationsDone(page);
    const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
    expect(
      results.violations.filter((v) => v.impact === "serious" || v.impact === "critical"),
    ).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
  };
  const type = (name: string, text: string) =>
    page.getByRole("textbox", { name }).pressSequentially(text);
  await page.goto("/admin/environments?new");
  await type("Name", "bulk");
  await type("Memory limit", "2Gi");
  await page.getByRole("button", { name: "Add volume" }).press("Enter");
  const row = page.getByRole("group", { name: "volume 1" });
  await row.getByRole("textbox", { name: "Name" }).fill("data");
  await type("Mount path", "/data");
  await type("Size", "1Gi");
  await clean();
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page.getByRole("heading", { name: "bulk" })).toBeVisible();

  await page.goto("/admin/security-profiles?new");
  await type("Name", "tight");
  await type("Title", "Tight");
  await page.getByRole("checkbox", { name: "Images need a digest" }).press("Space");
  await clean();
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page.getByRole("heading", { name: "Tight" })).toBeVisible();
});

test("a tool universe and a route are made by keyboard, and their forms pass axe", async ({
  page,
}, info) => {
  const set = await writer(page, info);
  await set({ permissions: REACH });
  const clean = async () => {
    await animationsDone(page);
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(
      true,
    );
  };
  const enter = async (name: string, value: string) => {
    await page.getByRole("textbox", { name, exact: true }).pressSequentially(value);
  };

  await page.goto("/admin/tool-universes?new");
  await enter("Name", "reading");
  await enter("New server name", "docs");
  await page.getByRole("textbox", { name: "New server name" }).press("Enter");
  await enter("Address", "https://docs.example.com/mcp");
  await clean();
  await page.getByRole("button", { name: "Remove server docs" }).press("Enter");
  await expect(page.getByRole("button", { name: "Add server" })).toBeFocused();
  await enter("New server name", "search");
  await page.getByRole("button", { name: "Add server" }).press("Enter");
  await enter("Tool server", "search");
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page).toHaveURL(`${BASE_URL}/admin/tool-universes?name=reading`);

  await page.goto("/admin/routes?new");
  await enter("Name", "docs");
  await enter("Agent", "chat");
  await enter("Route provider", "external");
  await enter("Hostnames", "docs.agents.example.com");
  await clean();
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page).toHaveURL(`${BASE_URL}/admin/routes?name=docs`);
});

for (const scheme of ["light", "dark"] as const) {
  test(`axe (${scheme}): the form and a conflict are clean and do not scroll sideways`, async ({
    page,
  }, info) => {
    await page.emulateMedia({ colorScheme: scheme });
    const set = await writer(page, info);
    const clean = async () => {
      await animationsDone(page);
      const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
      expect(
        results.violations.filter((v) => v.impact === "serious" || v.impact === "critical"),
      ).toEqual([]);
      expect(
        await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth),
      ).toBe(true);
    };
    await page.goto(EDIT);
    await retitle(page, "Mine");
    await clean();
    await set({ change: { at: "models/gateway", form: { title: "Theirs" } } });
    await page.getByRole("button", { name: "Save" }).press("Enter");
    await page.getByRole("button", { name: /Load the new version/ }).press("Enter");
    await page.getByRole("radio", { name: "Take theirs: Theirs" }).waitFor();
    await clean();
  });
}

const CODERS = ["platform:agents.read", "platform:agents.write", "platform:secrets.pick"];

test("a coder is created and then edited by keyboard alone", async ({ page }, info) => {
  const set = await writer(page, info);
  await set({ permissions: CODERS });
  const violations = await watchCsp(page);
  await page.goto("/admin");
  await page.getByRole("link", { name: "New coder" }).press("Enter");
  const box = (name: string) => page.getByRole("textbox", { name, exact: true });
  await box("Name").pressSequentially("fixer");
  await box("Title").pressSequentially("Fixer");
  await page.getByRole("combobox", { name: "Model endpoint" }).selectOption("gateway");
  await box("Model alias").pressSequentially("a-model");
  await box("GitHub App client ID").pressSequentially("Iv1.x");
  await page.getByRole("combobox", { name: "GitHub App private key" }).selectOption({ index: 1 });
  await box("Owners").pressSequentially("example");
  await page.getByRole("combobox", { name: "Policy" }).selectOption("developers");
  await page.getByRole("combobox", { name: "Security profile" }).selectOption("restricted");
  await animationsDone(page);
  expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page).toHaveURL(`${BASE_URL}/admin/agent?name=fixer`);
  await page.getByRole("link", { name: "Edit" }).press("Enter");
  await retitle(page, "Fixes things");
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page.getByRole("heading", { name: "Fixes things" })).toBeVisible();
  expect(await violations()).toEqual([]);
});

test("a folder agent and an A2A agent are created by keyboard", async ({ page }, info) => {
  const set = await writer(page, info);
  await set({ permissions: CODERS });
  const violations = await watchCsp(page);
  const box = (name: string) => page.getByRole("textbox", { name, exact: true });
  const clean = async () => {
    await animationsDone(page);
    expect((await new AxeBuilder({ page }).analyze()).violations).toEqual([]);
  };
  await page.goto("/admin");
  await page.getByRole("link", { name: "New folder agent" }).press("Enter");
  await box("Name").pressSequentially("writer");
  await box("Title").pressSequentially("Writer");
  await page.getByRole("combobox", { name: "Model endpoint" }).selectOption("gateway");
  await box("Model alias").pressSequentially("a-model");
  await box("File instructions.md").pressSequentially("Be brief.");
  await box("New file name").pressSequentially("skills/a.md");
  await box("New file name").press("Enter");
  await box("File skills/a.md").pressSequentially("A skill.");
  await clean();
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page).toHaveURL(`${BASE_URL}/admin/agent?name=writer`);

  await page.goto("/admin");
  await page.getByRole("link", { name: "New A2A agent" }).press("Enter");
  await box("Name").pressSequentially("remote");
  await box("Title").pressSequentially("Remote");
  await box("Image").pressSequentially("registry.example/agent:1");
  await box("New variable name").pressSequentially("MODE");
  await box("New variable name").press("Enter");
  await box("Value of MODE").pressSequentially("fast");
  await clean();
  await page.getByRole("button", { name: "Save" }).press("Enter");
  await expect(page).toHaveURL(`${BASE_URL}/admin/agent?name=remote`);
  expect(await violations()).toEqual([]);
});

test("an agent whose settings are refused can be suspended, and is said to be stopped", async ({
  page,
}, info) => {
  const set = await writer(page, info);
  await set({ permissions: ["platform:agents.read", "platform:agents.write"] });
  await set({ change: { at: "agents/chat", form: { environment: "gone" } } });
  await set({ act: "chat" });
  await page.goto("/admin/agent?name=chat");
  const why = page.getByText("names an object that is not there").first();
  await expect(why).toBeVisible();

  await page.getByRole("button", { name: "Suspend" }).press("Enter");
  const dialog = page.getByRole("alertdialog");
  await dialog.getByRole("button", { name: "Suspend" }).press("Enter");
  await expect(dialog).toBeHidden();
  await set({ act: "chat" });
  await page.getByRole("button", { name: "Read again" }).press("Enter");

  const stopped = page.getByText("It is stopped. It stays stopped until its settings are fixed.");
  await expect(stopped).toBeVisible();
  await expect(why).toBeVisible();
  await expect(page.getByText("Suspend is asked for", { exact: false })).toHaveCount(0);

  await page.getByRole("button", { name: "Resume" }).press("Enter");
  await expect(page.getByText("Not resumed.")).toBeVisible();
  await expect(stopped).toBeVisible();
});
