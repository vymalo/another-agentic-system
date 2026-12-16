import type { AddressInfo } from "node:net";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { outputProblems } from "./cstack-schema";
import { overRpc } from "./rpc-client";
import {
  addSchedule,
  fireSchedule,
  handleSchedules,
  MAX_SCHEDULES,
  newShelf,
  nextFire,
  parseCron,
  type Shelf,
} from "./schedules";
import { createMockServer } from "./server";

/*
 * The mock's schedules (`schedules.ts`): the rules of `docs/api/schedules-v1.md` as the orchestrator judges them (the
 * same `code` and the same `at`), a schedule that is its owner's alone, and every answer held to the schemas.
 */

const NOW = new Date("2026-12-05T10:00:00Z");
const CALLER = { agents: ["coder", "reviewer"], canWrite: true };
const call = (shelf: Shelf, method: string, rest: string, body?: unknown, query = "") => {
  const reply = handleSchedules(
    shelf,
    CALLER,
    { method, rest, search: new URLSearchParams(query), body },
    NOW,
  );
  if (!reply) throw new Error(`${method} ${rest} is no route`);
  return reply;
};
const body = (over: Record<string, unknown> = {}) => ({
  agent: "coder",
  prompt: "summarise the news",
  timetable: { kind: "cron", cron: "0 9 * * mon", zone: "UTC" },
  ...over,
});

describe("the cron", () => {
  it("reads the five fields: numbers, ranges, steps, lists and names", () => {
    expect(parseCron("*/15 0-6,12 1 jan-mar *")).toMatchObject({ sets: expect.any(Array) });
    expect(parseCron("0 9 * * mon,7")).toMatchObject({ sets: expect.any(Array) });
    expect(parseCron("0 9 * *")).toBe("fields");
    expect(parseCron("0 9 * * * *")).toBe("fields");
    expect(parseCron("61 9 * * *")).toBe("field");
    expect(parseCron("0 9 * * funday")).toBe("field");
    expect(parseCron("*/0 9 * * *")).toBe("field");
    expect(parseCron(`0 9 * * ${"1,".repeat(100)}1`)).toBe("long");
  });

  it("finds the next time in the zone, and none for a day that never comes", () => {
    const monday = parseCron("0 9 * * mon");
    if (typeof monday === "string") throw new Error(monday);
    // 2026-12-05 is a Saturday: the next Monday is the 7th
    expect(nextFire(monday, "UTC", NOW)?.toISOString()).toBe("2026-12-07T09:00:00.000Z");
    expect(nextFire(monday, "Europe/Paris", NOW)?.toISOString()).toBe("2026-12-07T08:00:00.000Z");
    const never = parseCron("0 0 31 2 *");
    if (typeof never === "string") throw new Error(never);
    expect(nextFire(never, "UTC", NOW)).toBeNull();
    // both day fields restricted: either matches
    const either = parseCron("0 0 6 * mon");
    if (typeof either === "string") throw new Error(either);
    expect(nextFire(either, "UTC", NOW)?.toISOString()).toBe("2026-12-06T00:00:00.000Z");
  });
});

describe("handleSchedules", () => {
  it("creates a cron schedule: 201, orchestrator source, the next time, a normalised expression", () => {
    const shelf = newShelf();
    const made = call(
      shelf,
      "POST",
      "",
      body({ timetable: { kind: "cron", cron: " 0  9 * * mon " } }),
    );
    expect(made.status).toBe(201);
    expect(made.body).toMatchObject({
      source: "orchestrator",
      agent: "coder",
      timetable: { kind: "cron", cron: "0 9 * * mon", zone: "UTC" },
      nextDue: "2026-12-07T09:00:00.000Z",
    });
    expect((made.body as { id: string }).id).toMatch(/^s-[a-z0-9]{12}$/);
    expect(shelf.items).toHaveLength(1);
  });

  it("creates a one-time schedule whose next time is the instant", () => {
    const made = call(
      newShelf(),
      "POST",
      "",
      body({ timetable: { kind: "at", at: "2026-12-25T09:30:00Z" } }),
    );
    expect(made.status).toBe(201);
    expect(made.body).toMatchObject({
      timetable: { kind: "at", at: "2026-12-25T09:30:00.000Z" },
      nextDue: "2026-12-25T09:30:00.000Z",
    });
  });

  it.each([
    ["unknown_agent", "agent", body({ agent: "nobody" })],
    ["empty_prompt", "prompt", body({ prompt: "  " })],
    ["prompt_too_long", "prompt", body({ prompt: "x".repeat(16_001) })],
    ["bad_cron", "timetable.cron", body({ timetable: { kind: "cron", cron: "0 9 * *" } })],
    ["bad_cron", "timetable.cron", body({ timetable: { kind: "cron", cron: "99 9 * * *" } })],
    ["never_fires", "timetable.cron", body({ timetable: { kind: "cron", cron: "0 0 30 2 *" } })],
    [
      "bad_zone",
      "timetable.zone",
      body({ timetable: { kind: "cron", cron: "0 9 * * *", zone: "Mars/Base" } }),
    ],
    ["at_in_past", "timetable.at", body({ timetable: { kind: "at", at: "2026-12-05T09:00:00Z" } })],
    ["at_in_past", "timetable.at", body({ timetable: { kind: "at", at: "not a time" } })],
  ])("refuses %s as a 422 about %s, and holds none", (code, at, request) => {
    const shelf = newShelf();
    const refused = call(shelf, "POST", "", request);
    expect(refused.status).toBe(422);
    expect(refused.body).toMatchObject({ code, at });
    // never a word of the prompt
    expect(JSON.stringify(refused.body)).not.toContain("summarise");
    expect(shelf.items).toHaveLength(0);
  });

  it("is a 400 for a body that is not a schedule and a 403 without thread.write", () => {
    expect(call(newShelf(), "POST", "", undefined).status).toBe(400);
    expect(call(newShelf(), "POST", "", body({ timetable: { kind: "monthly" } })).status).toBe(400);
    const denied = handleSchedules(
      newShelf(),
      { ...CALLER, canWrite: false },
      { method: "POST", rest: "", search: new URLSearchParams(), body: body() },
      NOW,
    );
    expect(denied?.status).toBe(403);
  });

  it("refuses the 51st with 409 too_many_schedules", () => {
    const shelf = newShelf();
    for (let i = 0; i < MAX_SCHEDULES; i++)
      expect(call(shelf, "POST", "", body()).status).toBe(201);
    const refused = call(shelf, "POST", "", body());
    expect(refused.status).toBe(409);
    expect(refused.body).toMatchObject({ code: "too_many_schedules" });
  });

  it("lists in id order with the limit and the count held, and narrows by agent", () => {
    const shelf = newShelf();
    call(shelf, "POST", "", body());
    call(shelf, "POST", "", body({ agent: "reviewer" }));
    const all = call(shelf, "GET", "").body as {
      limit: number;
      held: number;
      items: { id: string }[];
    };
    expect(all.limit).toBe(MAX_SCHEDULES);
    expect(all.held).toBe(2);
    expect(all.items.map((s) => s.id)).toEqual(all.items.map((s) => s.id).sort());
    const one = call(shelf, "GET", "", undefined, "agent=reviewer").body as {
      held: number;
      items: { agent: string }[];
    };
    expect(one.items.map((s) => s.agent)).toEqual(["reviewer"]);
    expect(one.held).toBe(2);
  });

  it("gets and deletes one, and a second delete or another person's is a 404", () => {
    const shelf = newShelf();
    const { id } = call(shelf, "POST", "", body()).body as { id: string };
    expect(call(shelf, "GET", `/${id}`).status).toBe(200);
    expect(call(newShelf(), "GET", `/${id}`).status).toBe(404);
    expect(call(shelf, "DELETE", `/${id}`).status).toBe(204);
    expect(call(shelf, "DELETE", `/${id}`).status).toBe(404);
    expect(call(shelf, "GET", "").body).toMatchObject({ held: 0, items: [] });
  });

  it("is a 404 for the whole route when the deployment has none", () => {
    const off = newShelf();
    off.enabled = false;
    expect(call(off, "GET", "").status).toBe(404);
  });

  it("a firing records itself: the thread from the first, the next time, and none after an `at`", () => {
    const shelf = newShelf();
    const { id } = call(shelf, "POST", "", body()).body as { id: string };
    const fired = fireSchedule(shelf, id, "t-1", NOW);
    expect(fired).toMatchObject({ threadId: "t-1", lastFired: NOW.toISOString() });
    expect(fireSchedule(shelf, id, "t-2", NOW)?.threadId).toBe("t-1");
    const once = (
      call(shelf, "POST", "", body({ timetable: { kind: "at", at: "2026-12-25T09:30:00Z" } }))
        .body as { id: string }
    ).id;
    expect(fireSchedule(shelf, once, "t-3", NOW)).not.toHaveProperty("nextDue");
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
  const json = { "Content-Type": "application/json" };
  const as = (session: string) => ({ ...json, Cookie: `mock-registry=${session}` });

  it("serves the four procedures, and every answer has the schema's type", async () => {
    const h = as("sched-a");
    const agents = (await (await fetch(`${base}/api/agents`, { headers: h })).json()) as {
      id: string;
    }[];
    const agent = agents[0]?.id ?? "";
    const made = await fetch(`${base}/api/schedules`, {
      method: "POST",
      headers: h,
      body: JSON.stringify({
        agent,
        prompt: "go",
        timetable: { kind: "cron", cron: "0 9 * * *", zone: "UTC" },
      }),
    });
    expect(made.status).toBe(200);
    const schedule = (await made.json()) as { id: string };
    expect(outputProblems("createSchedule", schedule)).toEqual([]);

    const listed = await fetch(`${base}/api/schedules?agent=${agent}`, { headers: h });
    const list = await listed.json();
    expect(outputProblems("listSchedules", list)).toEqual([]);
    expect(list).toMatchObject({ held: 1, items: [{ id: schedule.id }] });

    const got = await fetch(`${base}/api/schedules/${schedule.id}`, { headers: h });
    expect(outputProblems("getSchedule", await got.json())).toEqual([]);

    // another session's schedule is a 404: it is its owner's alone
    const other = await fetch(`${base}/api/schedules/${schedule.id}`, { headers: as("sched-b") });
    expect(other.status).toBe(404);

    const gone = await fetch(`${base}/api/schedules/${schedule.id}`, {
      method: "DELETE",
      headers: h,
    });
    expect(gone.status).toBe(200);
    const after = await fetch(`${base}/api/schedules`, { headers: h });
    expect(await after.json()).toMatchObject({ held: 0, items: [] });
  });

  it("answers a refusal as the problem with its code and `at`", async () => {
    const res = await fetch(`${base}/api/schedules`, {
      method: "POST",
      headers: as("sched-c"),
      body: JSON.stringify({
        agent: "nobody",
        prompt: "go",
        timetable: { kind: "at", at: "2999-01-01T00:00:00Z" },
      }),
    });
    expect(res.status).toBe(422);
    expect(await res.json()).toMatchObject({ code: "unknown_agent", at: "agent" });
  });

  it("a firing makes the thread, whose first message has origin `schedule` in its metadata", async () => {
    const h = as("sched-d");
    const seeded = await fetch(`${base}/__mock/schedules`, {
      method: "POST",
      headers: h,
      body: JSON.stringify({
        items: [
          {
            id: "s-aaaaaaaaaaaa",
            agent: "adam",
            prompt: "weekly digest",
            timetable: { kind: "cron", cron: "0 9 * * mon", zone: "UTC" },
          },
        ],
      }),
    });
    expect(seeded.status).toBe(204);
    const fired = await fetch(`${base}/__mock/schedules/fire?id=s-aaaaaaaaaaaa`, {
      method: "POST",
      headers: h,
    });
    const { threadId } = (await fired.json()) as { threadId: string };
    const list = (await (await fetch(`${base}/api/schedules`, { headers: h })).json()) as {
      items: { threadId: string; lastFired: string }[];
    };
    expect(list.items[0]?.threadId).toBe(threadId);
    expect(list.items[0]?.lastFired).toBeTruthy();
    const exported = await fetch(`${base}/api/threads/${threadId}/export`, { headers: h });
    const log = (await exported.json()) as {
      events: { kind: string; data: { origin?: string } }[];
    };
    const first = log.events.find((e) => e.kind === "user_message");
    expect(first?.data.origin).toBe("schedule");
  });
});

describe("a schedule put on the shelf with a state", () => {
  it("keeps the stopped state, its reason and a refusal, and lists them as the API does", () => {
    const shelf = newShelf();
    addSchedule(
      shelf,
      {
        ...body(),
        state: "stopped",
        stoppedReason: "key_gone",
        stoppedAt: "2026-12-04T09:00:00Z",
        credential: { kind: "api_key", id: "k1" },
      },
      NOW,
    );
    addSchedule(
      shelf,
      { ...body(), lastRefusal: "roles_stale", lastRefusalAt: "2026-12-05T09:00:00Z" },
      NOW,
    );
    const listed = call(shelf, "GET", "").body as { items: Record<string, unknown>[] };
    expect(listed.items.find((i) => i.state === "stopped")).toMatchObject({
      state: "stopped",
      stoppedReason: "key_gone",
      credential: { kind: "api_key", id: "k1" },
    });
    expect(listed.items.find((i) => i.state === "active")).toMatchObject({
      state: "active",
      lastRefusal: "roles_stale",
    });
    expect(outputProblems("listSchedules", listed)).toEqual([]);
  });
});
