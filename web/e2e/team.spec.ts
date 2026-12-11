import AxeBuilder from "@axe-core/playwright";
import { test as base, expect, type Locator, type Page } from "@playwright/test";
import { uuidv7 } from "../src/lib/uuid";
import { animationsDone, expectNoHorizontalScroll, MOCK_URL } from "./helpers";
import { rest } from "./rpc";

/*
 * "My teams" (ADR 0074, docs/api/teams-v1.md), against the mock's presets, which hold the contract's own rules: the list, a
 * team made and edited in the form, a refusal said beside its field, a stale edit and a stale delete (409 `stale_revision`),
 * delete behind a confirmation, and a deployment without presets. The mock keeps a person's presets per session, named by a
 * cookie, so each test has its own and nobody else's. A test reaches the same routes the page does (with the session's
 * cookie) to set up what it needs and to change a team "in another tab".
 */

const ORIGIN = "http://127.0.0.1:3000";

type Mine = {
  /** A call to the mock's own routes with this session's cookie: what "another tab" does. */
  call: (method: string, path: string, body?: unknown) => Promise<Response>;
  /** A team of the person's own, made behind the page's back. */
  seed: (body: unknown) => Promise<{ id: string; revision: string; name: string }>;
  /** A deployment without team presets. */
  off: () => Promise<void>;
};

const test = base.extend<{ mine: Mine }>({
  mine: async ({ context }, use) => {
    const session = `team-${uuidv7()}`;
    await context.addCookies([{ name: "mock-registry", value: session, url: ORIGIN }]);
    const call: Mine["call"] = (method, path, body) =>
      rest(`${MOCK_URL}${path}`, {
        method,
        headers: { "Content-Type": "application/json", Cookie: `mock-registry=${session}` },
        ...(body === undefined ? {} : { body: JSON.stringify(body) }),
      });
    await use({
      call,
      seed: async (body) => {
        const res = await call("POST", "/api/teams", body);
        // a procedure answers 200 for a create, it was 201
        expect(res.status, await res.clone().text()).toBe(200);
        return (await res.json()) as { id: string; revision: string; name: string };
      },
      off: async () => {
        const res = await fetch(`${MOCK_URL}/__mock/teams?session=${session}`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ enabled: false }),
        });
        expect(res.status).toBe(204);
      },
    });
  },
});

const docs = (over: Record<string, unknown> = {}) => ({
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
  ...over,
});

const rows = (page: Page): Locator => page.locator('[data-slot="team-row"]');
const rowOf = (page: Page, title: string): Locator => rows(page).filter({ hasText: title });
const form = (page: Page): Locator => page.locator('[data-slot="team-form"]');
const alerts = (page: Page): Locator => form(page).getByRole("alert");

test("lists the teams with their title, name, lead and members", async ({ page, mine }) => {
  await mine.seed(docs());
  await mine.seed(
    docs({
      name: "release-desk",
      title: "Release desk",
      lead: "lead",
      members: [
        { name: "lead", target: { agentId: "adam" }, role: "" },
        { name: "tester", target: { agentId: "verifier" }, role: "" },
        { name: "reader", target: { agentId: "reviewer" }, role: "" },
      ],
    }),
  );
  await page.goto("/teams");
  await expect(page.getByRole("heading", { level: 1, name: "My teams" })).toBeVisible();
  await expect(rows(page)).toHaveCount(2);
  await expect(page.getByRole("heading", { level: 2, name: /Your teams/ })).toContainText(
    "2 of 50",
  );
  const row = rowOf(page, "Docs crew");
  await expect(row.locator('[data-slot="name"]')).toHaveText("docs-crew");
  await expect(row.locator('[data-slot="lead"]')).toHaveText("writer");
  await expect(row.locator('[data-slot="members"]')).toHaveText("2 members");
  await expect(rowOf(page, "Release desk").locator('[data-slot="members"]')).toHaveText(
    "3 members",
  );
  await expectNoHorizontalScroll(page);
});

test("says there are no teams, and makes one in the form", async ({ page, mine }) => {
  await page.goto("/teams");
  await expect(page.getByText("You have no saved teams yet.")).toBeVisible();

  const posts: Record<string, unknown>[] = [];
  page.on("request", (request) => {
    if (request.url().endsWith("/rpc/procedure.createTeam")) posts.push(request.postDataJSON());
  });
  await page.getByRole("button", { name: "New team" }).click();
  await expect(form(page)).toHaveAttribute("data-mode", "create");
  await expect(page.getByRole("heading", { level: 2, name: "New team" })).toBeFocused();

  await page.getByLabel("Title").fill("Docs crew");
  // the name follows the title until the person types one
  await expect(page.getByLabel("Name", { exact: true })).toHaveValue("docs-crew");
  await page.getByLabel("Agent").nth(0).selectOption("adam");
  await page.getByLabel("Agent").nth(1).selectOption("reviewer");
  // a member's name follows its agent until the person types one
  await expect(page.getByLabel("Name in the team").nth(0)).toHaveValue("adam");
  await expect(page.getByLabel("Name in the team").nth(1)).toHaveValue("reviewer");
  await page.getByLabel("Role (optional)").nth(0).fill("Drafts the page");
  await page.getByLabel("Charter (optional)").fill("Keep each page short and plain.");
  await page.getByRole("button", { name: "Save team" }).click();

  await expect(page.getByText("Saved “Docs crew”.")).toBeVisible();
  await expect(rows(page)).toHaveCount(1);
  await expect(rowOf(page, "Docs crew").locator('[data-slot="lead"]')).toHaveText("adam");
  expect(posts).toHaveLength(1);
  expect(posts[0]).toMatchObject({
    body: {
      name: "docs-crew",
      title: "Docs crew",
      lead: "adam",
      maxHandoffs: 6,
      pushTokens: 24_000,
      members: [{ name: "adam", target: { agentId: "adam" }, role: "Drafts the page" }, {}],
    },
  });

  // the server holds it: it is still there after a reload
  await page.reload();
  await expect(rows(page)).toHaveCount(1);
  const held = (await (await mine.call("GET", "/api/teams")).json()) as { held: number };
  expect(held.held).toBe(1);
});

test("edits a team: the form opens on what is saved, and a save replaces it", async ({
  page,
  mine,
}) => {
  await mine.seed(docs());
  const puts: Record<string, unknown>[] = [];
  page.on("request", (request) => {
    if (request.url().endsWith("/rpc/procedure.replaceTeam")) puts.push(request.postDataJSON());
  });
  await page.goto("/teams");
  await page.getByRole("button", { name: "Edit Docs crew" }).click();
  await expect(form(page)).toHaveAttribute("data-mode", "edit");
  await expect(page.getByRole("heading", { level: 2, name: "Edit “Docs crew”" })).toBeFocused();
  await expect(page.getByLabel("Title")).toHaveValue("Docs crew");
  await expect(page.getByLabel("Name", { exact: true })).toHaveValue("docs-crew");
  await expect(page.getByLabel("Agent").nth(1)).toHaveValue("reviewer");
  await expect(page.getByLabel("Name in the team").nth(1)).toHaveValue("checker");
  await expect(page.getByLabel("Lead")).toContainText("writer");
  await expect(page.getByLabel("Charter (optional)")).toHaveValue(
    "Keep each page short and plain.",
  );

  await page.getByLabel("Title").fill("Docs crew, second edition");
  await page.getByLabel("Most hand-offs for one message").fill("10");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(page.getByText("Saved “Docs crew, second edition”.")).toBeVisible();
  await expect(rowOf(page, "Docs crew, second edition")).toHaveCount(1);
  expect(puts).toHaveLength(1);
  // the save is based on the revision the form was opened at
  expect(puts[0]).toMatchObject({ body: { revision: "1", maxHandoffs: 10 } });
  const list = (await (await mine.call("GET", "/api/teams")).json()) as {
    items: { title: string; revision: string }[];
  };
  expect(list.items).toMatchObject([{ title: "Docs crew, second edition", revision: "2" }]);
});

test("a refusal of the server is said beside its field, and the form keeps what was typed", async ({
  page,
  mine,
}) => {
  await mine.seed(docs());
  await page.goto("/teams");
  await page.getByRole("button", { name: "New team" }).click();
  await page.getByLabel("Title").fill("Another crew");
  await page.getByLabel("Agent").nth(0).selectOption("adam");
  await page.getByLabel("Agent").nth(1).selectOption("verifier");

  // a number the server judges: the form sends it
  await page.getByLabel("Most hand-offs for one message").fill("99");
  await page.getByRole("button", { name: "Save team" }).click();
  const field = page.getByLabel("Most hand-offs for one message");
  await expect(form(page).getByText(/The most hand-offs for one message is 6 to 20/)).toBeVisible();
  await expect(field).toHaveAttribute("aria-invalid", "true");
  await expect(field).toBeFocused();
  await expect(field).toHaveValue("99");
  await expect(page.getByLabel("Title")).toHaveValue("Another crew");

  // a name another of the person's teams holds
  await field.fill("6");
  await page.getByLabel("Name", { exact: true }).fill("docs-crew");
  await page.getByRole("button", { name: "Save team" }).click();
  await expect(form(page).getByText("You already have a team named docs-crew.")).toBeVisible();
  await expect(page.getByLabel("Name", { exact: true })).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByLabel("Name", { exact: true })).toBeFocused();

  // a member's own field: the refusal is under that member, not at the top
  await page.getByLabel("Name", { exact: true }).fill("another-crew");
  await page.getByLabel("Name in the team").nth(1).fill("not plain!");
  await page.getByRole("button", { name: "Save team" }).click();
  await expect(alerts(page)).toHaveCount(1);
  await expect(alerts(page)).toContainText("Member 2");
  await expect(page.getByLabel("Name in the team").nth(1)).toHaveAttribute("aria-invalid", "true");
  await expect(page.getByLabel("Name in the team").nth(1)).toBeFocused();
  await expect(rows(page)).toHaveCount(0);
});

test("a stale edit keeps the person's text, says so, and Load the current version starts again from it", async ({
  page,
  mine,
}) => {
  const made = await mine.seed(docs());
  await page.goto("/teams");
  await page.getByRole("button", { name: "Edit Docs crew" }).click();
  await expect(page.getByLabel("Title")).toHaveValue("Docs crew");

  // another tab renames it: the revision the form holds is now stale
  const other = await mine.call("PUT", `/api/teams/${made.id}`, {
    ...docs({ title: "Renamed elsewhere" }),
    revision: made.revision,
  });
  expect(other.status, await other.clone().text()).toBe(200);

  await page.getByLabel("Title").fill("My own new title");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(alerts(page)).toContainText("changed elsewhere since you opened it");
  await expect(alerts(page)).toContainText("Your changes are still here");
  await expect(page.getByLabel("Title")).toHaveValue("My own new title");
  // again: still stale, never an overwrite
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(alerts(page)).toContainText("Your changes are still here");
  const held = (await (await mine.call("GET", `/api/teams/${made.id}`)).json()) as {
    title: string;
  };
  expect(held.title).toBe("Renamed elsewhere");

  await page.getByRole("button", { name: "Load the current version" }).click();
  await expect(page.getByLabel("Title")).toHaveValue("Renamed elsewhere");
  await expect(page.getByRole("button", { name: "Load the current version" })).toHaveCount(0);
  await page.getByLabel("Title").fill("Final title");
  await page.getByRole("button", { name: "Save changes" }).click();
  await expect(page.getByText("Saved “Final title”.")).toBeVisible();
});

test("delete asks first, sends the revision, and a stale delete is told in words", async ({
  page,
  mine,
}) => {
  const one = await mine.seed(docs({ name: "one", title: "One" }));
  const two = await mine.seed(docs({ name: "two", title: "Two" }));
  const deletes: Record<string, unknown>[] = [];
  page.on("request", (request) => {
    if (request.url().endsWith("/rpc/procedure.deleteTeam")) deletes.push(request.postDataJSON());
  });
  await page.goto("/teams");
  await expect(rows(page)).toHaveCount(2);

  await rowOf(page, "One").getByRole("button", { name: "Delete" }).click();
  const dialog = page.getByRole("alertdialog");
  await expect(dialog).toContainText("The team “One” will be deleted");
  await expect(dialog).toContainText("Chats it started keep their own copy");
  // cancelling sends nothing
  await dialog.getByRole("button", { name: "Cancel" }).click();
  expect(deletes).toEqual([]);
  await expect(rowOf(page, "One")).toBeVisible();

  // changed in another tab: the revision the page holds is stale
  const other = await mine.call("PUT", `/api/teams/${two.id}`, {
    ...docs({ name: "two", title: "Two, renamed" }),
    revision: two.revision,
  });
  expect(other.status, await other.clone().text()).toBe(200);
  await rowOf(page, "Two").getByRole("button", { name: "Delete" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Delete", exact: true }).click();
  await expect(page.getByRole("alertdialog")).toContainText("was changed since the list was read");
  expect(deletes.at(-1)).toMatchObject({ teamId: two.id, revision: two.revision });
  // the list was read again: the row is what the other tab made it
  await page.getByRole("alertdialog").getByRole("button", { name: "Cancel" }).click();
  await expect(rowOf(page, "Two, renamed")).toBeVisible();
  expect((await mine.call("GET", `/api/teams/${two.id}`)).status).toBe(200);

  // and a delete from the fresh row is made
  await rowOf(page, "One").getByRole("button", { name: "Delete" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Delete", exact: true }).click();
  await expect(rowOf(page, "One")).toHaveCount(0);
  expect(deletes.at(-1)).toMatchObject({ teamId: one.id, revision: one.revision });
  expect((await mine.call("GET", `/api/teams/${one.id}`)).status).toBe(404);
});

test("a deployment without team presets says so, and offers no form", async ({ page, mine }) => {
  await mine.off();
  await page.goto("/teams");
  await expect(page.getByText("This deployment does not offer teams.")).toBeVisible();
  await expect(page.getByRole("button", { name: "New team" })).toHaveCount(0);
});

test("the account menu leads to it, and Back to chat leads home", async ({
  page,
  isMobile,
  mine,
}) => {
  await mine.seed(docs());
  await page.goto("/");
  if (isMobile) {
    await page.getByRole("button", { name: "Threads", exact: true }).click();
    await expect(page.getByRole("dialog", { name: "Threads" })).toBeVisible();
  }
  await page.getByRole("button", { name: /^Account: / }).click();
  await page.getByRole("menuitem", { name: "My teams" }).click();
  await expect(page).toHaveURL(/\/teams$/);
  await expect(rows(page)).toHaveCount(1);
  await page.getByRole("link", { name: "Back to chat" }).click();
  await expect(page).toHaveURL(`${ORIGIN}/`);
});

for (const scheme of ["light", "dark"] as const) {
  test.describe(`accessibility (${scheme})`, () => {
    test.use({ colorScheme: scheme, contextOptions: { reducedMotion: "reduce" } });

    async function serious(page: Page) {
      await animationsDone(page);
      const results = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa"]).analyze();
      return results.violations.filter((v) => v.impact === "serious" || v.impact === "critical");
    }

    test("axe: the list, the form with a refusal and the delete dialog have no serious violations", async ({
      page,
      mine,
    }) => {
      await mine.seed(docs());
      await page.goto("/teams");
      await expect(rows(page)).toHaveCount(1);
      expect(await serious(page)).toEqual([]);
      await page.getByRole("button", { name: "Edit Docs crew" }).click();
      await page.getByLabel("Most hand-offs for one message").fill("99");
      await page.getByRole("button", { name: "Save changes" }).click();
      await expect(alerts(page)).toContainText("6 to 20");
      expect(await serious(page)).toEqual([]);
      await page.getByRole("button", { name: "Cancel" }).click();
      await rowOf(page, "Docs crew").getByRole("button", { name: "Delete" }).click();
      await expect(page.getByRole("alertdialog")).toBeVisible();
      expect(await serious(page)).toEqual([]);
    });
  });
}
