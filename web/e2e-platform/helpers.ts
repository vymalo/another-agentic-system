import { execFileSync } from "node:child_process";
import { expect, type Page, type TestInfo } from "@playwright/test";
import { aPerson, BASE_URL } from "../e2e/helpers";
import { CONTEXT, EDGE, NAMESPACE, PERMISSIONS_COOKIE } from "./env";

/** The stand-in agent `cargo xtask cluster platform-up` loads into the node (dev/platform/agent). */
export const IMAGE = "docker.io/another-agentic-system/e2e-agent:dev";
/** How long the operator and the kubelet may take to do what was asked. */
const SETTLES = 90_000;

const EVERYTHING = [
  "platform:agents.read",
  "platform:agents.write",
  "platform:models.write",
  "platform:environments.write",
  "platform:secrets.pick",
];

/** `kubectl` in the cluster of the tests, and nowhere else. */
export const kubectl = (...args: string[]) =>
  execFileSync("kubectl", ["--context", CONTEXT, "-n", NAMESPACE, ...args], { encoding: "utf8" });

/** Whether the cluster holds the object (`agentservice/chat`). */
export const exists = (object: string) =>
  kubectl("get", object, "--ignore-not-found", "-o", "name").trim() !== "";

export const pods = (agent: string) =>
  kubectl("get", "pods", "-l", `app.kubernetes.io/instance=${agent}`, "-o", "name").trim();

/** Takes away what an earlier run left of an agent, and makes the database Secret its pod reads. */
export function freshAgent(name: string) {
  kubectl("delete", "agentservice,agentconfig", name, "--ignore-not-found", "--timeout=60s");
  if (exists(`secret/${name}-db-app`)) return;
  const uri = "postgres://nobody:unused@unused.invalid:5432/unused";
  kubectl("create", "secret", "generic", `${name}-db-app`, `--from-literal=uri=${uri}`);
}

/** A signed-in person whose token holds these permissions, with the admin area turned on. */
export async function person(page: Page, info: TestInfo, permissions: string[]) {
  await aPerson(page, info);
  await page.context().addCookies([
    {
      name: PERMISSIONS_COOKIE,
      value: encodeURIComponent(permissions.join(",")),
      url: BASE_URL,
    },
  ]);
  await page.route("**/config.json", (route) =>
    route.fulfill({ json: { platformApiUrl: BASE_URL } }),
  );
}

/** Writes a whole form as somebody else in another window would: through the Platform API, on what is there now. */
export async function put(page: Page, path: string, change: Record<string, unknown>) {
  const url = `${EDGE}/v1/${path}`;
  const headers = {
    Accept: "application/json",
    Cookie: `${PERMISSIONS_COOKIE}=${encodeURIComponent(EVERYTHING.join(","))}`,
  };
  const now = await page.request.get(url, { headers });
  const form = now.ok() ? (await now.json()).representation.form : {};
  const condition: Record<string, string> = now.ok()
    ? { "If-Match": now.headers().etag ?? "" }
    : { "If-None-Match": "*" };
  const res = await page.request.put(url, {
    headers: { ...headers, ...condition },
    data: { ...form, ...change },
  });
  expect(res.ok(), await res.text()).toBe(true);
}

export const box = (page: Page, name: string) => page.getByRole("textbox", { name, exact: true });
export const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

/** Opens the agent's page again until it shows this state: the operator acts in its own time. */
export async function reaches(page: Page, agent: string, state: string) {
  await expect(async () => {
    await page.goto(`/admin/agent?name=${agent}`);
    await expect(page.getByText(`Status: ${state}`)).toBeVisible({ timeout: 3_000 });
  }).toPass({ timeout: SETTLES });
}

/** Answers the question of a Suspend button. */
export async function suspend(page: Page) {
  await button(page, "Suspend").click();
  const asked = page.getByRole("alertdialog");
  await asked.getByRole("button", { name: "Suspend" }).click();
  await expect(asked).toBeHidden();
}

/** Asks for the delete of what the page shows, and types its name. */
export async function askDelete(page: Page, name: string) {
  await button(page, "Delete").click();
  const asked = page.getByRole("alertdialog");
  await asked.getByRole("textbox").fill(name);
  await asked.getByRole("button", { name: "Delete" }).click();
  return asked;
}

export const noPods = (agent: string) =>
  expect.poll(() => pods(agent), { timeout: SETTLES }).toBe("");
