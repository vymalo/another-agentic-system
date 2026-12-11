import type { AddressInfo } from "node:net";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { outputProblems } from "./cstack-schema";
import { overRpc } from "./rpc-client";
import { createMockServer } from "./server";
import { addTeam, handleTeams, newShelf, type Shelf, TEAMS_CONFIG } from "./teams";

/*
 * The mock's team presets (`teams.ts`): the rules of `docs/api/teams-v1.md` as the orchestrator judges them (the same `code`
 * and the same `at`), the order of the checks, revisions that are never given twice, a preset that is its owner's alone, and
 * every answer held to the schemas.
 */

const NOW = new Date("2026-12-05T10:00:00Z");
const CALLER = { agents: ["adam", "reviewer"] };
const JSON_TYPE = "application/json";
const call = (
  shelf: Shelf,
  method: string,
  rest: string,
  body?: unknown,
  query = "",
  contentType: string | undefined = JSON_TYPE,
) => {
  const reply = handleTeams(
    shelf,
    CALLER,
    { method, rest, search: new URLSearchParams(query), contentType, body },
    NOW,
  );
  if (!reply) throw new Error(`${method} ${rest} is no route`);
  return reply;
};
const input = (over: Record<string, unknown> = {}) => ({
  name: "docs-crew",
  title: "Docs crew",
  lead: "writer",
  members: [
    { name: "writer", target: { agentId: "adam" }, role: "Drafts the page" },
    { name: "checker", target: { agentId: "reviewer" }, role: "" },
  ],
  charter: "Keep it short.",
  maxHandoffs: 6,
  pushTokens: 24_000,
  ...over,
});
const made = (shelf: Shelf, over: Record<string, unknown> = {}) =>
  call(shelf, "POST", "", input(over)).body as { id: string; revision: string };

describe("handleTeams", () => {
  it("creates a preset: 201, an id, a revision, the defaults spelled out", () => {
    const shelf = newShelf();
    const reply = call(shelf, "POST", "", input());
    expect(reply.status).toBe(201);
    expect(reply.body).toMatchObject({
      name: "docs-crew",
      handoffApproval: "ask",
      summary: false,
      revision: "1",
      updatedAt: NOW.toISOString(),
      members: [{ history: "agent-keeps" }, { history: "agent-keeps" }],
    });
    expect((reply.body as { id: string }).id).toMatch(/^t-[a-z0-9]{12}$/);
    expect(shelf.items).toHaveLength(1);
  });

  it.each([
    ["bad_name", "name", { name: "Docs Crew" }],
    ["bad_title", "title", { title: " padded " }],
    ["bad_charter", "charter", { charter: "x".repeat(4097) }],
    ["bad_members", "members", { members: [input().members[0]] }],
    [
      "bad_member_name",
      "members.1.name",
      { members: [input().members[0], { ...input().members[1], name: "writer" }] },
    ],
    [
      "bad_member_release",
      "members.0.release",
      {
        members: [
          { ...input().members[0], target: { agentId: "adam", release: "has space" } },
          input().members[1],
        ],
      },
    ],
    [
      "bad_member_role",
      "members.1.role",
      { members: [input().members[0], { ...input().members[1], role: "x".repeat(281) }] },
    ],
    ["bad_lead", "lead", { lead: "nobody" }],
    ["bad_max_handoffs", "maxHandoffs", { maxHandoffs: 0 }],
    ["bad_max_handoffs", "maxHandoffs", { maxHandoffs: 21 }],
    ["bad_handoff_approval", "handoffApproval", { handoffApproval: { after: { seconds: 4 } } }],
    ["bad_checkpoint", "checkpoints.after.ghost", { checkpoints: { after: ["ghost"] } }],
    ["bad_push_tokens", "pushTokens", { pushTokens: 3999 }],
  ])("refuses %s as a 400 about %s, and holds none", (code, at, over) => {
    const shelf = newShelf();
    const refused = call(shelf, "POST", "", input(over));
    expect(refused.status).toBe(400);
    expect(refused.body).toMatchObject({ code, at });
    // never a word of the preset
    expect(JSON.stringify(refused.body)).not.toContain("Docs");
    expect(shelf.items).toHaveLength(0);
  });

  it("is a 422 member_agent_refused, naming the member and never the agent", () => {
    const refused = call(
      newShelf(),
      "POST",
      "",
      input({
        members: [input().members[0], { ...input().members[1], target: { agentId: "secret" } }],
      }),
    );
    expect(refused.status).toBe(422);
    expect(refused.body).toMatchObject({ code: "member_agent_refused", at: "members.1.agentId" });
    expect(JSON.stringify(refused.body)).not.toContain("secret");
  });

  it("judges in the contract's order: 415, the shape, the values, the agents, the store", () => {
    const shelf = newShelf();
    expect(call(shelf, "POST", "", input(), "", "text/plain").status).toBe(415);
    expect(call(shelf, "POST", "", { name: "x" }).status).toBe(400);
    expect(call(shelf, "POST", "", undefined).body).toMatchObject({ code: "bad_request" });
    // a value fault wins over an agent fault
    const both = input({
      name: "BAD",
      members: [{ name: "a", target: { agentId: "secret" }, role: "" }, input().members[1]],
    });
    expect(call(shelf, "POST", "", both).body).toMatchObject({ code: "bad_name" });
    // an agent fault wins over a taken name
    made(shelf);
    const agent = input({
      members: [{ name: "writer", target: { agentId: "secret" }, role: "" }, input().members[1]],
    });
    expect(call(shelf, "POST", "", agent).status).toBe(422);
  });

  it("refuses a second preset of one name with 409 name_taken, at name", () => {
    const shelf = newShelf();
    made(shelf);
    const refused = call(shelf, "POST", "", input({ title: "Another" }));
    expect(refused.status).toBe(409);
    expect(refused.body).toMatchObject({ code: "name_taken", at: "name" });
  });

  it("refuses the 51st with 409 too_many_teams", () => {
    const shelf = newShelf();
    for (let i = 0; i < TEAMS_CONFIG.limit; i++) made(shelf, { name: `team-${i}` });
    const refused = call(shelf, "POST", "", input({ name: "one-more" }));
    expect(refused.status).toBe(409);
    expect(refused.body).toMatchObject({ code: "too_many_teams" });
  });

  it("lists summaries in id order, with the limit and the count held", () => {
    const shelf = newShelf();
    made(shelf);
    made(shelf, { name: "other" });
    const listed = call(shelf, "GET", "").body as {
      limit: number;
      held: number;
      items: { id: string; memberCount: number }[];
    };
    expect(listed).toMatchObject({ limit: 50, held: 2 });
    expect(listed.items.map((t) => t.id)).toEqual(listed.items.map((t) => t.id).sort());
    expect(listed.items[0]?.memberCount).toBe(2);
    expect(call(shelf, "GET", "", undefined, "cursor=nope").body).toMatchObject({
      code: "bad_cursor",
    });
  });

  it("replaces the whole preset at its revision, and a body that changes nothing keeps the revision", () => {
    const shelf = newShelf();
    const team = made(shelf);
    const same = call(shelf, "PUT", `/${team.id}`, { ...input(), revision: team.revision });
    expect(same.status).toBe(200);
    expect(same.body).toMatchObject({ revision: team.revision });
    const changed = call(shelf, "PUT", `/${team.id}`, {
      ...input({ title: "Docs crew 2" }),
      revision: team.revision,
    });
    expect(changed.body).toMatchObject({ title: "Docs crew 2", revision: "2" });
  });

  it("refuses a replace at an old revision with 409 stale_revision, before it judges the values", () => {
    const shelf = newShelf();
    const team = made(shelf);
    call(shelf, "PUT", `/${team.id}`, { ...input({ title: "New" }), revision: team.revision });
    const stale = call(shelf, "PUT", `/${team.id}`, {
      ...input({ name: "BAD" }),
      revision: team.revision,
    });
    expect(stale.status).toBe(409);
    expect(stale.body).toMatchObject({ code: "stale_revision" });
  });

  it("allows a replace to keep its own name, and refuses one that takes another's", () => {
    const shelf = newShelf();
    const a = made(shelf);
    made(shelf, { name: "other" });
    expect(
      call(shelf, "PUT", `/${a.id}`, { ...input({ title: "Same name" }), revision: a.revision })
        .status,
    ).toBe(200);
    const taken = call(shelf, "PUT", `/${a.id}`, {
      ...input({ name: "other" }),
      revision: "3",
    });
    expect(taken.body).toMatchObject({ code: "name_taken" });
  });

  it("deletes one, at its revision when one is given; a revision is never given twice", () => {
    const shelf = newShelf();
    const team = made(shelf);
    const stale = call(shelf, "DELETE", `/${team.id}`, undefined, "revision=99");
    expect(stale.status).toBe(409);
    expect(
      call(shelf, "DELETE", `/${team.id}`, undefined, `revision=${team.revision}`).status,
    ).toBe(204);
    expect(call(shelf, "DELETE", `/${team.id}`).status).toBe(404);
    expect(call(shelf, "GET", `/${team.id}`).status).toBe(404);
    expect(made(shelf).revision).toBe("2");
    expect(call(shelf, "GET", "/nope").status).toBe(400);
  });

  it("is its owner's alone, and a 404 for the whole route when the deployment has none", () => {
    const shelf = newShelf();
    const team = made(shelf);
    expect(call(newShelf(), "GET", `/${team.id}`).status).toBe(404);
    const off = newShelf();
    off.enabled = false;
    expect(call(off, "GET", "").status).toBe(404);
  });

  it("puts a seeded preset on the shelf as it is, and moves the revision sequence past it", () => {
    const shelf = newShelf();
    addTeam(shelf, { ...input(), id: "t-aaaaaaaaaaaa", revision: "7" }, NOW);
    expect(call(shelf, "GET", "/t-aaaaaaaaaaaa").body).toMatchObject({ revision: "7" });
    expect(made(shelf, { name: "next" }).revision).toBe("8");
  });
});

describe("the mock server", () => {
  const fetch = overRpc();
  const server = createMockServer({ stepMs: 5, keepaliveMs: 50 });
  let base = "";
  beforeAll(async () => {
    await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
    base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  });
  afterAll(async () => {
    server.closeAllConnections();
    await new Promise<void>((r) => server.close(() => r()));
  });
  const as = (session: string) => ({
    "Content-Type": "application/json",
    Cookie: `mock-registry=${session}`,
  });

  it("serves the five procedures, and every answer has the schema's type", async () => {
    const h = as("teams-a");
    const made = await fetch(`${base}/api/teams`, {
      method: "POST",
      headers: h,
      body: JSON.stringify(input()),
    });
    const team = (await made.json()) as { id: string; revision: string };
    expect(outputProblems("createTeam", team)).toEqual([]);
    const list = await (await fetch(`${base}/api/teams`, { headers: h })).json();
    expect(outputProblems("listTeams", list)).toEqual([]);
    expect(list).toMatchObject({ held: 1, items: [{ id: team.id }] });
    const got = await fetch(`${base}/api/teams/${team.id}`, { headers: h });
    expect(outputProblems("getTeam", await got.json())).toEqual([]);
    const put = await fetch(`${base}/api/teams/${team.id}`, {
      method: "PUT",
      headers: h,
      body: JSON.stringify({ ...input({ title: "Renamed" }), revision: team.revision }),
    });
    expect(outputProblems("replaceTeam", await put.json())).toEqual([]);
    // another session's preset is a 404
    expect((await fetch(`${base}/api/teams/${team.id}`, { headers: as("teams-b") })).status).toBe(
      404,
    );
    await fetch(`${base}/api/teams/${team.id}`, { method: "DELETE", headers: h });
    expect(await (await fetch(`${base}/api/teams`, { headers: h })).json()).toMatchObject({
      held: 0,
    });
  });

  it("answers an agent the person may not use as the problem with its code and `at`", async () => {
    const res = await fetch(`${base}/api/teams`, {
      method: "POST",
      headers: as("teams-c"),
      body: JSON.stringify(
        input({
          members: [{ name: "a", target: { agentId: "nobody" }, role: "" }, input().members[1]],
          lead: "a",
        }),
      ),
    });
    expect(res.status).toBe(422);
    expect(await res.json()).toMatchObject({
      code: "member_agent_refused",
      at: "members.0.agentId",
    });
  });

  it("serves `teams` in the configuration, and leaves it out for a deployment without presets", async () => {
    const on = (await (
      await fetch(`${base}/api/config`, { headers: as("teams-d") })
    ).json()) as Record<string, unknown>;
    expect(on.teams).toEqual(TEAMS_CONFIG);
    expect(outputProblems("getConfig", on)).toEqual([]);
    const off = as("teams-e");
    await fetch(`${base}/__mock/teams`, {
      method: "POST",
      headers: off,
      body: '{"enabled":false}',
    });
    const config = (await (await fetch(`${base}/api/config`, { headers: off })).json()) as Record<
      string,
      unknown
    >;
    expect(config).not.toHaveProperty("teams");
    expect((await fetch(`${base}/api/teams`, { headers: off })).status).toBe(404);
  });
});
