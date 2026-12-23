import { expect, type Page, test } from "@playwright/test";
import { BASE_URL } from "../e2e/helpers";
import {
  askDelete,
  box,
  button,
  exists,
  freshAgent,
  IMAGE,
  kubectl,
  noPods,
  person,
  pods,
  put,
  reaches,
  suspend,
} from "./helpers";

/*
 * The admin area (ADR 0045) against the real Platform API and operator: what the mock of `web/mock/platform.ts` stands in
 * for in every other test. Each test makes and removes its own objects.
 */

const READ = "platform:agents.read";
const AGENTS = [READ, "platform:agents.write", "platform:secrets.pick"];
const MODELS = [READ, "platform:models.write", "platform:secrets.pick"];
const MODEL = "e2e-gateway";
const ENVIRONMENT = "e2e-environment";

type Shared = { path: string; kind: string; name: string; fill: (page: Page) => Promise<unknown> };

/** The other shared kinds: the least each form needs. */
const SHARED: Shared[] = [
  {
    path: "environments",
    kind: "agentenvironment",
    name: "e2e-pods",
    fill: (page) => box(page, "Memory limit").fill("2Gi"),
  },
  {
    path: "security-profiles",
    kind: "securityprofile",
    name: "e2e-tight",
    fill: (page) => box(page, "Title").fill("Tight"),
  },
  {
    path: "tool-servers",
    kind: "toolprovider",
    name: "e2e-search",
    fill: async (page) => {
      await box(page, "Title").fill("Search");
      await box(page, "URL").fill("https://search.example.com/mcp");
    },
  },
  {
    path: "policies",
    kind: "accesspolicy",
    name: "e2e-operators",
    fill: async (page) => {
      await box(page, "Title").fill("Operators");
      await box(page, "Audience").fill("agent.use:ops");
    },
  },
  {
    path: "tool-universes",
    kind: "tooluniverse",
    name: "e2e-reading",
    fill: async (page) => {
      await box(page, "New server name").fill("docs");
      await button(page, "Add server").click();
      await box(page, "Address").fill("https://docs.example.com/mcp");
    },
  },
  {
    path: "routes",
    kind: "agentroute",
    name: "e2e-route",
    fill: async (page) => {
      await box(page, "Agent").fill("e2e-folder");
      await box(page, "Route provider").fill("external");
      await box(page, "Hostnames").fill("chat.agents.example.com");
    },
  },
];

async function makeModel(page: Page) {
  await page.goto("/admin/models");
  await page.getByRole("link", { name: "New model" }).click();
  await box(page, "Name").fill(MODEL);
  await box(page, "Title").fill("Gateway");
  await box(page, "Base URL").fill("http://model.invalid/v1");
  await page.getByRole("combobox", { name: /key/i }).selectOption({ index: 1 });
  await button(page, "Save").click();
  await expect(page).toHaveURL(`${BASE_URL}/admin/models?name=${MODEL}`);
}

/** The model and nothing said about it: for the tests that only need one. */
const someModel = (page: Page) =>
  put(page, `models/${MODEL}`, {
    name: MODEL,
    title: "Gateway",
    baseUrl: { value: "http://model.invalid/v1" },
    apiKey: { secret: "e2e-model-keys", key: "GATEWAY_API_KEY" },
  });

/** Fills and saves a new folder agent on the stand-in image. */
async function makeFolderAgent(page: Page, name: string) {
  await page.goto("/admin");
  await page.getByRole("link", { name: "New folder agent" }).click();
  await box(page, "Name").fill(name);
  await box(page, "Title").fill("Writer");
  await page.getByRole("combobox", { name: "Model endpoint" }).selectOption(MODEL);
  await box(page, "Model alias").fill("a-model");
  await box(page, "Image").fill(IMAGE);
  await box(page, "File instructions.md").fill("Be brief.");
  await button(page, "Save").click();
  await expect(page).toHaveURL(`${BASE_URL}/admin/agent?name=${name}`);
}

test.beforeAll(() => {
  for (const name of [
    "e2e-folder",
    "e2e-a2a",
    "e2e-blocked",
    "e2e-refused",
    "e2e-coder",
    "e2e-user",
  ]) {
    freshAgent(name);
  }
  for (const { kind, name } of SHARED) kubectl("delete", kind, name, "--ignore-not-found");
  kubectl("delete", "modelendpoint", MODEL, "--ignore-not-found");
  kubectl("delete", "agentenvironment", ENVIRONMENT, "--ignore-not-found");
});

test("a model is created and edited, and a change made meanwhile is shown", async ({
  page,
}, info) => {
  await person(page, info, MODELS);
  await makeModel(page);
  await page.getByRole("link", { name: "Edit" }).click();
  await box(page, "Title").fill("Main gateway");
  await button(page, "Save").click();
  await expect(page.getByRole("heading", { name: "Main gateway" })).toBeVisible();

  await page.getByRole("link", { name: "Edit" }).click();
  await box(page, "Title").fill("Mine");
  await put(page, `models/${MODEL}`, { title: "Theirs" });
  await button(page, "Save").click();
  await page.getByRole("button", { name: /Load the new version/ }).click();
  await page.getByRole("radio", { name: "Keep mine: Mine" }).check();
  await button(page, "Save").click();
  await expect(page.getByRole("heading", { name: "Mine" })).toBeVisible();
  expect(kubectl("get", "modelendpoint", MODEL, "-o", "jsonpath={.spec.title}")).toBe("Mine");
});

test("a folder agent is created, edited, suspended, resumed and deleted", async ({
  page,
}, info) => {
  const name = "e2e-folder";
  await person(page, info, AGENTS);
  await someModel(page);
  await makeFolderAgent(page, name);
  await reaches(page, name, "Ready");

  await page.getByRole("link", { name: "Edit" }).click();
  await box(page, "Title").fill("Writes things");
  await box(page, "File instructions.md").fill("Be very brief.");
  await button(page, "Save").click();
  await expect(page.getByRole("heading", { name: "Writes things" })).toBeVisible();
  await reaches(page, name, "Ready");

  await suspend(page);
  await reaches(page, name, "Suspended");
  await noPods(name);
  await button(page, "Resume").click();
  await expect(button(page, "Suspend")).toBeVisible();
  await reaches(page, name, "Ready");

  for (const tab of ["Events", "Revisions", "YAML"]) {
    await page.getByRole("tab", { name: tab }).click();
    await expect(page.getByRole("tabpanel", { name: tab })).toBeVisible();
    await expect(page.getByRole("tabpanel").getByRole("alert")).toHaveCount(0);
  }
  // the platform answers once the agent is gone, or after a few seconds that it is going
  await expect(await askDelete(page, name)).toBeHidden({ timeout: 30_000 });
  await expect(async () => {
    await page.goto("/admin");
    await expect(page.getByRole("link", { name: "New folder agent" })).toBeVisible();
    await expect(page.getByRole("link", { name: "Writes things" })).toHaveCount(0);
  }).toPass({ timeout: 60_000 });
  expect(exists(`agentservice/${name}`)).toBe(false);
});

test("an A2A agent is created, and an image the deployment refuses is said at its box", async ({
  page,
}, info) => {
  const name = "e2e-a2a";
  await person(page, info, AGENTS);
  await page.goto("/admin");
  await page.getByRole("link", { name: "New A2A agent" }).click();
  await box(page, "Name").fill(name);
  await box(page, "Title").fill("Remote");
  await box(page, "Image").fill("evil.example/agent:1");
  await button(page, "Save").click();
  await expect(box(page, "Image")).toHaveAttribute("aria-invalid", "true");
  expect(exists(`agentservice/${name}`)).toBe(false);
  await box(page, "Image").fill(IMAGE);
  await button(page, "Save").click();
  await expect(page).toHaveURL(`${BASE_URL}/admin/agent?name=${name}`);
  await reaches(page, name, "Ready");
});

test("a refused edit shows Blocked, and a blocked agent can be suspended", async ({
  page,
}, info) => {
  const name = "e2e-blocked";
  await person(page, info, AGENTS);
  await someModel(page);
  await makeFolderAgent(page, name);
  await reaches(page, name, "Ready");
  await put(page, `environments/${ENVIRONMENT}`, { name: ENVIRONMENT, image: { ref: IMAGE } });
  await page.getByRole("link", { name: "Edit" }).click();
  await page.getByRole("combobox", { name: "Environment" }).selectOption(ENVIRONMENT);
  await box(page, "Image").fill("");
  await button(page, "Save").click();
  await expect(button(page, "Suspend")).toBeVisible();
  await reaches(page, name, "Ready");

  // the API refuses to delete an environment in use and to save a name that is not there: only the cluster can do this
  kubectl("delete", "agentenvironment", ENVIRONMENT);
  await reaches(page, name, "Blocked");
  const why = page.getByText(new RegExp(ENVIRONMENT)).first();
  await expect(why).toBeVisible();
  expect(pods(name)).not.toBe("");

  await suspend(page);
  await noPods(name);
  const stopped = page.getByText("It is stopped. It stays stopped until its settings are fixed.");
  await expect(async () => {
    await page.reload();
    await expect(stopped).toBeVisible({ timeout: 3_000 });
  }).toPass({ timeout: 60_000 });
  await expect(page.getByText("Status: Blocked")).toBeVisible();
  await expect(why).toBeVisible();

  await button(page, "Resume").click();
  await expect(page.getByText("Not resumed.")).toBeVisible();
  expect(pods(name)).toBe("");

  await put(page, `environments/${ENVIRONMENT}`, { name: ENVIRONMENT, image: { ref: IMAGE } });
  await reaches(page, name, "Suspended");
  await button(page, "Resume").click();
  await expect(button(page, "Suspend")).toBeVisible();
  await reaches(page, name, "Ready");
});

test("an edit the platform refuses shows Blocked, not Saving, and Suspend still stops the agent", async ({
  page,
}, info) => {
  const name = "e2e-refused";
  await person(page, info, AGENTS);
  await someModel(page);
  await makeFolderAgent(page, name);
  await reaches(page, name, "Ready");
  // the API would refuse this save itself: `kubectl` writes it
  const spec = { environment: null, environmentRef: { name: "nowhere" } };
  kubectl("patch", "agentconfig", name, "--type=merge", "-p", JSON.stringify({ spec }));
  await reaches(page, name, "Blocked");
  await expect(page.getByText(/"nowhere" was not found/).first()).toBeVisible();
  await suspend(page);
  await noPods(name);
  freshAgent(name);
});

test("a coder is created and edited, and who may use it is changed", async ({ page }, info) => {
  const name = "e2e-coder";
  await person(page, info, AGENTS);
  await someModel(page);
  await page.goto("/admin");
  await page.getByRole("link", { name: "New coder" }).click();
  await box(page, "Name").fill(name);
  await box(page, "Title").fill("Fixer");
  await page.getByRole("combobox", { name: "Model endpoint" }).selectOption(MODEL);
  await box(page, "Model alias").fill("a-model");
  await box(page, "GitHub App client ID").fill("Iv1.x");
  await page.getByRole("combobox", { name: "GitHub App private key" }).selectOption({ index: 1 });
  await box(page, "Owners").fill("example");
  await box(page, "Image").fill(IMAGE);
  await button(page, "Save").click();
  await expect(page).toHaveURL(`${BASE_URL}/admin/agent?name=${name}`);
  await reaches(page, name, "Ready");
  await page.getByRole("link", { name: "Edit" }).click();
  await box(page, "Title").fill("Fixes things");
  await button(page, "Save").click();
  await expect(page.getByRole("heading", { name: "Fixes things" })).toBeVisible();

  await page.goto(`/admin/access?agent=${name}`);
  await page.getByRole("radio", { name: "People with these roles" }).check();
  await box(page, "Roles").fill("developers");
  await button(page, "Save").click();
  await expect(page.getByText("Saved.")).toBeVisible();
  await page.goto("/admin/access");
  await expect(page.locator(`[data-agent="${name}"]`)).toContainText("developers");
  freshAgent(name);
});

for (const { path, kind, name, fill } of SHARED) {
  test(`${path}: one is created, read again and deleted`, async ({ page }, info) => {
    const writes = `platform:${path.replaceAll("-", "").replace("toolservers", "toolproviders")}.write`;
    await person(page, info, [READ, writes, "platform:secrets.pick"]);
    await page.goto(`/admin/${path}?new`);
    await box(page, "Name").fill(name);
    await fill(page);
    await button(page, "Save").click();
    await expect(page).toHaveURL(`${BASE_URL}/admin/${path}?name=${name}`);
    await page.getByRole("link", { name: "Edit" }).click();
    await expect(page.getByText("No changes")).toBeVisible();
    await page.getByRole("link", { name: "Cancel" }).click();
    await askDelete(page, name);
    await expect(page).toHaveURL(`${BASE_URL}/admin/${path}`);
    expect(exists(`${kind}/${name}`)).toBe(false);
  });
}

test("a model in use is not deleted, and is once its agent is gone", async ({ page }, info) => {
  const name = "e2e-user";
  await person(page, info, [...MODELS, "platform:agents.write"]);
  await someModel(page);
  await makeFolderAgent(page, name);
  await page.goto(`/admin/models?name=${MODEL}`);
  const asked = await askDelete(page, MODEL);
  await expect(asked.getByRole("alert")).toContainText(name);
  expect(exists(`modelendpoint/${MODEL}`)).toBe(true);
  // what the other tests left: a retry or an earlier failure
  for (const other of ["e2e-folder", "e2e-blocked", "e2e-refused", "e2e-coder"]) freshAgent(other);

  await page.goto(`/admin/agent?name=${name}`);
  await expect(await askDelete(page, name)).toBeHidden({ timeout: 30_000 });
  await expect.poll(() => exists(`agentservice/${name}`), { timeout: 60_000 }).toBe(false);
  await page.goto(`/admin/models?name=${MODEL}`);
  await askDelete(page, MODEL);
  await expect(page).toHaveURL(`${BASE_URL}/admin/models`);
  expect(exists(`modelendpoint/${MODEL}`)).toBe(false);
});

test("a reader sees the agents and the deployment, and is offered no change", async ({
  page,
}, info) => {
  await person(page, info, [READ]);
  await page.goto("/admin");
  await expect(page.getByRole("link", { name: "Deployment" })).toBeVisible();
  await expect(page.getByRole("link", { name: /^New / })).toHaveCount(0);
  await page.goto("/admin/deployment");
  await expect(page.getByText("docker.io")).toBeVisible();
});
