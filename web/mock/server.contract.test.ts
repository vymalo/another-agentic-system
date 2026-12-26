import { readdirSync, readFileSync } from "node:fs";
import type { AddressInfo } from "node:net";
import path from "node:path";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { OWN_CATALOG, UI_CATALOG_PROP } from "../src/features/chat/lib/a2ui/catalog";
import { catalogDigest } from "../src/features/chat/lib/a2ui/catalog/digest";
import { OWN_COMPILED } from "../src/features/chat/lib/a2ui/catalog/validate";
import {
  connect,
  type Frame,
  frames,
  isTerminal,
  postRun,
  RELEASE_CHANNELS_URI,
} from "./agui-client";
import { outputProblems, schemas } from "./cstack-schema";
import { PROJECTION_VERSION } from "./history";
import { overRpc, refusalStatus } from "./rpc-client";
import { ROUTES } from "./rpc-routes";
import type { components } from "./schema-types";
import { createMockServer } from "./server";
import { readSse, type SseFrame } from "./sse";

/** The mock serves the API as RPC (ADR 0125): the calls below are the routes' words, sent as their procedures. */
const fetch = overRpc();

/**
 * Keeps the mock honest: every response it produces is held to the schemas of the orchestrator
 * (`orchestrator/schema/*.cstack`, ADR 0125): a JSON body has the type the schema gives the procedure's output, and each frame of
 * a run is an event of the vendored AG-UI JSON Schema. The calls are the old routes' words, sent as their procedures.
 */

type Thread = components["schemas"]["Thread"];

// CJS interop: depending on the loader, the default import is the class or the module object.
const interop = <T>(m: T): T => (m as unknown as { default?: T }).default ?? m;
const ajv = new (interop(Ajv2020))({ strict: false, allErrors: true });
interop(addFormats)(ajv);
ajv.addFormat("int64", true);
// The AG-UI events of a run are the vendored JSON Schema's.
const aguiSchema = JSON.parse(
  readFileSync(
    path.resolve(
      import.meta.dirname,
      "../../orchestrator/crates/agui-proto/schema/ag-ui-1.0.schema.json",
    ),
    "utf8",
  ),
) as { $id: string };
ajv.addSchema(aguiSchema);

function validateAgainst(schema: unknown, body: unknown, label: string) {
  const validate = ajv.compile(schema as object);
  const ok = validate(body);
  expect(ok, `${label}: ${JSON.stringify(validate.errors)} in ${JSON.stringify(body)}`).toBe(true);
}

/**
 * Assert `res` is the answer of the procedure that replaced `method template`, and its body has the type the schema gives it:
 * a success is 200 and its body is the output; a refusal is an error status, which the call turned back into the old problem.
 */
async function expectDocumented(template: string, method: string, res: Response): Promise<unknown> {
  const route = ROUTES.find((r) => r.path === template && r.verb === method.toUpperCase());
  expect(route, `${method} ${template} is a procedure`).toBeDefined();
  if (!res.ok) {
    expect(res.status, `${method} ${template} refuses with an error status`).toBeGreaterThanOrEqual(
      400,
    );
    const problem = (await res.json()) as { title?: unknown; status?: unknown };
    expect(typeof problem.title, `${method} ${template} ${res.status} says what it is`).toBe(
      "string",
    );
    expect(problem.status).toBe(res.status);
    return problem;
  }
  expect(
    res.status,
    `${method} ${template} answers 200: a procedure's success is never 201, 202 or 204`,
  ).toBe(200);
  if (route?.file) {
    // a file (ADR 0133): a stream of frames, read back as the route answered; the export is the JSON document
    const type = (res.headers.get("content-type") ?? "").split(";")[0];
    return type?.includes("json") ? await res.json() : undefined;
  }
  const contentType = (res.headers.get("content-type") ?? "").split(";")[0] ?? "";
  if (contentType === "text/event-stream") return undefined;
  const body: unknown = await res.json();
  const output = schemas().procedures.get(route?.name ?? "")?.output.name;
  expect(outputProblems(route?.name ?? "", body), `${method} ${template}`).toEqual([]);
  return output === "NoContent" ? undefined : body;
}

const ORCHESTRATOR_API = path.resolve(import.meta.dirname, "../../orchestrator/crates");

const server = createMockServer({ stepMs: 5, keepaliveMs: 50 });
let base = "";
beforeAll(async () => {
  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  // nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});
afterAll(async () => {
  server.closeAllConnections();
  await new Promise<void>((r) => server.close(() => r()));
});

const post = (p: string, body?: unknown) =>
  fetch(base + p, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  });

const patch = (p: string, body?: unknown) =>
  fetch(base + p, {
    method: "PATCH",
    headers: { "Content-Type": "application/json" },
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  });

let counter = 0;
const newId = () => `00000000-0000-4000-8000-${String(++counter).padStart(12, "0")}`;

/** A run's frames, each validated against the vendored AG-UI schema (`AgUiEvent` of the contract). */
async function validated(list: Frame[], label: string): Promise<Frame[]> {
  for (const f of list) validateAgainst({ $ref: `${aguiSchema.$id}#/$defs/Event` }, f.event, label);
  return list;
}

async function startThread(
  text: string,
  agent = "adam",
  extra: { forwardedProps?: Record<string, unknown> } = {},
) {
  // A run that waits (slow, verify-wait, verify-reviewed-wait) never ends its response: read up to RUN_STARTED.
  const untilStarted =
    text.startsWith("slow") ||
    text.startsWith("verify-wait") ||
    text.startsWith("verify-reviewed-wait") ||
    text.startsWith("ask-hold");
  const threadId = newId();
  const res = await postRun(base, agent, {
    threadId,
    runId: "run-1",
    messages: [{ id: "m-1", role: "user", content: text }],
    ...extra,
  });
  expect(res.status).toBe(200);
  const body = await validated(
    await frames(res, untilStarted ? (f) => f.event.type === "RUN_STARTED" : undefined),
    "run frames",
  );
  return { threadId, body };
}

async function waitForState(id: string, states: Thread["state"][]): Promise<Thread> {
  for (let i = 0; i < 200; i++) {
    const res = await fetch(`${base}/api/threads/${id}`);
    const t = (await expectDocumented("/api/threads/{threadId}", "get", res)) as Thread;
    if (states.includes(t.state)) return t;
    await new Promise((r) => setTimeout(r, 10));
  }
  throw new Error(`thread ${id} never reached ${states.join("|")}`);
}

const types = (list: Frame[]) => list.map((f) => f.event.type);

describe("mock server honours docs/api/chat-api.yaml", () => {
  it("lists agents; only adam advertises releases", async () => {
    const res = await fetch(`${base}/api/agents`);
    const agents = (await expectDocumented(
      "/api/agents",
      "get",
      res,
    )) as components["schemas"]["Agent"][];
    expect(agents.find((a) => a.id === "adam")?.releases?.defaultChannel).toBe("production");
    expect(agents.find((a) => a.id === "reviewer")?.releases).toBeUndefined();
  });

  it("an agent answers to its aliases, and is listed and creates threads under its id only (ADR 0049)", async () => {
    const res = await fetch(`${base}/api/agents`);
    const agents = (await expectDocumented(
      "/api/agents",
      "get",
      res,
    )) as components["schemas"]["Agent"][];
    expect(agents.map((a) => a.id)).not.toContain("coder");
    expect(agents.find((a) => a.id === "adam")?.aliases).toEqual(["coder"]);
    expect(agents.find((a) => a.id === "reviewer")).not.toHaveProperty("aliases");
    // a run on the alias is a run of the agent: the thread is created under its id
    const { threadId } = await startThread("Implement the thing", "coder");
    const t = await waitForState(threadId, ["done"]);
    expect(t.target.agentId).toBe("adam");
    const caps = await fetch(`${base}/agui/agents/coder/capabilities`);
    expect(caps.status).toBe(200);
  });

  it("the registry: its agents come after the configured ones, and none while it cannot be read", async () => {
    const list = async () => {
      const res = await fetch(`${base}/api/agents`);
      return (await expectDocumented(
        "/api/agents",
        "get",
        res,
      )) as components["schemas"]["Agent"][];
    };
    const status = async () => {
      const res = await fetch(`${base}/api/registry`);
      return (await expectDocumented("/api/registry", "get", res)) as {
        sources: { name: string; status: string; detail?: string }[];
      };
    };
    try {
      expect((await list()).map((a) => a.source)).toEqual(["static", "static", "static"]);
      expect(await status()).toEqual({
        sources: [
          { name: "static", status: "ok" },
          { name: "platform", status: "ok" },
        ],
      });

      await post("/__mock/registry/agents", { id: "helper", name: "Helper", tags: ["writing"] });
      const agents = await list();
      expect(agents.map((a) => a.id)).toEqual(["adam", "reviewer", "verifier", "helper"]);
      expect(agents[3]).toMatchObject({ source: "registry", tags: ["writing"] });

      // down: none of the registry's agents, and the status says which source and why
      await post("/__mock/registry?down=true");
      expect((await list()).map((a) => a.id)).toEqual(["adam", "reviewer", "verifier"]);
      expect(await status()).toEqual({
        sources: [
          { name: "static", status: "ok" },
          { name: "platform", status: "unavailable", detail: "the registry could not be reached" },
        ],
      });
      // an agent that cannot be said to exist is a 503, never a 404 (and a static one still runs)
      const res = await postRun(base, "helper", {
        threadId: newId(),
        runId: "run-1",
        messages: [{ id: "m-1", role: "user", content: "hi" }],
      });
      // refused before the stream opened: an error item, which says `unavailable` and no `Retry-After` (a header is not kept)
      expect(res.status).toBe(refusalStatus("/agui/agents/{agentId}", "post", 503));
      await expectDocumented("/agui/agents/{agentId}", "post", res);
      const caps = await fetch(`${base}/agui/agents/helper/capabilities`);
      expect(caps.status).toBe(503);
      await expectDocumented("/agui/agents/{agentId}/capabilities", "get", caps);
      const ok = await postRun(base, "reviewer", {
        threadId: newId(),
        runId: "run-1",
        messages: [{ id: "m-1", role: "user", content: "echo hi" }],
      });
      expect(ok.status).toBe(200);
      await ok.body?.cancel();
    } finally {
      await post("/__mock/registry?down=false");
    }
    // up again: back, and reset forgets the registry's agents
    expect((await list()).map((a) => a.id)).toContain("helper");
    await post("/__mock/reset");
    expect((await list()).map((a) => a.id)).toEqual(["adam", "reviewer", "verifier"]);
  });

  it("run route: RUN_STARTED first, the run to its terminal event, then EOF; frames conform", async () => {
    const { threadId, body } = await startThread("Implement the thing");
    expect(body[0]?.event).toMatchObject({ type: "RUN_STARTED", threadId, runId: "run-1" });
    expect(body.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "success" },
    });
    // the requester holds its own message: the user's text is not sent back
    expect(types(body)).not.toContain("TEXT_MESSAGE_START");
    const t = await waitForState(threadId, ["done"]);
    expect(t).toMatchObject({
      lastSeq: 5,
      target: { agentId: "adam" },
      title: "Implement the thing",
    });
  });

  it("connect route: replay, ids on the last frame of each log event, Last-Event-ID resumes", async () => {
    const { threadId } = await startThread("Another one");
    await waitForState(threadId, ["done"]);
    const all = await validated(
      await frames(await connect(base, threadId, { mode: "run" })),
      "connect",
    );
    const ids = all.flatMap((f) => (f.id === undefined ? [] : [f.id]));
    expect(ids).toEqual([1, 2, 3, 4, 5]);
    expect(types(all)[0]).toBe("RUN_STARTED");
    const resumed = await frames(await connect(base, threadId, { mode: "run", lastEventId: 3 }));
    expect(types(resumed).slice(0, 3)).toEqual([
      "RUN_STARTED",
      "SUBAGENT_STARTED",
      "STATE_SNAPSHOT",
    ]);
    expect(
      resumed
        .slice(3)
        .map((f) => f.id)
        .filter((v) => v !== undefined),
    ).toEqual([4, 5]);
    // a cursor at the end of a finished thread: nothing to send, the stream just ends
    expect(await frames(await connect(base, threadId, { mode: "run", lastEventId: 5 }))).toEqual(
      [],
    );
  });

  it("connect route stays open for the next run and streams it live", async () => {
    const { threadId } = await startThread("ask which branch");
    await waitForState(threadId, ["blocked"]);
    const ac = new AbortController();
    const live = frames(await connect(base, threadId, { lastEventId: 4, signal: ac.signal }), (f) =>
      isTerminal(f),
    );
    const answer = await postRun(base, "adam", {
      threadId,
      runId: "run-2",
      messages: [],
      resume: [
        {
          interruptId: "int-3",
          status: "resolved",
          payload: { askId: "int-3", answers: [{ id: "answer", value: "main" }] },
        },
      ],
    });
    expect(answer.status).toBe(200);
    const list = await validated(await live, "live");
    ac.abort();
    expect(types(list)[0]).toBe("RUN_STARTED");
    expect(list[0]?.event.runId).toBe("run-2");
    expect(list.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "success" },
    });
  });

  it("uses the selected release for the actor revision", async () => {
    const { threadId, body } = await startThread("Use staging", "adam", {
      forwardedProps: { [RELEASE_CHANNELS_URI]: { release: "staging" } },
    });
    const t = await waitForState(threadId, ["done"]);
    expect(t.target.release).toBe("staging");
    expect(JSON.stringify(body)).toContain('"revision":"coder-r51"');
  });

  it("rejects bad runs with a documented problem", async () => {
    const good = {
      threadId: newId(),
      runId: "r",
      messages: [{ id: "m", role: "user" as const, content: "hi" }],
    };
    const cases: [number, string, Parameters<typeof postRun>[2]][] = [
      [400, "adam", { ...good, threadId: "not-a-uuid" }],
      [404, "nope", good],
      [
        400,
        "reviewer",
        { ...good, forwardedProps: { [RELEASE_CHANNELS_URI]: { release: "staging" } } },
      ],
      [400, "adam", { ...good, forwardedProps: { [RELEASE_CHANNELS_URI]: { release: "nope" } } }],
      [422, "adam", { ...good, messages: [] }],
    ];
    for (const [status, agent, input] of cases) {
      const res = await postRun(base, agent, input);
      expect(res.status, JSON.stringify(input)).toBe(
        refusalStatus("/agui/agents/{agentId}", "post", status),
      );
      await expectDocumented("/agui/agents/{agentId}", "post", res);
    }
  });

  it("answers 409 for a run already open, a finished thread and another agent", async () => {
    const slow = await startThread("slow task", "reviewer");
    await waitForState(slow.threadId, ["working"]);
    const open = await postRun(base, "reviewer", {
      threadId: slow.threadId,
      runId: "run-2",
      messages: [{ id: "m-2", role: "user", content: "again" }],
    });
    expect(open.status).toBe(409);
    await expectDocumented("/agui/agents/{agentId}", "post", open);
    const other = await postRun(base, "adam", {
      threadId: slow.threadId,
      runId: "run-3",
      messages: [{ id: "m-3", role: "user", content: "again" }],
    });
    expect(other.status).toBe(409);
    await post(`/api/threads/${slow.threadId}/cancel`);
    await waitForState(slow.threadId, ["cancelled"]);
    // a finished thread is a conversation (ADR 0020): a message starts its next job
    const late = await postRun(base, "reviewer", {
      threadId: slow.threadId,
      runId: "run-4",
      messages: [{ id: "m-4", role: "user", content: "more" }],
    });
    expect(late.status).toBe(200);
    await late.text();
    await waitForState(slow.threadId, ["done"]);
    const exported = (await (
      await fetch(`${base}/api/threads/${slow.threadId}/export`)
    ).json()) as {
      job: { number: number };
      events: { kind: string; data: { job?: number } }[];
    };
    expect(exported.job.number).toBe(2);
    expect(exported.events.filter((e) => e.kind === "job_started").map((e) => e.data.job)).toEqual([
      2,
    ]);
  });

  it("answers 409 to an action on a card of a finished request", async () => {
    const { threadId } = await startThread("ui pick one", "reviewer");
    await waitForState(threadId, ["blocked"]);
    const action = (runId: string) =>
      postRun(base, "reviewer", {
        threadId,
        runId,
        messages: [],
        forwardedProps: {
          a2uiAction: {
            userAction: { name: "go", surfaceId: "s1", sourceComponentId: "go", context: {} },
          },
        },
      });
    const first = await action("run-2");
    expect(first.status).toBe(200);
    await first.text();
    await waitForState(threadId, ["done"]);
    const late = await action("run-3");
    expect(late.status).toBe(409);
    await expectDocumented("/agui/agents/{agentId}", "post", late);
  });

  it("answers 404 problems for unknown threads", async () => {
    const id = "00000000-0000-4000-8000-00000000ffff";
    const cases: [string, string, string][] = [
      ["/api/threads/{threadId}", "get", `/api/threads/${id}`],
      ["/api/threads/{threadId}/export", "get", `/api/threads/${id}/export`],
      ["/agui/threads/{threadId}/connect", "get", `/agui/threads/${id}/connect`],
    ];
    for (const [tpl, method, p] of cases) {
      const res = await fetch(base + p);
      expect(res.status).toBe(404);
      await expectDocumented(tpl, method, res);
    }
    const res = await post(`/api/threads/${id}/cancel`);
    expect(res.status).toBe(404);
    await expectDocumented("/api/threads/{threadId}/cancel", "post", res);
    const renamed = await patch(`/api/threads/${id}`, { title: "x" });
    expect(renamed.status).toBe(404);
    await expectDocumented("/api/threads/{threadId}", "patch", renamed);
  });

  it("rename (patchThread): the new title, a thread_titled event of the person, a snapshot on the stream", async () => {
    const { threadId } = await startThread("echo");
    await waitForState(threadId, ["done"]);
    const res = await patch(`/api/threads/${threadId}`, { title: "  A better name  " });
    expect(res.status).toBe(200);
    const thread = (await expectDocumented("/api/threads/{threadId}", "patch", res)) as Thread;
    expect(thread).toMatchObject({ id: threadId, title: "A better name", state: "done" });
    const got = await fetch(`${base}/api/threads/${threadId}`);
    expect(((await got.json()) as Thread).title).toBe("A better name");
    const listed = (await (await fetch(`${base}/api/threads`)).json()) as Thread[];
    expect(listed.find((t) => t.id === threadId)?.title).toBe("A better name");

    const doc = (await (await fetch(`${base}/api/threads/${threadId}/export`)).json()) as {
      events: { kind: string; actor: unknown; data: unknown }[];
    };
    const last = doc.events.at(-1);
    expect(last).toMatchObject({
      kind: "thread_titled",
      actor: { type: "user" },
      data: { title: "A better name", source: "user" },
    });
    // the same title again writes nothing
    const again = await patch(`/api/threads/${threadId}`, { title: "A better name" });
    expect(again.status).toBe(200);
    const after = (await (await fetch(`${base}/api/threads/${threadId}/export`)).json()) as {
      events: unknown[];
    };
    expect(after.events).toHaveLength(doc.events.length);

    // a viewer that connects reads the new title, and the rename's own run holds only a snapshot
    const list = await validated(
      await frames(await connect(base, threadId, { mode: "run" })),
      "replay",
    );
    const snapshots = list.filter((f) => f.event.type === "STATE_SNAPSHOT");
    expect(
      snapshots.every(
        (f) => (f.event.snapshot as { thread: { title: string } }).thread.title === "A better name",
      ),
    ).toBe(true);
    expect(types(list).slice(-3)).toEqual(["RUN_STARTED", "STATE_SNAPSHOT", "RUN_FINISHED"]);
  });

  it("rename while the run is open: a state snapshot on the open stream, no run of its own", async () => {
    const { threadId } = await startThread("slow task", "reviewer");
    await waitForState(threadId, ["working"]);
    const stream = await connect(base, threadId);
    expect(stream.status).toBe(200);
    const res = await patch(`/api/threads/${threadId}`, { title: "Mid-run" });
    expect(res.status).toBe(200);
    const seen = await frames(
      stream,
      (f) =>
        f.event.type === "STATE_SNAPSHOT" &&
        (f.event.snapshot as { thread: { title: string } }).thread.title === "Mid-run",
    );
    const last = seen.at(-1);
    expect(last?.id).toBeDefined();
    expect(seen.filter((f) => f.event.type === "RUN_STARTED")).toHaveLength(1);
  });

  it("rename refuses what cannot be a title with a documented 400 and writes nothing", async () => {
    const { threadId } = await startThread("echo");
    await waitForState(threadId, ["done"]);
    const before = (await (await fetch(`${base}/api/threads/${threadId}`)).json()) as Thread;
    const bad: unknown[] = [
      { title: "" },
      { title: "   " },
      { title: "two\nlines" },
      { title: "x".repeat(201) },
      { title: 3 },
      { title: null },
      {},
      // (a member the type does not name is dropped, not refused: `{title, state}` renames)
      ["title"],
    ];
    for (const body of bad) {
      const res = await patch(`/api/threads/${threadId}`, body);
      expect(res.status, JSON.stringify(body)).toBe(400);
      await expectDocumented("/api/threads/{threadId}", "patch", res);
    }
    const notJson = await fetch(`${base}/api/threads/${threadId}`, {
      method: "PATCH",
      headers: { "Content-Type": "application/json" },
      body: "not json",
    });
    expect(notJson.status).toBe(400);
    await expectDocumented("/api/threads/{threadId}", "patch", notJson);
    const after = (await (await fetch(`${base}/api/threads/${threadId}`)).json()) as Thread;
    expect(after).toEqual(before);
    const fits = await patch(`/api/threads/${threadId}`, { title: "x".repeat(200) });
    expect(fits.status).toBe(200);
  });

  it("describe (patchThread): the model's description arrives with the thread, a person's replaces it and clears it", async () => {
    const { threadId } = await startThread("describe talk to me", "reviewer");
    await waitForState(threadId, ["done"]);
    const get = async () =>
      (await (await fetch(`${base}/api/threads/${threadId}`)).json()) as Thread;
    // the model describes the thread a step after its job ends
    for (let i = 0; i < 200 && !(await get()).description; i++) {
      await new Promise((r) => setTimeout(r, 5));
    }
    expect((await get()).description).toBe("The person wants a plan for a test.");
    const listed = (await (await fetch(`${base}/api/threads`)).json()) as Thread[];
    expect(listed.find((t) => t.id === threadId)?.description).toBe(
      "The person wants a plan for a test.",
    );

    // a person writes one: trimmed, in the thread, the list and the export, as an event of the person
    const res = await patch(`/api/threads/${threadId}`, { description: "  Plan the test.  " });
    expect(res.status).toBe(200);
    const written = (await expectDocumented("/api/threads/{threadId}", "patch", res)) as Thread;
    expect(written.description).toBe("Plan the test.");
    const doc = (await (await fetch(`${base}/api/threads/${threadId}/export`)).json()) as {
      thread: Thread;
      events: { kind: string; actor: unknown; data: unknown }[];
    };
    expect(doc.thread.description).toBe("Plan the test.");
    expect(doc.events.at(-1)).toMatchObject({
      kind: "thread_described",
      actor: { type: "user" },
      data: { description: "Plan the test.", source: "user" },
    });
    // the same one again writes nothing
    expect(
      (await patch(`/api/threads/${threadId}`, { description: "Plan the test." })).status,
    ).toBe(200);
    const again = (await (await fetch(`${base}/api/threads/${threadId}/export`)).json()) as {
      events: unknown[];
    };
    expect(again.events).toHaveLength(doc.events.length);

    // both members in one request; the title and the description are each written
    const both = await patch(`/api/threads/${threadId}`, { title: "Test plan", description: "x" });
    expect(both.status).toBe(200);
    expect(await both.json()).toMatchObject({ title: "Test plan", description: "x" });

    // a person's description is final: an empty one clears it and stays cleared
    const cleared = await patch(`/api/threads/${threadId}`, { description: "" });
    expect(cleared.status).toBe(200);
    expect(((await cleared.json()) as Thread).description).toBeUndefined();
    expect((await get()).description).toBeUndefined();
    // a viewer reads no description in the replay's last snapshot
    const list = await validated(
      await frames(await connect(base, threadId, { mode: "run" })),
      "replay",
    );
    const last = list.filter((f) => f.event.type === "STATE_SNAPSHOT").at(-1);
    const snapshot = last?.event.snapshot as { thread: Record<string, unknown> } | undefined;
    expect(snapshot?.thread).toBeDefined();
    expect(snapshot?.thread).not.toHaveProperty("description");
  });

  it("describe refuses what cannot be a description with a documented 400 and writes nothing", async () => {
    const { threadId } = await startThread("echo");
    await waitForState(threadId, ["done"]);
    const before = (await (await fetch(`${base}/api/threads/${threadId}`)).json()) as Thread;
    const bad: unknown[] = [
      { description: "two\nlines" },
      { description: "x".repeat(501) },
      { description: 3 },
      { description: null },
      { description: "ok", title: "" }, // both are checked before either is written
    ];
    for (const body of bad) {
      const res = await patch(`/api/threads/${threadId}`, body);
      expect(res.status, JSON.stringify(body)).toBe(400);
      await expectDocumented("/api/threads/{threadId}", "patch", res);
    }
    expect((await (await fetch(`${base}/api/threads/${threadId}`)).json()) as Thread).toEqual(
      before,
    );
    expect((await patch(`/api/threads/${threadId}`, { description: "x".repeat(500) })).status).toBe(
      200,
    );
  });

  it("a description a person wrote is not replaced by the model's, which comes after it", async () => {
    const slow = createMockServer({ stepMs: 40, keepaliveMs: 1000 });
    await new Promise<void>((r) => slow.listen(0, "127.0.0.1", r));
    // nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
    const url = `http://127.0.0.1:${(slow.address() as AddressInfo).port}`;
    try {
      const id = newId();
      const run = await fetch(`${url}/agui/agents/reviewer`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Accept: "text/event-stream" },
        body: JSON.stringify({
          threadId: id,
          runId: "run-1",
          messages: [{ id: "m-1", role: "user", content: "describe talk to me" }],
        }),
      });
      await run.body?.cancel();
      const mine = await fetch(`${url}/api/threads/${id}`, {
        method: "PATCH",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ description: "Mine." }),
      });
      expect(mine.status).toBe(200);
      await new Promise((r) => setTimeout(r, 600));
      const thread = (await (await fetch(`${url}/api/threads/${id}`)).json()) as Thread;
      expect(thread.state).toBe("done");
      expect(thread.description).toBe("Mine.");
    } finally {
      slow.closeAllConnections();
      await new Promise<void>((r) => slow.close(() => r()));
    }
  });

  it("config (getConfig): the ui section with showDescriptions, the languages and the history capability, switched per session by a test hook", async () => {
    const history = {
      initialTurns: 12,
      pageTurns: 20,
      maxTurns: 100,
      projection: PROJECTION_VERSION,
      windowed: true,
    };
    // ADR 0085: the interface languages the deployment offers, the four when it names none
    const languages = ["en-GB", "fr-FR", "gsw-CH", "fur-IT"];
    const res = await fetch(`${base}/api/config`);
    expect(res.status).toBe(200);
    const search = { maxQueryLength: 200, maxTerms: 8 };
    const prompts = { limit: 100, maxVariables: 8, maxBodyBytes: 16384, maxRenderedBytes: 32768 };
    // ADR 0074: the capability of team presets, with the constants of docs/api/teams-v1.md
    const teams = {
      limit: 50,
      minMembers: 2,
      maxMembers: 8,
      maxCharterBytes: 4096,
      minMaxHandoffs: 6,
      maxMaxHandoffs: 20,
      defaultMaxHandoffs: 6,
      minPushTokens: 4000,
      maxPushTokens: 100_000,
      defaultPushTokens: 24_000,
    };
    expect(await expectDocumented("/api/config", "get", res)).toEqual({
      search,
      prompts,
      teams,
      userToolServers: { enabled: true },
      ui: { showDescriptions: true, languages, history },
    });
    const cookie = { Cookie: "mock-registry=config-test" };
    expect((await post("/__mock/config?showDescriptions=false&session=config-test")).status).toBe(
      204,
    );
    const off = await fetch(`${base}/api/config`, { headers: cookie });
    expect(await off.json()).toEqual({
      search,
      prompts,
      teams,
      userToolServers: { enabled: true },
      ui: { showDescriptions: false, languages, history },
    });
    // another session keeps its own
    expect(await (await fetch(`${base}/api/config`)).json()).toEqual({
      search,
      prompts,
      teams,
      userToolServers: { enabled: true },
      ui: { showDescriptions: true, languages, history },
    });
  });

  it("config (getConfig): ui.languages is the deployment's own list, and a malformed one is a 400 that writes nothing", async () => {
    const cookie = { Cookie: "mock-registry=languages-test" };
    const set = (query: string) => post(`/__mock/config?${query}&session=languages-test`);
    expect((await set("languages=en-GB,fr-FR")).status).toBe(204);
    const res = await fetch(`${base}/api/config`, { headers: cookie });
    expect(await expectDocumented("/api/config", "get", res)).toMatchObject({
      ui: { languages: ["en-GB", "fr-FR"] },
    });
    // a tag this client would not send, and an empty one: refused before anything is written
    expect((await set("languages=en-GB,en_CM")).status).toBe(400);
    expect((await set("languages=")).status).toBe(400);
    expect(await (await fetch(`${base}/api/config`, { headers: cookie })).json()).toMatchObject({
      ui: { languages: ["en-GB", "fr-FR"] },
    });
  });

  it("config (getConfig): ui.history is left out when the orchestrator does not serve it, and says whether to open from it", async () => {
    const cookie = { Cookie: "mock-registry=history-test" };
    const set = (query: string) => post(`/__mock/config?${query}&session=history-test`);
    expect((await set("history=off")).status).toBe(204);
    const without = (await (await fetch(`${base}/api/config`, { headers: cookie })).json()) as {
      ui: Record<string, unknown>;
    };
    expect(without.ui).not.toHaveProperty("history");
    expect((await set("history=on&initialTurns=5&pageTurns=7")).status).toBe(204);
    const on = await fetch(`${base}/api/config`, { headers: cookie });
    expect(await expectDocumented("/api/config", "get", on)).toMatchObject({
      ui: { history: { initialTurns: 5, pageTurns: 7, maxTurns: 100, windowed: false } },
    });
    expect((await set("history=windowed")).status).toBe(204);
    const windowed = await fetch(`${base}/api/config`, { headers: cookie });
    expect(await windowed.json()).toMatchObject({ ui: { history: { windowed: true } } });
    expect((await set("history=sideways")).status).toBe(400);
  });

  it("export: the thread as a ThreadExport attachment, with its whole log", async () => {
    const { threadId } = await startThread("echo");
    await waitForState(threadId, ["done"]);
    const res = await fetch(`${base}/api/threads/${threadId}/export`);
    expect(res.status).toBe(200);
    expect(res.headers.get("content-disposition")).toBe(
      `attachment; filename="thread-${threadId}.json"`,
    );
    const doc = (await expectDocumented("/api/threads/{threadId}/export", "get", res)) as {
      thread: Thread;
      events: { seq: number }[];
    };
    expect(doc.thread.id).toBe(threadId);
    expect(doc.events.map((e) => e.seq)).toEqual(doc.events.map((_, i) => i + 1));
    expect(doc.events.length).toBe(doc.thread.lastSeq);
  });

  it("artifact: a file the thread holds, inline or as an attachment, and the 404s (ADR 0032)", async () => {
    const { threadId } = await startThread("file make a chart", "reviewer");
    await waitForState(threadId, ["done"]);
    const doc = (await (await fetch(`${base}/api/threads/${threadId}/export`)).json()) as {
      events: { kind: string; data: { file?: { sha256: string; size: number } } }[];
    };
    const file = doc.events.find((e) => e.kind === "artifact")?.data.file;
    expect(file).toBeDefined();
    const sha = file?.sha256 ?? "";
    const path = `/api/threads/${threadId}/artifacts/${sha}`;

    const inline = await fetch(base + path);
    expect(inline.status).toBe(200);
    expect(inline.headers.get("content-type")).toBe("image/png");
    expect(inline.headers.get("content-disposition")).toBe('inline; filename="chart.png"');
    // the headers for a navigation (nosniff, the policy) are not carried: a file is never a page (ADR 0133)
    expect(inline.headers.get("cache-control")).toBe("private, max-age=31536000, immutable");
    expect((await inline.arrayBuffer()).byteLength).toBe(file?.size);

    const download = await fetch(`${base}${path}?download=1`);
    expect(download.headers.get("content-disposition")).toBe('attachment; filename="chart.png"');

    for (const missing of [
      `/api/threads/${threadId}/artifacts/${"0".repeat(64)}`,
      `/api/threads/${newId()}/artifacts/${sha}`,
    ]) {
      const res = await fetch(base + missing);
      expect(res.status).toBe(404);
      await expectDocumented("/api/threads/{threadId}/artifacts/{sha256}", "get", res);
    }
    // `download` is a Boolean of the schema (ADR 0133): anything else is an invalid argument
    const bad = await fetch(`${base}${path}?download=2`);
    expect(bad.status).toBe(422);
    await expectDocumented("/api/threads/{threadId}/artifacts/{sha256}", "get", bad);
  });

  it("attachment: a person's file is kept by its hash and read back; too large and empty are refused, nothing kept (uploadAttachment)", async () => {
    const { threadId } = await startThread("hello", "reviewer");
    const path = `/api/threads/${threadId}/attachments`;
    const bytes = Buffer.from("hello, file");
    const res = await fetch(base + path, {
      method: "POST",
      headers: {
        "content-type": "text/plain",
        "content-disposition": 'attachment; filename="note.txt"',
      },
      body: bytes,
    });
    expect(res.status).toBe(200);
    const kept = (await res.json()) as {
      sha256: string;
      size: number;
      mediaType: string;
      filename: string;
      url: string;
    };
    expect(kept).toMatchObject({
      size: bytes.length,
      mediaType: "text/plain",
      filename: "note.txt",
    });
    expect(kept.sha256).toMatch(/^[0-9a-f]{64}$/);
    // uploading does not widen who reads it, and the owner reads it back
    const back = await fetch(`${base}/api/threads/${threadId}/artifacts/${kept.sha256}`);
    expect(Buffer.from(await back.arrayBuffer()).equals(bytes)).toBe(true);

    const big = await fetch(base + path, {
      method: "POST",
      body: Buffer.alloc(10 * 1024 * 1024 + 1),
    });
    expect(big.status).toBe(400);
    expect(((await big.json()) as { code?: string }).code).toBe("too_large");
    const empty = await fetch(base + path, { method: "POST", body: Buffer.alloc(0) });
    expect(((await empty.json()) as { code?: string }).code).toBe("empty_body");
    const other = await fetch(`${base}/api/threads/${newId()}/attachments`, {
      method: "POST",
      body: bytes,
    });
    expect(other.status).toBe(404);
  });

  it("import: an export file becomes a done thread with one thread_imported event (importThread)", async () => {
    const file = {
      format: "another-agentic-system/thread-export",
      version: 1,
      thread: { title: "Old chat" },
      events: [
        { kind: "user_message", data: { text: "hi" } },
        { kind: "agent_message", actor: { name: "coder" }, data: { text: "yo", isFinal: true } },
      ],
    };
    const res = await fetch(`${base}/api/thread-imports?agentId=reviewer`, {
      method: "POST",
      body: JSON.stringify(file),
    });
    const made = (await expectDocumented("/api/thread-imports", "post", res)) as {
      threadId: string;
      turns: number;
    };
    expect(made.turns).toBe(2);
    const exported = (await (
      await fetch(`${base}/api/threads/${made.threadId}/export`)
    ).json()) as {
      thread: Thread;
      events: { kind: string }[];
    };
    expect(exported.thread.state).toBe("done");
    expect(exported.thread.title).toBe("Old chat");
    expect(exported.events.map((e) => e.kind)).toEqual(["thread_imported"]);
    // the screen's stream says each turn as a message that is marked imported, and the words as plain text
    const seen = await frames(
      await connect(base, made.threadId),
      (f) => f.event.type === "RUN_FINISHED",
    );
    const starts = seen.filter((f) => f.event.type === "TEXT_MESSAGE_START").map((f) => f.event);
    expect(starts.map((e) => e.role)).toEqual(["user", "assistant"]);
    expect(starts.every((e) => (e.metadata as { imported?: boolean }).imported === true)).toBe(
      true,
    );
    const bad = await fetch(`${base}/api/thread-imports?agentId=reviewer`, {
      method: "POST",
      body: "not json",
    });
    expect(bad.status).toBe(400);
  });

  it("artifacts: the files a thread's log names, by name, answer the schema (listThreadArtifacts)", async () => {
    const { threadId } = await startThread("file make a chart", "reviewer");
    await waitForState(threadId, ["done"]);
    const doc = (await (await fetch(`${base}/api/threads/${threadId}/export`)).json()) as {
      events: { kind: string; data: { file?: { sha256: string } } }[];
    };
    const sha = doc.events.find((e) => e.kind === "artifact")?.data.file?.sha256 ?? "";
    const res = await fetch(`${base}/api/threads/${threadId}/artifacts`);
    expect(res.status).toBe(200);
    const listed = (await expectDocumented("/api/threads/{threadId}/artifacts", "get", res)) as {
      artifacts: { name: string; versions: { version: number; sha256: string }[] }[];
      truncated: boolean;
      filesErased: boolean;
    };
    expect(listed.truncated).toBe(false);
    expect(listed.filesErased).toBe(false);
    expect(listed.artifacts.flatMap((a) => a.versions.map((v) => v.sha256))).toContain(sha);
    expect(listed.artifacts.every((a) => a.versions[0]?.version === 1)).toBe(true);
    // another thread is a 404, answered as the schema's refusal
    const missing = await fetch(`${base}/api/threads/${newId()}/artifacts`);
    expect(missing.status).toBe(404);
    await expectDocumented("/api/threads/{threadId}/artifacts", "get", missing);
  });

  it("artifact: a file the age sweep erased is `file_erased`, a not-found error whose code tells it from a file that never was (ADR 0094)", async () => {
    const { threadId } = await startThread("file make a chart", "reviewer");
    await waitForState(threadId, ["done"]);
    const doc = (await (await fetch(`${base}/api/threads/${threadId}/export`)).json()) as {
      events: { kind: string; data: { file?: { sha256: string } } }[];
    };
    const sha = doc.events.find((e) => e.kind === "artifact")?.data.file?.sha256 ?? "";
    const path = `/api/threads/${threadId}/artifacts/${sha}`;
    expect((await fetch(base + path)).status).toBe(200);

    expect(
      (await fetch(`${base}/__mock/erase-files?thread=${threadId}`, { method: "POST" })).status,
    ).toBe(204);
    const gone = await fetch(base + path);
    // CrateStack has no `Gone`: the orchestrator's procedure edge is a not-found error that keeps the code
    expect(gone.status).toBe(404);
    const problem = (await expectDocumented(
      "/api/threads/{threadId}/artifacts/{sha256}",
      "get",
      gone,
    )) as {
      code?: string;
    };
    expect(problem.code).toBe("file_erased");
    // the log still names the file: the export is not rewritten
    const after = (await (
      await fetch(`${base}/api/threads/${threadId}/export`)
    ).json()) as typeof doc;
    expect(after.events.find((e) => e.kind === "artifact")?.data.file?.sha256).toBe(sha);
  });

  it("artifact: the three kinds of kept file of the `files` scenario, each served as its preview says", async () => {
    const { threadId } = await startThread("files make some", "reviewer");
    await waitForState(threadId, ["done"]);
    const doc = (await (await fetch(`${base}/api/threads/${threadId}/export`)).json()) as {
      events: { kind: string; data: { file?: { sha256: string; filename: string } } }[];
    };
    const files = doc.events.flatMap((e) =>
      e.kind === "artifact" && e.data.file ? [e.data.file] : [],
    );
    expect(files.map((f) => f.filename)).toEqual(["results.png", "notes.txt", "export.zip"]);
    const served = await Promise.all(
      files.map((f) => fetch(`${base}/api/threads/${threadId}/artifacts/${f.sha256}`)),
    );
    expect(served.map((r) => r.headers.get("content-type"))).toEqual([
      "image/png",
      "text/plain; charset=utf-8",
      "application/zip",
    ]);
    // a preview type is inline, an archive is an attachment even without ?download=1
    expect(served.map((r) => r.headers.get("content-disposition")?.split(";")[0])).toEqual([
      "inline",
      "inline",
      "attachment",
    ]);
    expect(await served[1]?.text()).toContain("Results of the run");
  });

  it("connect route rejects a bad cursor and a bad mode with 400", async () => {
    const { threadId } = await startThread("echo");
    for (const res of [
      await fetch(`${base}/agui/threads/${threadId}/connect`, {
        headers: { "Last-Event-ID": "x" },
      }),
      await fetch(`${base}/agui/threads/${threadId}/connect?mode=forever`),
    ]) {
      expect(res.status).toBe(refusalStatus("/agui/threads/{threadId}/connect", "get", 400));
      await expectDocumented("/agui/threads/{threadId}/connect", "get", res);
    }
  });

  it("capabilities: an AgentCapabilities, with the release channels only for coder", async () => {
    for (const [agent, releases] of [
      ["adam", true],
      ["reviewer", false],
    ] as const) {
      const res = await fetch(`${base}/agui/agents/${agent}/capabilities`);
      const doc = (await expectDocumented("/agui/agents/{agentId}/capabilities", "get", res)) as {
        custom?: Record<string, unknown>;
      };
      expect(doc.custom !== undefined).toBe(releases);
    }
    const missing = await fetch(`${base}/agui/agents/nope/capabilities`);
    expect(missing.status).toBe(404);
    await expectDocumented("/agui/agents/{agentId}/capabilities", "get", missing);
  });

  it("cancel: 202, then the cancelled outcome on the stream", async () => {
    const { threadId } = await startThread("slow task", "reviewer");
    await waitForState(threadId, ["working"]);
    const res = await post(`/api/threads/${threadId}/cancel`);
    expect(res.status).toBe(200);
    await expectDocumented("/api/threads/{threadId}/cancel", "post", res);
    await waitForState(threadId, ["cancelled"]);
    const list = await frames(await connect(base, threadId, { mode: "run" }));
    expect(list.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "cancelled" },
    });
  });

  it("agent failure: a failed status with the agent's detail, RUN_ERROR agent_failed, no error activity", async () => {
    const { threadId, body } = await startThread("fail please", "reviewer");
    await waitForState(threadId, ["failed"]);
    expect(body.at(-1)?.event).toMatchObject({
      type: "RUN_ERROR",
      code: "agent_failed",
      message: "scripted failure",
    });
    expect(JSON.stringify(body)).not.toContain("vymalo.error");
  });

  it("partial (mock only): one message, said once", async () => {
    const { threadId } = await startThread("partial please");
    await waitForState(threadId, ["done"]);
    const list = await frames(await connect(base, threadId, { mode: "run" }));
    const say = list.filter(
      (f) => f.event.type === "TEXT_MESSAGE_CONTENT" && !f.event.subagentRunId === false,
    );
    expect(say.map((f) => f.event.delta).join("")).toContain(
      "I'll start with the failing test, then make",
    );
    expect(
      list.filter((f) => f.event.type === "TEXT_MESSAGE_END" && f.event.subagentRunId),
    ).toHaveLength(1);
  });

  it("unreachable (mock only): an error activity, then RUN_ERROR delivery_failed and blocked", async () => {
    const { threadId, body } = await startThread("unreachable agent");
    await waitForState(threadId, ["blocked"]);
    expect(body.at(-1)?.event).toMatchObject({ type: "RUN_ERROR", code: "delivery_failed" });
    expect(JSON.stringify(body)).toContain('"activityType":"vymalo.error"');
  });

  it("verify-red-once (the gate): the run stays open across the attempts, and the thread says where its job stands", async () => {
    const { threadId, body } = await startThread("verify-red-once fix the login", "reviewer");
    // one run, from RUN_STARTED to RUN_FINISHED success; the agent finishing twice does not end it
    expect(types(body).filter((t) => t === "RUN_STARTED")).toHaveLength(1);
    expect(types(body).filter((t) => t === "SUBAGENT_FINISHED")).toHaveLength(2);
    expect(body.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "success" },
    });
    const thread = await waitForState(threadId, ["done"]);
    expect(thread.job).toEqual({
      attempt: 2,
      maxAttempts: 3,
      gate: ["agent_checks"],
      sha: "0000000000000000000000000000000000000002",
    });
    // the list carries the job too, and a thread without a gate has none
    const listed = (await expectDocumented(
      "/api/threads",
      "get",
      await fetch(`${base}/api/threads?limit=100`),
    )) as Thread[];
    expect(listed.find((t) => t.id === threadId)?.job?.attempt).toBe(2);
    const plain = await startThread("echo hi", "reviewer");
    expect((await waitForState(plain.threadId, ["done"])).job).toBeUndefined();
  });

  it("verify-red: RUN_ERROR checks_failed after the last attempt, thread failed on attempt 3 of 3", async () => {
    const { threadId, body } = await startThread("verify-red fix the login", "reviewer");
    expect(body.at(-1)?.event).toMatchObject({
      type: "RUN_ERROR",
      code: "checks_failed",
      metadata: { "vymalo.problem": { title: "Checks failed" } },
    });
    const thread = await waitForState(threadId, ["failed"]);
    expect(thread.job).toMatchObject({ attempt: 3, maxAttempts: 3 });
  });

  it("verify-reviewed (the verifier agent of the gate): the verifier is a subagent of its own, with its verdict as the result", async () => {
    const { threadId, body } = await startThread("verify-reviewed fix the login", "reviewer");
    const events = body.map((f) => f.event);
    const started = events.filter(
      (e) => e.type === "SUBAGENT_STARTED" && String(e.subagentRunId).startsWith("sub-verify-"),
    );
    // one per verification, named after the verifier agent, the id the real projection gives it
    expect(started.map((e) => [e.subagentRunId, e.name])).toEqual([
      ["sub-verify-1", "verifier"],
      ["sub-verify-2", "verifier"],
    ]);
    const finished = events.filter(
      (e) => e.type === "SUBAGENT_FINISHED" && String(e.subagentRunId).startsWith("sub-verify-"),
    );
    expect(finished.map((e) => [e.subagentRunId, e.result])).toEqual([
      ["sub-verify-1", { passed: false }],
      ["sub-verify-2", { passed: true }],
    ]);
    // it starts on its pending card and ends on its verdict, never before or after
    const at = (type: string, run: string) =>
      events.findIndex((e) => e.type === type && e.subagentRunId === run);
    const card = (status: string, attempt: number) =>
      events.findIndex(
        (e) =>
          e.activityType === "vymalo.check" &&
          (e.content as { status?: string; attempt?: number }).status === status &&
          (e.content as { attempt?: number }).attempt === attempt,
      );
    expect(at("SUBAGENT_STARTED", "sub-verify-1")).toBe(card("pending", 1) - 1);
    expect(at("SUBAGENT_FINISHED", "sub-verify-1")).toBe(card("failed", 1) + 1);
    expect(at("SUBAGENT_FINISHED", "sub-verify-2")).toBe(card("passed", 2) + 1);
    const thread = await waitForState(threadId, ["done"]);
    expect(thread.job).toMatchObject({ attempt: 2, maxAttempts: 3, gate: ["verifier"] });
  });

  it("verify-reviewed-red: three verdicts of findings, RUN_ERROR checks_failed, every verifier subagent closed", async () => {
    const { threadId, body } = await startThread("verify-reviewed-red fix the login", "reviewer");
    expect(body.at(-1)?.event).toMatchObject({ type: "RUN_ERROR", code: "checks_failed" });
    const results = body
      .map((f) => f.event)
      .filter(
        (e) => e.type === "SUBAGENT_FINISHED" && String(e.subagentRunId).startsWith("sub-verify-"),
      )
      .map((e) => e.result);
    expect(results).toEqual([{ passed: false }, { passed: false }, { passed: false }]);
    expect((await waitForState(threadId, ["failed"])).job).toMatchObject({ attempt: 3 });
  });

  it("verify-reviewed-wait (mock only): a client that joins is told about the verifier, and Cancel ends it as canceled", async () => {
    const { threadId } = await startThread("verify-reviewed-wait ship it", "reviewer");
    for (let i = 0; i < 200; i++) {
      const t = (await (await fetch(`${base}/api/threads/${threadId}`)).json()) as Thread;
      if (t.lastSeq >= 6) break; // the verifier's pending card is the 6th event: the script now waits
      await new Promise((r) => setTimeout(r, 10));
    }
    const ac = new AbortController();
    const live = frames(await connect(base, threadId, { lastEventId: 6, signal: ac.signal }), (f) =>
      isTerminal(f),
    );
    expect((await post(`/api/threads/${threadId}/cancel`)).status).toBe(200);
    const list = await live;
    ac.abort();
    expect(list.slice(0, 3).map((f) => f.event.type)).toEqual([
      "RUN_STARTED",
      "SUBAGENT_STARTED",
      "STATE_SNAPSHOT",
    ]);
    expect(list[1]?.event).toMatchObject({ subagentRunId: "sub-verify-1", name: "verifier" });
    expect(list.slice(0, 3).every((f) => f.id === undefined)).toBe(true);
    const finished = list.find((f) => f.event.type === "SUBAGENT_FINISHED");
    expect(finished?.event).toMatchObject({
      subagentRunId: "sub-verify-1",
      result: { status: "canceled" },
    });
    expect(list.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "cancelled" },
    });
    await waitForState(threadId, ["cancelled"]);
  });

  it("verify-ci (the orchestrator's CI story): a red report, a rework, a green report; a vymalo.ci card for each report", async () => {
    const { threadId, body } = await startThread("verify-ci fix the login", "reviewer");
    expect(body.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "success" },
    });
    const thread = await waitForState(threadId, ["done"]);
    expect(thread.job).toMatchObject({ attempt: 2, gate: ["ci"] });
    const cards = body.filter((f) => f.event.activityType === "vymalo.ci");
    expect(cards.map((f) => f.event.content)).toMatchObject([
      {
        name: "ci/build",
        conclusion: "failure",
        passed: false,
        shortSha: "0000000",
        provider: "generic",
        repository: "github.com/acme/demo",
        url: "https://ci.example.com/runs/1",
      },
      { name: "ci/build", conclusion: "success", passed: true, summary: "3 tests passed" },
    ]);
    // the orchestrator's own card (no subagent), one per report
    expect(cards.every((f) => f.event.subagentRunId === undefined)).toBe(true);
    expect(new Set(cards.map((f) => f.event.messageId)).size).toBe(2);
    const order = body
      .filter((f) =>
        ["vymalo.check", "vymalo.ci", "vymalo.rework"].includes(String(f.event.activityType)),
      )
      .map(
        (f) =>
          `${String(f.event.activityType)}:${String((f.event.content as { status?: string }).status ?? "")}`,
      );
    expect(order).toEqual([
      "vymalo.check:pending",
      "vymalo.ci:",
      "vymalo.check:failed",
      "vymalo.rework:",
      "vymalo.check:pending",
      "vymalo.ci:",
      "vymalo.check:passed",
    ]);
  });

  it("verify-ci-stale (mock only): every report has a card, a late one for an older push included", async () => {
    const { threadId, body } = await startThread("verify-ci-stale ship it", "reviewer");
    await waitForState(threadId, ["done"]);
    const cards = body.filter((f) => f.event.activityType === "vymalo.ci");
    expect(
      cards.map((f) => (f.event.content as { sha: string; conclusion: string }).conclusion),
    ).toEqual(["failure", "success"]);
    expect(new Set(cards.map((f) => f.event.messageId)).size).toBe(2);
  });

  it("verify-wait (mock only): the thread stays verifying with a pending CI check; Cancel ends it", async () => {
    const { threadId } = await startThread("verify-wait ship it", "reviewer");
    await waitForState(threadId, ["verifying"]);
    for (let i = 0; i < 200; i++) {
      const t = (await (await fetch(`${base}/api/threads/${threadId}`)).json()) as Thread;
      if (t.lastSeq >= 7) break; // the pending CI check is the 7th event: the script now waits
      await new Promise((r) => setTimeout(r, 10));
    }
    // a message while a run is open is refused, verifying included
    const busy = await postRun(base, "reviewer", {
      threadId,
      runId: "run-2",
      messages: [{ id: "m-2", role: "user", content: "hello?" }],
    });
    expect(busy.status).toBe(409);
    await expectDocumented("/agui/agents/{agentId}", "post", busy);
    expect((await post(`/api/threads/${threadId}/cancel`)).status).toBe(200);
    const cancelled = await waitForState(threadId, ["cancelled"]);
    expect(cancelled.job).toMatchObject({ attempt: 1, gate: ["ci", "agent_checks"] });
    const list = await frames(await connect(base, threadId, { mode: "run" }));
    const cards = list.filter((f) => f.event.activityType === "vymalo.check");
    expect(cards.map((f) => f.event.messageId)).toEqual(["check-1-1-agent_checks", "check-1-1-ci"]);
    expect(list.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "cancelled" },
    });
  });

  it("ui (mock only, the orchestrator's a2ui story): a surface, then an action that continues the scenario", async () => {
    const { threadId, body } = await startThread("ui pick one", "reviewer");
    expect(body.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "interrupt" },
    });
    const surfaces = body.filter((f) => f.event.activityType === "a2ui-surface");
    // two snapshots of ONE surface (one message id); the second holds both payloads
    expect(new Set(surfaces.map((f) => f.event.messageId)).size).toBe(1);
    expect(surfaces).toHaveLength(2);
    expect(
      surfaces.map(
        (f) => (f.event.content as { a2ui_operations: unknown[] }).a2ui_operations.length,
      ),
    ).toEqual([1, 2]);
    await waitForState(threadId, ["blocked"]);

    const action = (over: Record<string, unknown> = {}, id = newId()) => ({
      threadId,
      runId: id,
      messages: [],
      forwardedProps: {
        a2uiAction: {
          userAction: {
            name: "go",
            surfaceId: "s1",
            sourceComponentId: "go",
            context: { choice: "a" },
            ...over,
          },
        },
      },
    });
    // refused before anything is written: shape, size, a surface the thread does not have
    const refusals: [number, Record<string, unknown>][] = [
      [422, { name: 3 }],
      [422, { sourceComponentId: undefined }],
      [422, { surfaceId: "other" }],
      [422, { context: [] }],
      [413, { name: "x".repeat(257) }],
      [413, { context: { big: "x".repeat(17 * 1024) } }],
    ];
    for (const [status, over] of refusals) {
      const res = await postRun(base, "reviewer", action(over) as Parameters<typeof postRun>[2]);
      expect(res.status, JSON.stringify(over).slice(0, 80)).toBe(
        refusalStatus("/agui/agents/{agentId}", "post", status),
      );
      await expectDocumented("/agui/agents/{agentId}", "post", res);
    }
    // an action together with a message is refused; the thread still waits
    const together = {
      ...action(),
      messages: [{ id: "m-x", role: "user" as const, content: "hi" }],
    };
    expect((await postRun(base, "reviewer", together)).status).toBe(422);
    expect((await fetch(`${base}/api/threads/${threadId}`).then((r) => r.json())).state).toBe(
      "blocked",
    );

    const ok = await postRun(base, "reviewer", action() as Parameters<typeof postRun>[2]);
    expect(ok.status).toBe(200);
    const run = await validated(await frames(ok), "action run frames");
    expect(run.at(-1)?.event).toMatchObject({ type: "RUN_FINISHED", outcome: { type: "success" } });
    expect(JSON.stringify(run)).toContain("answered: ui-action go");
    await waitForState(threadId, ["done"]);
    // a finished thread takes no action
    const late = await postRun(base, "reviewer", action() as Parameters<typeof postRun>[2]);
    expect(late.status).toBe(409);
    await expectDocumented("/agui/agents/{agentId}", "post", late);
    // and neither does a thread that does not exist
    const none = await postRun(base, "reviewer", {
      ...action(),
      threadId: newId(),
    } as Parameters<typeof postRun>[2]);
    expect(none.status).toBe(422);
  });

  it("an action is refused while a run is open", async () => {
    const { threadId } = await startThread("ui pick one", "reviewer");
    await waitForState(threadId, ["blocked"]);
    const first = await postRun(base, "reviewer", {
      threadId,
      runId: newId(),
      messages: [],
      forwardedProps: {
        a2uiAction: {
          userAction: { name: "go", surfaceId: "s1", sourceComponentId: "go", context: {} },
        },
      },
    });
    expect(first.status).toBe(200);
    // the run of the first action is open now (the response is still streaming): a second is 409
    const second = await postRun(base, "reviewer", {
      threadId,
      runId: newId(),
      messages: [],
      forwardedProps: {
        a2uiAction: {
          userAction: { name: "go", surfaceId: "s1", sourceComponentId: "go", context: {} },
        },
      },
    });
    expect(second.status).toBe(409);
    // and so is one that says how it is delivered: only a message is sent while the agent works
    // (ADR 0036; the orchestrator's `finish` answers RunInProgress)
    for (const send of ["steer", "interrupt"]) {
      const sent = await postRun(base, "reviewer", {
        threadId,
        runId: newId(),
        messages: [],
        forwardedProps: {
          "vymalo.send": send,
          a2uiAction: {
            userAction: { name: "go", surfaceId: "s1", sourceComponentId: "go", context: {} },
          },
        },
      });
      expect(sent.status, send).toBe(409);
    }
    await first.text();
  });

  it("lists threads newest first, with limit and before", async () => {
    const res = await fetch(`${base}/api/threads?limit=100`);
    const all = (await expectDocumented("/api/threads", "get", res)) as Thread[];
    expect(all.length).toBeGreaterThanOrEqual(3);
    const times = all.map((t) => t.createdAt);
    expect([...times].sort().reverse()).toEqual(times);
    const r2 = await fetch(`${base}/api/threads?limit=1`);
    const one = (await expectDocumented("/api/threads", "get", r2)) as Thread[];
    expect(one.map((t) => t.id)).toEqual([all[0]?.id]);
    const r3 = await fetch(`${base}/api/threads?limit=1&before=${all[0]?.id}`);
    const next = (await expectDocumented("/api/threads", "get", r3)) as Thread[];
    expect(next.map((t) => t.id)).toEqual([all[1]?.id]);
  });
});

describe("the UI catalog (ADR 0023), as the mock records it", () => {
  const ref = (version = OWN_CATALOG.version, digest = OWN_CATALOG.digest) => ({
    catalogId: OWN_CATALOG.catalogId,
    version,
    digest,
  });
  /** A catalog that is not the build's: one more component, a version and a digest of its own. */
  const catalogV = async (version: number) => {
    const catalog = {
      ...OWN_CATALOG.catalog,
      components: {
        ...OWN_CATALOG.catalog.components,
        [`Extra${version}`]: {
          type: "object",
          properties: { component: { const: `Extra${version}` } },
        },
      },
    };
    return { ...OWN_CATALOG, version, catalog, digest: await catalogDigest(catalog) };
  };
  /** The `uiCatalog` of each snapshot of a run. */
  const snapshots = (list: Frame[]) =>
    list
      .filter((f) => f.event.type === "STATE_SNAPSHOT")
      .map((f) => (f.event.snapshot as { thread: { uiCatalog?: unknown } }).thread.uiCatalog);

  it("records the catalog a run carries, and says it in every snapshot of the thread", async () => {
    const { body } = await startThread("Implement the thing", "adam", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    const says = snapshots(body);
    expect(says.length).toBeGreaterThan(0);
    for (const s of says) expect(s).toEqual(ref());
  });

  it("a thread nobody told about the catalog has none in its snapshots", async () => {
    const { body } = await startThread("Implement the thing");
    expect(snapshots(body).every((s) => s === undefined)).toBe(true);
  });

  it("refuses a malformed catalog before anything is written", async () => {
    const bad: [number, string, unknown][] = [
      [400, "not an object", "text"],
      [
        400,
        "a digest that is not the catalog's",
        { ...OWN_CATALOG, digest: `sha256:${"0".repeat(64)}` },
      ],
      [400, "a malformed digest", { ...OWN_CATALOG, digest: "sha256:ABC" }],
      [400, "a version of 0", { ...OWN_CATALOG, version: 0 }],
      [400, "a version over a million", { ...OWN_CATALOG, version: 1_000_001 }],
      [400, "a catalogId that is not https", { ...OWN_CATALOG, catalogId: "http://x.test/c" }],
      [
        400,
        "a catalog of another catalogId",
        { ...OWN_CATALOG, catalogId: "https://x.test/other" },
      ],
      [
        400,
        "a component name that is not a name",
        {
          ...OWN_CATALOG,
          catalog: { ...OWN_CATALOG.catalog, components: { lower: {} } },
        },
      ],
      [
        413,
        "a catalog over 64 KiB",
        {
          ...OWN_CATALOG,
          catalog: {
            ...OWN_CATALOG.catalog,
            components: { Big: { description: "x".repeat(65 * 1024) } },
          },
        },
      ],
    ];
    for (const [status, label, value] of bad) {
      const threadId = newId();
      const res = await postRun(base, "adam", {
        threadId,
        runId: "run-1",
        messages: [{ id: "m-1", role: "user", content: "Implement the thing" }],
        forwardedProps: { [UI_CATALOG_PROP]: value },
      });
      expect(res.status, label).toBe(refusalStatus("/agui/agents/{agentId}", "post", status));
      await expectDocumented("/agui/agents/{agentId}", "post", res);
      // nothing was created
      expect((await fetch(`${base}/api/threads/${threadId}`)).status, label).toBe(404);
    }
  });

  it("a newer catalog in a later run becomes the thread's; an older one never does", async () => {
    const v1 = await catalogV(1);
    const v2 = await catalogV(2);
    const { threadId } = await startThread("ask a question", "adam", {
      forwardedProps: { [UI_CATALOG_PROP]: v1 },
    });
    await waitForState(threadId, ["blocked"]);
    // the answer carries v2: the snapshots of that run say 2
    const answer = await postRun(base, "adam", {
      threadId,
      runId: newId(),
      messages: [],
      resume: [
        {
          interruptId: "int-3",
          status: "resolved",
          payload: { askId: "int-3", answers: [{ id: "answer", value: "main" }] },
        },
      ],
      forwardedProps: { [UI_CATALOG_PROP]: v2 },
    });
    expect(answer.status).toBe(200);
    const run = await validated(await frames(answer), "answer");
    for (const s of snapshots(run)) expect(s).toEqual(ref(2, v2.digest));
    await waitForState(threadId, ["done"]);
    // an older UI's catalog on the next job is recorded and not current
    const next = await postRun(base, "adam", {
      threadId,
      runId: newId(),
      messages: [{ id: "m-next", role: "user", content: "Also this" }],
      forwardedProps: { [UI_CATALOG_PROP]: v1 },
    });
    expect(next.status).toBe(200);
    const again = await validated(await frames(next), "next job");
    for (const s of snapshots(again)) expect(s).toEqual(ref(2, v2.digest));
  });

  it("records each catalog in the log, first in its commit and once per digest, with no frame of its own", async () => {
    const v1 = await catalogV(1);
    const v2 = await catalogV(2);
    const { threadId, body } = await startThread("echo hi", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: v1 },
    });
    // the run opens with the message: a catalog has no frame, the snapshots say which one counts
    expect(body[0]?.event.type).toBe("RUN_STARTED");
    await waitForState(threadId, ["done"]);
    const run = async (n: number, props: unknown) => {
      const res = await postRun(base, "reviewer", {
        threadId,
        runId: newId(),
        messages: [{ id: `m-${n}`, role: "user", content: "echo again" }],
        forwardedProps: { [UI_CATALOG_PROP]: props },
      });
      expect(res.status).toBe(200);
      await frames(res);
      await waitForState(threadId, ["done"]);
    };
    // the digest again is not recorded twice; a newer one is; an older one is recorded, never current
    await run(2, v1);
    await run(3, v2);
    const olderCatalog = {
      ...OWN_CATALOG.catalog,
      components: {
        ...OWN_CATALOG.catalog.components,
        Older: { type: "object", properties: { component: { const: "Older" } } },
      },
    };
    const older = { ...v1, catalog: olderCatalog, digest: await catalogDigest(olderCatalog) };
    await run(4, older);
    const res = await fetch(`${base}/api/threads/${threadId}/export`);
    const doc = (await expectDocumented("/api/threads/{threadId}/export", "get", res)) as {
      events: { seq: number; kind: string; data: { version?: number; digest?: string } }[];
    };
    const kinds = doc.events.map((e) => e.kind);
    expect(kinds[0]).toBe("ui_catalog");
    expect(doc.events.filter((e) => e.kind === "ui_catalog").map((e) => e.data.digest)).toEqual([
      v1.digest,
      v2.digest,
      older.digest,
    ]);
    // each catalog comes right before the message that carried it
    for (const [i, e] of doc.events.entries()) {
      if (e.kind === "ui_catalog") expect(kinds[i + 1]).toBe("user_message");
    }
    // a replay shows the catalog as of each point: version 1, then 2 from the third job on, and
    // the older one that came last never counts
    const replay = snapshots(await frames(await connect(base, threadId, { mode: "run" })));
    expect(replay[0]).toEqual(ref(1, v1.digest));
    expect(replay.at(-1)).toEqual(ref(2, v2.digest));
    const versions = replay.map((s) => (s as { version: number }).version);
    expect([...versions].sort((a, b) => a - b)).toEqual(versions);
  });

  it("catalog-newer (mock only): the thread's catalog is version 99, whatever the web sent", async () => {
    const { body } = await startThread("catalog-newer please", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    for (const s of snapshots(body)) {
      expect(s).toMatchObject({ catalogId: OWN_CATALOG.catalogId, version: 99 });
    }
    const surface = body.find((f) => f.event.activityType === "a2ui-surface");
    expect(JSON.stringify(surface?.event.content)).toContain("Gizmo");
  });
});

describe("choices (mock only): a Choices of three questions, and the answer", () => {
  it("sends the surface under the web's catalog, asks, and echoes what the answers chose", async () => {
    const { threadId, body } = await startThread("choices please", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    expect(body.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "interrupt" },
    });
    const surfaces = body.filter((f) => f.event.activityType === "a2ui-surface");
    const content = surfaces.at(-1)?.event.content as {
      a2ui_operations: Record<string, unknown>[];
    };
    const ops = content.a2ui_operations;
    expect(ops[0]).toMatchObject({
      createSurface: { surfaceId: "s1", catalogId: OWN_CATALOG.catalogId },
    });
    expect(JSON.stringify(ops)).toContain('"component":"Choices"');
    await waitForState(threadId, ["blocked"]);

    const answer = await postRun(base, "reviewer", {
      threadId,
      runId: newId(),
      messages: [],
      forwardedProps: {
        a2uiAction: {
          userAction: {
            name: "answer",
            surfaceId: "s1",
            sourceComponentId: "pick",
            context: {
              answers: [
                { id: "db", values: [], other: "Cockroach" },
                { id: "auth", values: ["none"] },
                { id: "deploy", values: ["k8s", "compose"] },
              ],
            },
          },
        },
      },
    });
    expect(answer.status).toBe(200);
    const run = await validated(await frames(answer), "answer run");
    expect(JSON.stringify(run)).toContain(
      "answered: ui-action answer db=other:Cockroach auth=none deploy=k8s,compose",
    );
    // the answer is in the log as the person's action, with its context
    const action = run.find((f) => f.event.activityType === "vymalo.action");
    expect(action?.event.content).toMatchObject({
      name: "answer",
      sourceComponentId: "pick",
      context: { answers: [{ id: "db" }, { id: "auth" }, { id: "deploy" }] },
    });
    await waitForState(threadId, ["done"]);
  });
});

describe("choices-v5 and choices-deck (mock only): a form of version 5, and its answer", () => {
  const componentOf = (body: { event: Record<string, unknown> }[]) => {
    const surfaces = body.filter((f) => f.event.activityType === "a2ui-surface");
    const content = surfaces.at(-1)?.event.content as {
      a2ui_operations: Record<string, unknown>[];
    };
    const update = content.a2ui_operations.find((o) => "updateComponents" in o) as {
      updateComponents: { components: Record<string, unknown>[] };
    };
    return update.updateComponents.components.find((c) => c.component === "Choices") as Record<
      string,
      unknown
    >;
  };
  const answerWith = async (threadId: string, context: Record<string, unknown>) => {
    const answer = await postRun(base, "reviewer", {
      threadId,
      runId: newId(),
      messages: [],
      forwardedProps: {
        a2uiAction: {
          userAction: { name: "answer", surfaceId: "s1", sourceComponentId: "pick", context },
        },
      },
    });
    expect(answer.status).toBe(200);
    return JSON.stringify(await validated(await frames(answer), "answer run"));
  };

  it("choices-v5 sends a form that is valid under the web's catalog, and echoes `text` and `note`", async () => {
    const { threadId, body } = await startThread("choices-v5 please", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    const choices = componentOf(body);
    expect(OWN_COMPILED.check("Choices", choices)).toBeUndefined();
    expect(choices).toMatchObject({
      title: "Before I write the migration",
      freeInput: { label: "Anything else I should know?" },
    });
    expect((choices.questions as { type?: string }[]).map((q) => q.type)).toEqual([
      undefined,
      "multiple",
      "text",
      "longText",
    ]);
    await waitForState(threadId, ["blocked"]);
    const run = await answerWith(threadId, {
      answers: [
        { id: "db", values: ["pg"] },
        { id: "envs", values: ["dev", "stage"] },
        { id: "name", values: [], text: "Quokka" },
        { id: "story", values: [] },
      ],
      note: "by Friday",
    });
    expect(run).toContain(
      "answered: ui-action answer db=pg envs=dev,stage name=text:Quokka story= note:by Friday",
    );
    await waitForState(threadId, ["done"]);
  });

  it("choices-deck shares two screenshots, then asks with a deck of them and a searchable list", async () => {
    const { threadId, body } = await startThread("choices-deck please", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    const choices = componentOf(body);
    expect(OWN_COMPILED.check("Choices", choices)).toBeUndefined();
    const [layout, login] = choices.questions as {
      type: string;
      options: { image?: { sha256: string } }[];
    }[];
    expect([layout?.type, login?.type]).toEqual(["images", "select"]);
    expect(login?.options).toHaveLength(12);
    // every picture of the deck is a file the thread keeps: an artifact came before the surface
    const kept = body
      .filter((f) => f.event.activityType === "vymalo.artifact")
      .map((f) => (f.event.content as { sha256?: string }).sha256);
    for (const option of layout?.options ?? []) expect(kept).toContain(option.image?.sha256);
    await waitForState(threadId, ["blocked"]);
    const run = await answerWith(threadId, {
      answers: [
        { id: "layout", values: ["matches"] },
        { id: "login", values: ["passkey", "github"] },
      ],
    });
    expect(run).toContain("answered: ui-action answer layout=matches login=passkey,github");
    await waitForState(threadId, ["done"]);
  });
});

describe("choices-v7 (mock only): the five kinds of version 7, and a receiver that checks again", () => {
  type Frame = { event: Record<string, unknown> };
  const questionsOf = (body: Frame[], surfaceId: string) => {
    const surfaces = body.filter((f) => f.event.activityType === "a2ui-surface");
    const content = surfaces
      .map((f) => f.event.content as { a2ui_operations: Record<string, unknown>[] })
      .find((c) => JSON.stringify(c.a2ui_operations[0]).includes(`"surfaceId":"${surfaceId}"`));
    const update = content?.a2ui_operations.find((o) => "updateComponents" in o) as {
      updateComponents: { components: Record<string, unknown>[] };
    };
    const choices = update.updateComponents.components.find((c) => c.component === "Choices");
    return {
      choices: choices as Record<string, unknown>,
      questions: (choices?.questions ?? []) as Record<string, unknown>[],
    };
  };
  const answerWith = async (threadId: string, surfaceId: string, answers: unknown[]) => {
    const answer = await postRun(base, "reviewer", {
      threadId,
      runId: newId(),
      messages: [],
      forwardedProps: {
        a2uiAction: {
          userAction: {
            name: "answer",
            surfaceId,
            sourceComponentId: "pick",
            context: { answers },
          },
        },
      },
    });
    // the orchestrator relays an answer and does not read it: even a bad one is accepted (200)
    expect(answer.status).toBe(200);
    return (await validated(await frames(answer), "answer run")) as Frame[];
  };
  const VALID = [
    { id: "ship", values: ["no"] },
    { id: "budget", values: ["250.5"] },
    { id: "nps", values: [] },
    { id: "when", values: ["2026-12-15"] },
    { id: "order", values: ["risk", "speed", "cost"] },
  ];

  it("asks one form of the five kinds, valid under the web's catalog and its rules", async () => {
    const { threadId, body } = await startThread("choices-v7 please", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    const { choices, questions } = questionsOf(body, "s1");
    expect(OWN_COMPILED.check("Choices", choices)).toBeUndefined();
    expect(questions.map((q) => q.type)).toEqual(["confirm", "number", "scale", "date", "rank"]);
    expect(questions[0]).toMatchObject({
      default: "no",
      yesLabel: "Delete it",
      noLabel: "Keep it",
    });
    expect(questions[1]).toMatchObject({
      minValue: "0",
      maxValue: "1000",
      step: "0.5",
      unit: "EUR",
    });
    await waitForState(threadId, ["blocked"]);
  });

  it("a valid answer ends the job, the rank in the person's order", async () => {
    const { threadId } = await startThread("choices-v7 please", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    await waitForState(threadId, ["blocked"]);
    const run = await answerWith(threadId, "s1", VALID);
    expect(JSON.stringify(run)).toContain(
      "answered: ui-action answer ship=no budget=250.5 nps= when=2026-12-15 order=risk,speed,cost",
    );
    await waitForState(threadId, ["done"]);
  });

  it("an answer that breaks a rule is not acted on: the agent names the question and the rule, and asks again", async () => {
    const { threadId } = await startThread("choices-v7 please", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    await waitForState(threadId, ["blocked"]);
    const bad = VALID.map((a) =>
      a.id === "budget"
        ? { id: "budget", values: ["1500"] }
        : a.id === "when"
          ? { id: "when", values: ["2026-11-30"] }
          : a,
    );
    const refused = await answerWith(threadId, "s1", bad);
    const text = JSON.stringify(refused);
    expect(text).toContain('The answer to \\"budget\\" was not used (above_max)');
    expect(text).toContain('The answer to \\"when\\" was not used (below_min)');
    expect(text).not.toContain("answered:");
    // the thread waits again, with a form of its own: nothing the person gave is lost
    const waiting = await waitForState(threadId, ["blocked"]);
    expect(waiting.state).toBe("blocked");
    const again = questionsOf(refused, "s2");
    expect(OWN_COMPILED.check("Choices", again.choices)).toBeUndefined();
    const byId = Object.fromEntries(again.questions.map((q) => [String(q.id), q]));
    expect(byId.ship).toMatchObject({ default: "no" });
    expect(byId.order).toMatchObject({ default: ["risk", "speed", "cost"] });
    expect(byId.budget?.default).toBeUndefined();
    expect(byId.when?.default).toBeUndefined();
    // and the second answer is judged the same way, then ends the job
    const fixed = await answerWith(
      threadId,
      "s2",
      bad.map((a) =>
        a.id === "budget"
          ? { id: "budget", values: ["999.5"] }
          : a.id === "when"
            ? { id: "when", values: ["2026-12-01"] }
            : a,
      ),
    );
    expect(JSON.stringify(fixed)).toContain(
      "answered: ui-action answer ship=no budget=999.5 nps= when=2026-12-01 order=risk,speed,cost",
    );
    await waitForState(threadId, ["done"]);
  });

  it("refuses a rank that is not every option once, an off-step number and a made-up day, and repairs none", async () => {
    const { threadId } = await startThread("choices-v7 please", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    await waitForState(threadId, ["blocked"]);
    const refused = await answerWith(
      threadId,
      "s1",
      VALID.map((a) =>
        a.id === "order"
          ? { id: "order", values: ["speed", "cost"] }
          : a.id === "budget"
            ? { id: "budget", values: ["250.25"] }
            : a.id === "when"
              ? { id: "when", values: ["2026-02-30"] }
              : a,
      ),
    );
    const text = JSON.stringify(refused);
    expect(text).toContain("was not used (off_step)");
    expect(text).toContain("was not used (grammar)");
    expect(text).toContain("was not used (not_a_permutation)");
    expect(text).not.toContain("answered:");
    await waitForState(threadId, ["blocked"]);
  });
});

describe("choices-v8, choices-v8-bad and plan (mock only): catalog version 8", () => {
  type F = { event: Record<string, unknown> };
  type Ops = Record<string, unknown>[];
  const snapshots = (body: F[]) =>
    body
      .filter((f) => f.event.activityType === "a2ui-surface")
      .map((f) => ({
        id: String(f.event.messageId),
        ops: (f.event.content as { a2ui_operations: Ops }).a2ui_operations,
      }));
  const componentsOf = (ops: Ops) =>
    (
      ops.filter((o) => "updateComponents" in o) as { updateComponents: { components: Ops } }[]
    ).flatMap((o) => o.updateComponents.components);
  const say = async (threadId: string, text: string) => {
    const res = await postRun(base, "reviewer", {
      threadId,
      runId: newId(),
      messages: [{ id: newId(), role: "user", content: text }],
    });
    expect(res.status).toBe(200);
    return (await validated(await frames(res), "run frames")) as F[];
  };

  it("choices-v8 asks two questions that show an image, a diagram, cards and a chart, all in the surface and all valid", async () => {
    const { threadId, body } = await startThread("choices-v8 please", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    const ops = snapshots(body).at(-1)?.ops ?? [];
    const components = componentsOf(ops);
    const byId = new Map(components.map((c) => [String(c.id), c]));
    for (const c of components) {
      expect(OWN_COMPILED.check(String(c.component), c), String(c.id)).toBeUndefined();
    }
    const choices = components.find((c) => c.component === "Choices") as {
      questions: { id: string; show: string[] }[];
    };
    expect(choices.questions.map((q) => q.show)).toEqual([
      ["shot", "flow"],
      ["choices", "runs"],
    ]);
    expect(choices.questions.flatMap((q) => q.show).map((id) => byId.get(id)?.component)).toEqual([
      "Image",
      "Mermaid",
      "Cards",
      "Chart",
    ]);
    await waitForState(threadId, ["blocked"]);
  });

  it("choices-v8-bad sends two surfaces the schema takes and the rules of version 8 refuse", async () => {
    const { body } = await startThread("choices-v8-bad please", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    const surfaces = snapshots(body);
    expect(surfaces).toHaveLength(2);
    for (const s of surfaces) {
      for (const c of componentsOf(s.ops)) {
        expect(OWN_COMPILED.check(String(c.component), c), String(c.id)).toBeUndefined();
      }
    }
  });

  it("plan sends the same surface five times over two runs: one id, one message id, a checklist that drops a step with a note", async () => {
    const { threadId, body } = await startThread("plan please", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    await waitForState(threadId, ["blocked"]);
    const first = snapshots(body);
    const second = snapshots(await say(threadId, "carry on"));
    const all = [...first, ...second];
    expect(first).toHaveLength(3);
    expect(second).toHaveLength(2);
    // the orchestrator names a surface's message by the event that made it: the same in every run
    expect(new Set(all.map((s) => s.id)).size).toBe(1);
    expect(JSON.stringify(all.at(-1)?.ops.at(0))).toContain('"surfaceId":"plan-run-1"');
    // each snapshot is the whole surface that is alive: every send is a create and an update, and a
    // create starts the surface over, so the dead copies before it are not replayed (docs/api/agui.md)
    expect(all.map((s) => s.ops.length)).toEqual([2, 2, 2, 2, 2]);
    const last = componentsOf(all.at(-1)?.ops ?? [])
      .filter((c) => c.component === "Checklist")
      .at(-1) as {
      items: { label: string; state: string; note?: string }[];
    };
    expect(OWN_COMPILED.check("Checklist", last)).toBeUndefined();
    expect(last.items.map((i) => i.state)).toEqual([
      "done",
      "done",
      "dropped",
      "doing",
      "todo",
      "todo",
    ]);
    expect(last.items[2]?.note).toBe("Out of scope: the CLI does not parse");
    await waitForState(threadId, ["done"]);
  });
});

describe("cards-mermaid (mock only): text, three cards and a graph in one answer", () => {
  const surfaceOf = (body: { event: Record<string, unknown> }[]) => {
    const surfaces = body.filter((f) => f.event.activityType === "a2ui-surface");
    const content = surfaces.at(-1)?.event.content as {
      a2ui_operations: Record<string, unknown>[];
    };
    return content.a2ui_operations;
  };
  const componentsOf = (ops: Record<string, unknown>[]) =>
    (
      ops.find((o) => "updateComponents" in o) as {
        updateComponents: { components: Record<string, unknown>[] };
      }
    ).updateComponents.components;

  it("sends one agent message and one surface of the web's catalog, with Cards and Mermaid, and finishes", async () => {
    const { threadId, body } = await startThread("cards-mermaid please", "reviewer", {
      forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
    });
    await validated(body, "cards-mermaid run");
    expect(body.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "success" },
    });
    const words = body.filter((f) => f.event.type === "TEXT_MESSAGE_CONTENT");
    expect(JSON.stringify(words)).toContain("I compared three ways to keep a login session");

    const ops = surfaceOf(body);
    expect(ops[0]).toMatchObject({
      createSurface: { surfaceId: "s1", catalogId: OWN_CATALOG.catalogId },
    });
    const components = componentsOf(ops);
    expect(components.map((c) => c.component)).toEqual(["Column", "Text", "Cards", "Mermaid"]);
    const cards = components.find((c) => c.component === "Cards") as {
      cards: Record<string, unknown>[];
    };
    expect(cards.cards).toHaveLength(3);
    expect(cards.cards[2]?.url).toBeUndefined();
    const graph = components.find((c) => c.component === "Mermaid") as { code: string };
    expect(graph.code.startsWith("flowchart TD")).toBe(true);
    await waitForState(threadId, ["done"]);
  });

  it("every component of every mock surface is a component of the catalog the web ships", async () => {
    const names = new Set(Object.keys(OWN_CATALOG.catalog.components));
    for (const word of [
      "cards-mermaid",
      "cards-bad",
      "cards-bad-url",
      "mermaid-bad",
      "mermaid-hostile",
    ]) {
      const { body } = await startThread(`${word} please`, "reviewer", {
        forwardedProps: { [UI_CATALOG_PROP]: OWN_CATALOG },
      });
      for (const c of componentsOf(surfaceOf(body))) {
        expect(names.has(c.component as string), `${word}: ${String(c.component)}`).toBe(true);
      }
    }
  });
});

describe("holds (mock only): a run that waits for the test, and cuts that touch one thread", () => {
  // a server of its own: the sender's refresh comes round every 40 ms here, not every second
  const held = createMockServer({ stepMs: 5, keepaliveMs: 50, refreshMs: 40 });
  let at = "";
  beforeAll(async () => {
    await new Promise<void>((r) => held.listen(0, "127.0.0.1", r));
    // nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
    at = `http://127.0.0.1:${(held.address() as AddressInfo).port}`;
  });
  afterAll(async () => {
    held.closeAllConnections();
    await new Promise<void>((r) => held.close(() => r()));
  });

  const sleep = (ms: number) => new Promise<"quiet">((r) => setTimeout(() => r("quiet"), ms));

  /** A response as one frame at a time: a frame, `quiet` when none came within `ms`, `end` when it is over. */
  function reader(res: Response, ms = 5000) {
    const stop = new AbortController();
    const gen = readSse(res.body as ReadableStream<Uint8Array>, stop.signal);
    let pending: Promise<IteratorResult<SseFrame>> | undefined;
    return {
      async next(within = ms): Promise<Frame | "quiet" | "end"> {
        pending ??= gen.next();
        const got = await Promise.race([
          pending.catch(() => ({ done: true }) as const),
          sleep(within),
        ]);
        if (got === "quiet") return got;
        pending = undefined;
        if (got.done || !("value" in got) || !got.value) return "end";
        return { event: JSON.parse(got.value.data) as Record<string, unknown> };
      },
      close: () => stop.abort(),
    };
  }

  const frameOf = async (r: ReturnType<typeof reader>, within?: number) => {
    const f = await r.next(within);
    if (f === "quiet" || f === "end") throw new Error(`no frame: the stream is ${f}`);
    return f;
  };

  /** The words of the live pieces of a reply, up to the frame that says `until`. */
  async function said(r: ReturnType<typeof reader>, until: string): Promise<string> {
    let text = "";
    while (!text.includes(until)) {
      const f = await frameOf(r);
      const live = (f.event.metadata as Record<string, unknown> | undefined)?.["vymalo.live"];
      if (f.event.type === "TEXT_MESSAGE_CONTENT" && live) text += String(f.event.delta);
    }
    return text;
  }

  const run = (text: string, threadId = newId()) =>
    postRun(at, "adam", {
      threadId,
      runId: "run-1",
      // not `m-1`: the mock numbers the agent's messages that way, and a log that has a message of that id has said the reply
      messages: [{ id: "user-1", role: "user", content: text }],
    }).then((res) => ({ threadId, res }));
  const release = (threadId: string) =>
    fetch(`${at}/__mock/release?thread=${threadId}`, { method: "POST" });

  it("stream-gate: five pieces and nothing more until released; a joiner is told the text so far; then the rest and the log's message", async () => {
    const { threadId, res } = await run("stream-gate write the plan");
    const writer = reader(res);
    const first = await said(writer, "fix the off-by-one in the loop");
    expect(first.startsWith("I'll start with the failing test")).toBe(true);
    // held: the sender says the text again from the start every 40 ms, and the open reply has it all
    expect(await writer.next(300)).toBe("quiet");

    // a page that opens now heard none of the pieces: the sender's refresh tells it the text so far
    const joiner = reader(await connect(at, threadId));
    expect(await said(joiner, "fix the off-by-one in the loop")).toBe(first);
    expect(await joiner.next(200)).toBe("quiet");

    expect((await release(threadId)).status).toBe(204);
    // goes on: the other three pieces, then the log's message (the rest of the words, final) and done
    const rest: Frame[] = [];
    for (;;) {
      const f = await frameOf(writer);
      rest.push(f);
      if (isTerminal(f)) break;
    }
    expect(rest.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "success" },
    });
    expect(rest.map((f) => String(f.event.delta ?? "")).join("")).toContain("when it is green.");
    // nothing waits any more
    expect((await release(threadId)).status).toBe(409);
    writer.close();
    joiner.close();
  });

  it("stream-abandon: held after the two pieces, and a release that comes the moment they are seen finds it held", async () => {
    const { threadId, res } = await run("stream-abandon what is the answer");
    const writer = reader(res);
    expect(await said(writer, "The answer is forty-")).toBe("The answer is forty-");
    // no wait: the hold is part of the step before it, so a test that saw the last piece can release
    expect((await release(threadId)).status).toBe(204);
    const rest: Frame[] = [];
    for (;;) {
      const f = await frameOf(writer);
      rest.push(f);
      if (isTerminal(f)) break;
    }
    const ends = rest.filter((f) => f.event.type === "TEXT_MESSAGE_END");
    expect(JSON.stringify(ends[0]?.event)).toContain('"abandoned":true');
    expect(JSON.stringify(rest)).toContain("it is forty-two.");
    expect(rest.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "success" },
    });
    writer.close();
  });

  it("a release for a thread that does not wait is a 409, and a thread that is not there is one too", async () => {
    const { threadId, res } = await run("stream-hold write the plan");
    const writer = reader(res);
    await said(writer, "then make the smallest change");
    // `stream-hold` waits for Stop, not for the test
    expect((await release(threadId)).status).toBe(409);
    expect((await release(newId())).status).toBe(409);
    expect((await release("")).status).toBe(409);
    expect((await fetch(`${at}/api/threads/${threadId}/cancel`, { method: "POST" })).status).toBe(
      200,
    );
    writer.close();
  });

  it("drop-streams with a thread cuts that thread's streams and no other's; without one, every stream", async () => {
    const a = await run("stream-hold write the plan");
    const b = await run("stream-hold write the plan");
    const ra = reader(a.res);
    const rb = reader(b.res);
    // the last piece before the hold: after it, nothing more comes on either stream until cancelled
    await said(ra, "fix the off-by-one in the loop");
    await said(rb, "fix the off-by-one in the loop");

    expect(
      (await fetch(`${at}/__mock/drop-streams?thread=${a.threadId}`, { method: "POST" })).status,
    ).toBe(204);
    // a's stream is cut; b's goes on (quiet: it is held)
    for (let f = await ra.next(); f !== "end"; f = await ra.next()) {
      expect(f, "a's stream ends").not.toBe("quiet");
    }
    expect(await rb.next(300)).toBe("quiet");

    expect((await fetch(`${at}/__mock/drop-streams`, { method: "POST" })).status).toBe(204);
    for (let f = await rb.next(); f !== "end"; f = await rb.next()) {
      expect(f, "b's stream ends").not.toBe("quiet");
    }
    for (const t of [a.threadId, b.threadId])
      await fetch(`${at}/api/threads/${t}/cancel`, { method: "POST" });
  });
});

describe("forking a thread (ADR 0029), as the mock does it", () => {
  type Branches = components["schemas"]["Branches"];
  type Exported = {
    events: { seq: number; kind: string; threadId?: string; data: Record<string, unknown> }[];
  };

  /** A thread of two finished jobs (`echo first`, `echo second`) and its log. */
  async function twoJobs(agent = "adam") {
    const { threadId } = await startThread("echo first", agent);
    await waitForState(threadId, ["done"]);
    const res = await postRun(base, agent, {
      threadId,
      runId: "run-2",
      messages: [
        { id: "m-1", role: "user", content: "echo first" },
        { id: "m-2", role: "user", content: "echo second" },
      ],
    });
    expect(res.status).toBe(200);
    await frames(res);
    await waitForState(threadId, ["done"]);
    return { threadId, log: await logOf(threadId) };
  }

  async function logOf(threadId: string): Promise<Exported["events"]> {
    const res = await fetch(`${base}/api/threads/${threadId}/export`);
    return ((await res.json()) as Exported).events;
  }
  /** An event without the thread it is in: a copy is the parent's event in the fork's log. */
  const bare = (log: Exported["events"]) =>
    log.map(({ threadId: _thread, ...event }) => event as unknown);
  const userSeqs = (log: Exported["events"]) =>
    log.filter((e) => e.kind === "user_message").map((e) => e.seq);

  const fork = (threadId: string, body: unknown) => post(`/api/threads/${threadId}/fork`, body);
  // a procedure's success is 200 whether the fork is new or a repeat (it was 201 and 200), and it names no `Location`:
  // the fork is the body
  const forkOk = async (threadId: string, body: unknown, status = 200): Promise<Thread> => {
    const res = await fork(threadId, body);
    expect(res.status).toBe(status);
    const made = (await expectDocumented("/api/threads/{threadId}/fork", "post", res)) as Thread;
    expect(made.id).toMatch(/^[0-9a-f-]{36}$/);
    return made;
  };
  const branchesOf = async (threadId: string): Promise<Branches> => {
    const res = await fetch(`${base}/api/threads/${threadId}/branches`);
    return (await expectDocumented("/api/threads/{threadId}/branches", "get", res)) as Branches;
  };
  const listIds = async (query = ""): Promise<string[]> => {
    const res = await fetch(`${base}/api/threads?limit=100${query}`);
    return ((await expectDocumented("/api/threads", "get", res)) as Thread[]).map((t) => t.id);
  };

  it("fork from here: a finished thread that holds the turns up to the cut and the marker", async () => {
    const { threadId, log } = await twoJobs();
    const [first, second] = userSeqs(log);
    const forked = await forkOk(threadId, { after: first });
    // the cut is the event before the second message
    const cut = (second ?? 0) - 1;
    expect(forked.forkedFrom).toEqual({ threadId, seq: cut, kind: "fork" });
    expect(forked.state).toBe("done");
    expect(forked.lastSeq).toBe(cut + 1);
    expect(forked.title).toBe("echo first");
    expect(forked.target).toEqual({ agentId: "adam" });
    // the parent is as it was
    const parent = await (await fetch(`${base}/api/threads/${threadId}`)).json();
    expect(parent.lastSeq).toBe(log.length);
    expect(parent.forkedFrom).toBeUndefined();

    // its log is the parent's events with the same seq, then the event that says what it is
    const copy = await logOf(forked.id);
    expect(bare(copy.slice(0, cut))).toEqual(bare(log.slice(0, cut)));
    expect(copy.at(-1)).toMatchObject({
      seq: cut + 1,
      kind: "thread_forked",
      data: { from: { threadId, seq: cut }, kind: "fork", title: "echo first" },
    });

    // a viewer reads the copy, then the marker run and the thread's origin
    const read = await validated(
      await frames(await connect(base, forked.id, { mode: "run" })),
      "fork frames",
    );
    const marker = read.find(
      (f) => f.event.type === "ACTIVITY_SNAPSHOT" && f.event.activityType === "vymalo.fork",
    );
    expect(marker?.event.messageId).toBe(`fork-${cut + 1}`);
    expect(marker?.event.content).toMatchObject({
      from: { threadId, seq: cut },
      kind: "fork",
      title: "echo first",
      target: { agentId: "adam" },
    });
    const last = read.at(-1)?.event;
    expect(last).toMatchObject({ type: "RUN_FINISHED", runId: `run-${cut + 1}` });
    const snapshots = read.filter((f) => f.event.type === "STATE_SNAPSHOT");
    expect(snapshots.at(-1)?.event).toMatchObject({
      snapshot: { thread: { state: "done", forkedFrom: { threadId, seq: cut, kind: "fork" } } },
    });
    // the parent's own frames, before the marker, do not say it
    expect(snapshots[0]?.event).not.toMatchObject({
      snapshot: { thread: { forkedFrom: expect.anything() } },
    });
  });

  it("the end of the log is the cut when no message follows; any event of the turn names it", async () => {
    const { threadId, log } = await twoJobs();
    const [first, second] = userSeqs(log);
    // an event in the middle of the second turn
    const forked = await forkOk(threadId, { after: (second ?? 0) + 1 });
    expect(forked.forkedFrom?.seq).toBe(log.length);
    // an event of the first turn: up to the second message
    const earlier = await forkOk(threadId, { after: (first ?? 0) + 1 });
    expect(earlier.forkedFrom?.seq).toBe((second ?? 0) - 1);
  });

  it("continues with another agent: the target is the fork's, and a message goes to that agent", async () => {
    const { threadId, log } = await twoJobs();
    const forked = await forkOk(threadId, {
      after: log.length,
      target: { agentId: "reviewer" },
    });
    expect(forked.target).toEqual({ agentId: "reviewer" });
    expect(forked.forkedFrom).toMatchObject({ threadId, kind: "fork" });
    const refused = await postRun(base, "adam", {
      threadId: forked.id,
      runId: "run-x",
      messages: [{ id: "m-x", role: "user", content: "echo hello" }],
    });
    expect(refused.status).toBe(409);
    await refused.arrayBuffer();
    const sent = await postRun(base, "reviewer", {
      threadId: forked.id,
      runId: "run-y",
      messages: [{ id: "m-y", role: "user", content: "echo hello" }],
    });
    expect(sent.status).toBe(200);
    await frames(sent);
    expect((await waitForState(forked.id, ["done"])).forkedFrom?.kind).toBe("fork");
    // the actor of the new turn is the new agent
    const turn = (await logOf(forked.id)).filter((e) => e.kind === "agent_status").at(-1);
    expect(turn).toBeDefined();
  });

  it("a repeat of a request with the same id answers the fork it made", async () => {
    const { threadId, log } = await twoJobs();
    const id = newId();
    const made = await forkOk(threadId, { after: log.length, id });
    expect(made.id).toBe(id);
    const again = await forkOk(threadId, { after: log.length, id }, 200);
    expect(again.id).toBe(id);
    expect((await logOf(id)).length).toBe(made.lastSeq);
    // the id of another thread is not a fork of this one
    const other = await startThread("echo");
    await waitForState(other.threadId, ["done"]);
    const clash = await fork(threadId, { after: log.length, id: other.threadId });
    expect(clash.status).toBe(409);
    await expectDocumented("/api/threads/{threadId}/fork", "post", clash);
  });

  it("refuses a turn that is going on with turn_open, and takes it once it has ended", async () => {
    const { threadId } = await startThread("slow task");
    await waitForState(threadId, ["working"]);
    const res = await fork(threadId, { after: 1 });
    expect(res.status).toBe(409);
    const problem = (await expectDocumented("/api/threads/{threadId}/fork", "post", res)) as {
      code?: string;
    };
    expect(problem.code).toBe("turn_open");
    expect((await post(`/api/threads/${threadId}/cancel`)).status).toBe(200);
    await waitForState(threadId, ["cancelled"]);
    const forked = await forkOk(threadId, { after: 1 });
    expect(forked.forkedFrom?.kind).toBe("fork");
  });

  it("a thread waiting for an answer forks as it is", async () => {
    const { threadId } = await startThread("ask which branch");
    await waitForState(threadId, ["blocked"]);
    const forked = await forkOk(threadId, { after: 1 });
    expect(forked.state).toBe("done");
    expect(forked.forkedFrom?.seq).toBe(forked.lastSeq - 1);
  });

  it("answers the documented problems", async () => {
    const { threadId, log } = await twoJobs();
    const [first] = userSeqs(log);
    const bad: [string, unknown, number][] = [
      ["neither after nor replace", {}, 400],
      ["both", { after: 1, replace: 1, text: "x" }, 400],
      ["text with after", { after: 1, text: "x" }, 400],
      ["messageId with after", { after: 1, messageId: "m" }, 400],
      ["replace without text", { replace: first }, 400],
      ["an empty text", { replace: first, text: "" }, 400],
      ["a seq that is not a number", { after: "1" }, 400],
      ["a seq of 0", { after: 0 }, 400],
      ["an unknown agent", { after: 1, target: { agentId: "nobody" } }, 400],
      [
        "a release of an agent without releases",
        { after: 1, target: { agentId: "reviewer", release: "x" } },
        400,
      ],
      ["an unknown release", { after: 1, target: { agentId: "adam", release: "nope" } }, 400],
      ["an id that is not a UUID", { after: 1, id: "x" }, 400],
      ["a seq past the log", { after: log.length + 1 }, 422],
      ["replace past the log", { replace: log.length + 1, text: "x" }, 422],
      ["replace of an agent's event", { replace: (first ?? 0) + 1, text: "x" }, 422],
    ];
    for (const [label, body, status] of bad) {
      const res = await fork(threadId, body);
      expect(res.status, label).toBe(status);
      await expectDocumented("/api/threads/{threadId}/fork", "post", res);
    }
    const missing = await fork(newId(), { after: 1 });
    expect(missing.status).toBe(404);
    await expectDocumented("/api/threads/{threadId}/fork", "post", missing);
    const notJson = await fetch(`${base}/api/threads/${threadId}/fork`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: "{",
    });
    expect(notJson.status).toBe(400);
    // nothing was written by any of them
    expect((await (await fetch(`${base}/api/threads/${threadId}`)).json()).lastSeq).toBe(
      log.length,
    );
  });

  it("an edit: the thread of the parent's turns before the message, the new message and its job", async () => {
    const { threadId, log } = await twoJobs();
    const [, second] = userSeqs(log);
    const edited = await forkOk(threadId, {
      replace: second,
      text: "echo changed",
      messageId: "m-edit",
    });
    expect(edited.forkedFrom).toEqual({ threadId, seq: (second ?? 0) - 1, kind: "edit" });
    expect(edited.state).toBe("queued");
    const done = await waitForState(edited.id, ["done"]);
    expect(done.target).toEqual({ agentId: "adam" });
    const copy = await logOf(edited.id);
    const cut = (second ?? 0) - 1;
    expect(bare(copy.slice(0, cut))).toEqual(bare(log.slice(0, cut)));
    expect(copy[cut]).toMatchObject({ kind: "thread_forked", data: { kind: "edit" } });
    expect(copy[cut + 1]).toMatchObject({
      seq: cut + 2,
      kind: "user_message",
      data: { text: "echo changed", messageId: "m-edit" },
    });
    expect(copy[cut + 2]).toMatchObject({ kind: "job_started", data: { job: 2 } });
    // the answer is the new message's
    expect(JSON.stringify(copy.slice(cut + 3))).toContain("echo: echo changed");

    // the list leaves an edit out unless asked: it is a branch of a conversation it shows
    expect(await listIds()).not.toContain(edited.id);
    expect(await listIds("&branches=include")).toContain(edited.id);
    expect(await listIds()).toContain(threadId);
    // "fork from here" is a conversation of its own, and is listed
    const own = await forkOk(threadId, { after: log.length });
    expect(await listIds()).toContain(own.id);

    // the viewer reads the copy, the marker and the new job, in order
    const read = await validated(
      await frames(await connect(base, edited.id, { mode: "run" })),
      "edit frames",
    );
    const kinds = read.map((f) =>
      f.event.type === "ACTIVITY_SNAPSHOT" ? String(f.event.activityType) : f.event.type,
    );
    expect(kinds.indexOf("vymalo.fork")).toBeGreaterThan(-1);
    expect(kinds.indexOf("vymalo.fork")).toBeLessThan(kinds.lastIndexOf("TEXT_MESSAGE_START"));
    expect(
      read.some((f) => f.event.type === "TEXT_MESSAGE_CONTENT" && f.event.delta === "echo changed"),
    ).toBe(true);
  });

  it("an edit of the first message copies nothing, and starts at job 2", async () => {
    const { threadId, log } = await twoJobs();
    const [first] = userSeqs(log);
    const edited = await forkOk(threadId, { replace: first, text: "echo other" });
    expect(edited.forkedFrom).toEqual({ threadId, seq: 0, kind: "edit" });
    await waitForState(edited.id, ["done"]);
    const copy = await logOf(edited.id);
    expect(copy[0]).toMatchObject({ seq: 1, kind: "thread_forked", data: { from: { seq: 0 } } });
    expect(copy[1]).toMatchObject({ kind: "user_message", data: { text: "echo other" } });
    expect(copy[2]).toMatchObject({ kind: "job_started", data: { job: 2 } });
  });

  it("branches: the messages that have other versions, the original first and then the edits", async () => {
    const { threadId, log } = await twoJobs();
    const [first, second] = userSeqs(log);
    // a thread nobody edited has no points
    expect(await branchesOf(threadId)).toEqual({ root: threadId, points: [] });

    const e1 = await forkOk(threadId, { replace: second, text: "echo one" });
    const e2 = await forkOk(threadId, { replace: second, text: "echo two" });
    await waitForState(e1.id, ["done"]);
    await waitForState(e2.id, ["done"]);
    const versions = (b: Branches, at: number) => b.points.find((p) => p.seq === at);
    const titleOf = async (id: string) =>
      (await (await fetch(`${base}/api/threads/${id}`)).json()).title;

    const original = await branchesOf(threadId);
    expect(original.root).toBe(threadId);
    expect(original.points).toHaveLength(1);
    expect(versions(original, second ?? 0)).toEqual({
      seq: second,
      index: 0,
      siblings: [
        { threadId, seq: second, title: await titleOf(threadId) },
        { threadId: e1.id, seq: (second ?? 0) + 1, title: await titleOf(e1.id) },
        { threadId: e2.id, seq: (second ?? 0) + 1, title: await titleOf(e2.id) },
      ],
    });
    const second1 = await branchesOf(e1.id);
    expect(second1.root).toBe(threadId);
    // this thread's own message is the edit, at its own seq; the first message is shared, so has no versions
    expect(second1.points.map((p) => [p.seq, p.index])).toEqual([[(second ?? 0) + 1, 1]]);
    expect((await branchesOf(e2.id)).points.map((p) => [p.seq, p.index])).toEqual([
      [(second ?? 0) + 1, 2],
    ]);

    // an edit of an edit is another version of the same message
    const e1log = await logOf(e1.id);
    const e3 = await forkOk(e1.id, {
      replace: userSeqs(e1log).at(-1),
      text: "echo three",
    });
    await waitForState(e3.id, ["done"]);
    const third = await branchesOf(e3.id);
    expect(third.root).toBe(threadId);
    const point = third.points.at(-1);
    expect(point?.siblings.map((s) => s.threadId)).toEqual([threadId, e1.id, e2.id, e3.id]);
    expect(point?.index).toBe(3);
    expect(point?.seq).toBe(second === undefined ? 0 : userSeqs(await logOf(e3.id)).at(-1));
    // and the original now lists four versions
    expect(versions(await branchesOf(threadId), second ?? 0)?.siblings).toHaveLength(4);

    // an edit of the first message is another version of that one, and a point of the first message
    const e4 = await forkOk(threadId, { replace: first, text: "echo zero" });
    await waitForState(e4.id, ["done"]);
    const zero = await branchesOf(e4.id);
    expect(zero.root).toBe(threadId);
    expect(zero.points.map((p) => p.seq)).toEqual([2]);
    expect((await branchesOf(threadId)).points.map((p) => p.seq)).toEqual([first, second]);

    // an edit's fork-from-here is its own conversation
    const own = await forkOk(e1.id, { after: (await logOf(e1.id)).length });
    expect(await branchesOf(own.id)).toEqual({ root: own.id, points: [] });
    const missing = await fetch(`${base}/api/threads/${newId()}/branches`);
    expect(missing.status).toBe(404);
    await expectDocumented("/api/threads/{threadId}/branches", "get", missing);
  });
});

describe("who the session is, and what its roles let it do (ADR 0033), as the mock does it", () => {
  type Me = components["schemas"]["Me"];
  type Problem = { title: string; status: number; detail?: string; code?: string };

  let sessions = 0;
  /** A session of its own (the cookie the web carries) that is `me`: the hook, then the headers. */
  async function as(me: "user" | "admin" | "read-only" | "limited" | "no-access") {
    const session = `roles-${++sessions}`;
    expect((await post(`/__mock/config?me=${me}&session=${session}`)).status).toBe(204);
    return { Cookie: `mock-registry=${session}` };
  }
  const get = (p: string, headers: Record<string, string>) => fetch(base + p, { headers });
  const send = (method: string, p: string, headers: Record<string, string>, body?: unknown) =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": "application/json", ...headers },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
  /** A thread of `headers`' session, run to its end, and who owns it. */
  async function threadOf(headers: Record<string, string>, text = "echo roles", agent = "adam") {
    const threadId = newId();
    const res = await fetch(`${base}/agui/agents/${agent}`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "text/event-stream", ...headers },
      body: JSON.stringify({
        state: {},
        tools: [],
        context: [],
        forwardedProps: {},
        threadId,
        runId: "run-1",
        messages: [{ id: "m-1", role: "user", content: text }],
      }),
    });
    expect(res.status).toBe(200);
    await frames(res);
    return threadId;
  }
  const problemOf = async (
    template: string,
    method: string,
    res: Response,
    status: number,
    code?: string,
  ): Promise<Problem> => {
    expect(res.status).toBe(refusalStatus(template, method, status));
    const body = (await expectDocumented(template, method, res)) as Problem;
    expect(body.code).toBe(code);
    return body;
  };

  it("getMe: the default session is the person every session was before roles", async () => {
    const res = await fetch(`${base}/api/me`);
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    const me = (await expectDocumented("/api/me", "get", res)) as Me;
    expect(me).toMatchObject({ user: "dev@example.com", roles: ["user"] });
    expect(me.permissions).toContainEqual({ permission: "thread.write", scope: "own" });
    expect(me.agents).toEqual({ read: ["*"], invoke: ["*"] });
  });

  it("getMe: each profile of the hook says what its roles grant, and the scope only where there is one", async () => {
    const seen: Record<string, Me> = {};
    for (const name of ["user", "admin", "read-only", "no-access"] as const) {
      const res = await get("/api/me", await as(name));
      seen[name] = (await expectDocumented("/api/me", "get", res)) as Me;
    }
    const scopes = (me: Me) =>
      Object.fromEntries(me.permissions.map((p) => [p.permission, p.scope ?? null]));
    // an administrator holds `admin` and reaches the threads a user reaches: their own (ADR 0039)
    expect(scopes(seen.admin as Me)).toMatchObject({
      admin: null,
      "thread.read": "own",
      "thread.write": "own",
      "artifact.read": "own",
      "agent.invoke": null,
    });
    // a read-only role: no write, and no agent it may invoke
    expect(scopes(seen["read-only"] as Me)).not.toHaveProperty("thread.write");
    expect(seen["read-only"]?.agents).toEqual({ read: ["*"], invoke: [] });
    // nothing granted: empty, and still a 200
    expect(seen["no-access"]).toMatchObject({ roles: [], permissions: [] });
    expect(new Set(Object.values(seen).map((m) => m.user)).size).toBe(4);
  });

  it("the hook refuses a profile it does not have, and the default is back after a reset", async () => {
    expect((await post("/__mock/config?me=root&session=roles-bad")).status).toBe(400);
    const cookie = await as("admin");
    expect(((await (await get("/api/me", cookie)).json()) as Me).user).toBe("admin@example.com");
    expect((await post("/__mock/reset")).status).toBe(204);
    expect(((await (await get("/api/me", cookie)).json()) as Me).user).toBe("dev@example.com");
  });

  it("no access: every route but getMe is a 403 no_access, and getMe still says who", async () => {
    const nobody = await as("no-access");
    const id = await threadOf({});
    const refused: [string, string, string][] = [
      ["/api/agents", "get", "/api/agents"],
      ["/api/registry", "get", "/api/registry"],
      ["/api/config", "get", "/api/config"],
      ["/api/threads", "get", "/api/threads"],
      ["/api/threads/{threadId}", "get", `/api/threads/${id}`],
      ["/agui/threads/{threadId}/connect", "get", `/agui/threads/${id}/connect`],
    ];
    for (const [template, method, p] of refused) {
      const body = await problemOf(template, method, await get(p, nobody), 403, "no_access");
      expect(body.detail).toBe("your roles do not grant access to this API");
    }
    const run = await fetch(`${base}/agui/agents/adam`, {
      method: "POST",
      headers: { "Content-Type": "application/json", ...nobody },
      body: JSON.stringify({
        threadId: newId(),
        runId: "r",
        messages: [{ id: "m", role: "user", content: "echo" }],
      }),
    });
    await problemOf("/agui/agents/{agentId}", "post", run, 403, "no_access");
    const me = (await (await get("/api/me", nobody)).json()) as Me;
    expect(me.user).toBe("nobody@example.com");
  });

  it("a thread is its maker's: the owner is the session's person, and the list and the thread are theirs alone", async () => {
    const admin = await as("admin");
    const mine = await threadOf({}, "echo mine");
    const theirs = await threadOf(admin, "echo theirs");
    const owned = async (id: string, headers: Record<string, string> = {}) =>
      ((await (await get(`/api/threads/${id}`, headers)).json()) as Thread).owner;
    expect(await owned(mine)).toBe("dev@example.com");
    expect(await owned(theirs, admin)).toBe("admin@example.com");

    const listed = async (headers: Record<string, string>, query = "") =>
      (await expectDocumented(
        "/api/threads",
        "get",
        await get(`/api/threads?limit=100${query}`, headers),
      )) as Thread[];
    const own = await listed({});
    expect(own.map((t) => t.id)).toContain(mine);
    expect(own.map((t) => t.id)).not.toContain(theirs);
    expect(own.every((t) => t.owner === "dev@example.com")).toBe(true);
    // an administrator's plain list is their own too
    expect((await listed(admin)).map((t) => t.id)).toEqual([theirs]);

    // another's thread does not exist for someone who may not read it
    const hidden = await get(`/api/threads/${theirs}`, {});
    await problemOf("/api/threads/{threadId}", "get", hidden, 404);
    await problemOf(
      "/agui/threads/{threadId}/connect",
      "get",
      await get(`/agui/threads/${theirs}/connect`, {}),
      404,
    );
    await problemOf(
      "/api/threads/{threadId}/export",
      "get",
      await get(`/api/threads/${theirs}/export`, {}),
      404,
    );
  });

  it("listThreads with owner: a 400 for everyone, the caller's own address and `*` included (ADR 0039)", async () => {
    const admin = await as("admin");
    await threadOf({}, "echo a");
    await threadOf(admin, "echo b");
    const viewer = await as("read-only");
    for (const headers of [admin, viewer, {}]) {
      // `listThreads` has no `owner` argument (ADR 0039): a procedure's arguments are the ones it names, so a call that
      // sends one is read as if it did not (it was a 400), and the list is the caller's own whatever it says
      for (const owner of ["*", "admin@example.com", "dev@example.com", "", " "]) {
        const res = await get(`/api/threads?limit=100&owner=${encodeURIComponent(owner)}`, headers);
        const body = (await expectDocumented("/api/threads", "get", res)) as Thread[];
        if (headers === admin)
          expect(body.every((x) => x.owner === "admin@example.com")).toBe(true);
      }
    }
    // and without it, each person's list is their own
    const own = (await (await get("/api/threads?limit=100", admin)).json()) as Thread[];
    expect(own.every((t) => t.owner === "admin@example.com")).toBe(true);
  });

  it("getMyUsage: the caller's own month, validated against MyUsage, never cached, no role needed (ADR 0065)", async () => {
    // nothing set: an empty, complete month of the month asked (the current UTC one by default)
    const own = await as("user");
    const res = await get("/api/me/usage?month=2026-10", own);
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    const empty = (await expectDocumented("/api/me/usage", "get", res)) as {
      month: string;
      total: { amount: string; complete: boolean };
    };
    expect(empty.month).toBe("2026-10");
    expect(empty.total).toMatchObject({ amount: "0.000000", complete: true });
    const now = (await (await get("/api/me/usage", own)).json()) as { month: string };
    expect(now.month).toBe(new Date().toISOString().slice(0, 7));

    // what a test sets: a month of its own and `*` for the others, the answer carrying the month asked
    const priced = {
      month: "2026-09",
      currency: "EUR",
      prices: "sha256:0123456789abcdef",
      tasks: 1,
      models: [
        {
          model: "glm-5.3",
          inputTokens: 10,
          outputTokens: 5,
          totalTokens: 15,
          price: null,
        },
      ],
      sandbox: [],
      unmeasured: [{ environment: "local", tasks: 1 }],
      clients: [{ client: "web", tasks: 1, inputTokens: 10, outputTokens: 5, totalTokens: 15 }],
      total: {
        amount: "0.000000",
        currency: "EUR",
        complete: false,
        unpriced: { models: [{ model: "glm-5.3" }], sandbox: 0, unmeasured: 1 },
      },
    };
    expect((await send("POST", "/__mock/my-usage", own, { "2026-09": priced })).status).toBe(204);
    const set = await get("/api/me/usage?month=2026-09", own);
    expect(await expectDocumented("/api/me/usage", "get", set)).toEqual(priced);
    const other = await get("/api/me/usage?month=2026-08", own);
    expect(((await other.json()) as { tasks: number }).tasks).toBe(0);
    expect(
      (await send("POST", "/__mock/my-usage", own, { "*": { ...priced, month: "x" } })).status,
    ).toBe(204);
    const any = (await (await get("/api/me/usage?month=2025-02", own)).json()) as {
      month: string;
      models: unknown[];
    };
    expect(any.month).toBe("2025-02");
    expect(any.models).toHaveLength(1);
    expect((await send("POST", "/__mock/my-usage", own, { "2026-9": priced })).status).toBe(400);

    // a person whose roles are read-only, and another session, read their own: no permission gates it
    const reader = await as("read-only");
    expect((await get("/api/me/usage?month=2026-09", reader)).status).toBe(200);
    expect(
      ((await (await get("/api/me/usage?month=2026-09", reader)).json()) as { tasks: number })
        .tasks,
    ).toBe(0);
    // and so does a person whose roles grant nothing: the one route, with `GET /api/me`, that answers them
    expect((await get("/api/me/usage", await as("no-access"))).status).toBe(200);

    // `getMyUsage` has no `owner`: another key is not an argument of the procedure, and is read as if it were not there (it
    // was a 400), so it asks for the caller's own month, the only one there is
    for (const query of [
      "owner=someone@example.com",
      "month=2026-10&owner=dev@example.com",
      "user=x",
    ]) {
      const res = await get(`/api/me/usage?${query}`, own);
      expect(res.status, query).toBe(200);
    }
    // a bad month is a 400 (a problem)
    for (const query of ["month=2026-13", "month=2026-1", "month="]) {
      const bad = await problemOf(
        "/api/me/usage",
        "get",
        await get(`/api/me/usage?${query}`, own),
        400,
      );
      expect(bad.status, query).toBe(400);
    }
  });

  it("getMyUsageBreakdown: the caller's own month cut one way, validated against MyUsageBreakdown, never cached, no role needed", async () => {
    const own = await as("user");
    // nothing set: no group, of the month and the cut asked
    const res = await get("/api/me/usage/breakdown?month=2026-10&by=kind", own);
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    expect(await expectDocumented("/api/me/usage/breakdown", "get", res)).toEqual({
      month: "2026-10",
      by: "kind",
      groups: [],
      more: false,
    });
    const now = (await (await get("/api/me/usage/breakdown?by=day", own)).json()) as {
      month: string;
    };
    expect(now.month).toBe(new Date().toISOString().slice(0, 7));

    // what a test sets: the answer of a cut, carrying the month asked and cut to the limit
    const group = (id: string, title?: string) => ({
      conversation: { id, ...(title ? { title } : {}) },
      tasks: 1,
      inputTokens: 10,
      outputTokens: 5,
      totalTokens: 15,
      sandboxCommands: 0,
      sandboxMilliseconds: 0,
      unmeasuredTasks: 0,
    });
    const set = {
      month: "x",
      by: "conversation",
      groups: [group("a", "First"), group("b")],
      more: false,
    };
    expect(
      (await send("POST", "/__mock/my-usage-breakdown", own, { conversation: set })).status,
    ).toBe(204);
    const all = await get("/api/me/usage/breakdown?month=2026-09&by=conversation", own);
    expect(await expectDocumented("/api/me/usage/breakdown", "get", all)).toEqual({
      ...set,
      month: "2026-09",
    });
    const one = (await (
      await get("/api/me/usage/breakdown?month=2026-09&by=conversation&limit=1", own)
    ).json()) as { groups: unknown[]; more: boolean };
    expect(one.groups).toHaveLength(1);
    expect(one.more).toBe(true);
    expect((await send("POST", "/__mock/my-usage-breakdown", own, { year: set })).status).toBe(400);

    // no permission gates it
    expect((await get("/api/me/usage/breakdown?by=day", await as("no-access"))).status).toBe(200);
    // there is no `owner`: another key is not an argument of the procedure, and is read as if it were not there
    expect(
      (await get("/api/me/usage/breakdown?by=day&owner=someone@example.com", own)).status,
    ).toBe(200);
    // a missing or unknown cut, a bad month and a bad limit are a 400 (a problem)
    for (const query of [
      "",
      "by=year",
      "by=day&month=2026-13",
      "by=day&limit=0",
      "by=day&limit=201",
      "by=day&limit=many",
    ]) {
      const bad = await problemOf(
        "/api/me/usage/breakdown",
        "get",
        await get(`/api/me/usage/breakdown?${query}`, own),
        400,
      );
      expect(bad.status, query).toBe(400);
    }
  });

  it("an administrator does not read another's thread, nor change it: 404 on every read, rename, cancel, fork and run", async () => {
    const admin = await as("admin");
    const theirs = await threadOf({}, "echo theirs");
    const reads: [string, string][] = [
      ["/api/threads/{threadId}", `/api/threads/${theirs}`],
      ["/api/threads/{threadId}/export", `/api/threads/${theirs}/export`],
      ["/api/threads/{threadId}/branches", `/api/threads/${theirs}/branches`],
      ["/agui/threads/{threadId}/connect", `/agui/threads/${theirs}/connect?mode=run`],
    ];
    for (const [template, path] of reads) {
      await problemOf(template, "get", await get(path, admin), 404);
    }
    const refused: [string, string, Response][] = [
      [
        "/api/threads/{threadId}",
        "patch",
        await send("PATCH", `/api/threads/${theirs}`, admin, { title: "mine now" }),
      ],
      [
        "/api/threads/{threadId}/cancel",
        "post",
        await send("POST", `/api/threads/${theirs}/cancel`, admin),
      ],
      [
        "/api/threads/{threadId}/fork",
        "post",
        await send("POST", `/api/threads/${theirs}/fork`, admin, { after: 1 }),
      ],
      [
        "/agui/agents/{agentId}",
        "post",
        await send("POST", "/agui/agents/adam", admin, {
          threadId: theirs,
          runId: "run-x",
          messages: [{ id: "m-x", role: "user", content: "echo more" }],
        }),
      ],
    ];
    for (const [template, method, res] of refused) {
      await problemOf(template, method, res, 404);
    }
    // nothing was written: the title is the maker's
    expect(((await (await get(`/api/threads/${theirs}`, {})).json()) as Thread).title).not.toBe(
      "mine now",
    );
    // and the administrator's own thread is theirs to change
    const own = await threadOf(admin, "echo own");
    const renamed = await send("PATCH", `/api/threads/${own}`, admin, { title: "renamed" });
    expect(renamed.status).toBe(200);
    expect(((await renamed.json()) as Thread).owner).toBe("admin@example.com");
  });

  it("a role without thread.write or agent.invoke is a 403 forbidden for what it asks, thread or not", async () => {
    const viewer = await as("read-only");
    const id = await threadOf({}, "echo viewed");
    // the viewer reads their own threads: hand the thread over, as a test can
    expect((await post(`/__mock/owner?thread=${id}&owner=viewer@example.com`)).status).toBe(204);
    const read = await get(`/api/threads/${id}`, viewer);
    expect(((await expectDocumented("/api/threads/{threadId}", "get", read)) as Thread).owner).toBe(
      "viewer@example.com",
    );
    expect((await get("/api/agents", viewer)).status).toBe(200);

    const refused: [string, string, Response][] = [
      [
        "/api/threads/{threadId}",
        "patch",
        await send("PATCH", `/api/threads/${id}`, viewer, { title: "x" }),
      ],
      [
        "/api/threads/{threadId}/cancel",
        "post",
        await send("POST", `/api/threads/${id}/cancel`, viewer),
      ],
      [
        "/api/threads/{threadId}/fork",
        "post",
        await send("POST", `/api/threads/${id}/fork`, viewer, { after: 1 }),
      ],
    ];
    for (const [template, method, res] of refused) {
      const body = await problemOf(template, method, res, 403, "forbidden");
      expect(body.detail).toBe("your roles do not grant thread.write");
    }
    // the same answer for a thread that is not there: it says nothing of what exists
    const nothing = await send("PATCH", `/api/threads/${newId()}`, viewer, { title: "x" });
    await problemOf("/api/threads/{threadId}", "patch", nothing, 403, "forbidden");
    // a run is refused for the write, a person who may write for the agent
    const run = await send("POST", "/agui/agents/adam", viewer, {
      threadId: newId(),
      runId: "run-x",
      messages: [{ id: "m-x", role: "user", content: "echo" }],
    });
    await problemOf("/agui/agents/{agentId}", "post", run, 403, "forbidden");
  });

  it("an agent the roles do not name is a 403 for a run and a fork's target, though they read it and own the thread", async () => {
    const limited = await as("limited");
    expect(((await (await get("/api/me", limited)).json()) as Me).agents).toEqual({
      read: ["*"],
      invoke: ["reviewer"],
    });
    // they read all three agents, and invoke the reviewer
    expect(await (await get("/api/agents", limited)).json()).toHaveLength(3);
    expect((await get("/agui/agents/adam/capabilities", limited)).status).toBe(200);

    const run = (agent: string, threadId: string) =>
      send("POST", `/agui/agents/${agent}`, limited, {
        threadId,
        runId: "run-x",
        messages: [{ id: `m-${threadId}`, role: "user", content: "echo more" }],
      });
    // the reviewer is theirs to start; the coder is a 403 that names the permission and the agent
    const reviewed = await threadOf(limited, "echo review", "reviewer");
    const refusedRun = await run("adam", newId());
    const body = await problemOf("/agui/agents/{agentId}", "post", refusedRun, 403, "forbidden");
    expect(body.detail).toBe("your roles do not grant agent.invoke for the agent adam");

    // a thread of the coder's that is theirs: they read it, and rename it (thread.write is theirs),
    // but writing to it starts the coder, and so does forking it
    const coders = await threadOf({}, "echo coder");
    expect((await post(`/__mock/owner?thread=${coders}&owner=limited@example.com`)).status).toBe(
      204,
    );
    expect((await get(`/api/threads/${coders}`, limited)).status).toBe(200);
    expect((await send("PATCH", `/api/threads/${coders}`, limited, { title: "mine" })).status).toBe(
      200,
    );
    await problemOf("/agui/agents/{agentId}", "post", await run("adam", coders), 403, "forbidden");
    const fork = await send("POST", `/api/threads/${coders}/fork`, limited, { after: 1 });
    await problemOf("/api/threads/{threadId}/fork", "post", fork, 403, "forbidden");
    const toReviewer = await send("POST", `/api/threads/${coders}/fork`, limited, {
      after: 1,
      target: { agentId: "reviewer" },
    });
    expect(toReviewer.status).toBe(200);
    await toReviewer.text();
    // and the reviewer's thread goes on
    for (let i = 0; i < 200; i++) {
      const state = ((await (await get(`/api/threads/${reviewed}`, limited)).json()) as Thread)
        .state;
      if (state === "done") break;
      await new Promise((r) => setTimeout(r, 10));
    }
    expect((await run("reviewer", reviewed)).status).toBe(200);
  });
});

describe("a message sent while the agent works (ADR 0036)", () => {
  const release = (id: string) => post(`/__mock/release?thread=${id}`);
  const lastSeq = async (id: string) =>
    ((await (await fetch(`${base}/api/threads/${id}`)).json()) as Thread).lastSeq;
  const untilSeq = async (id: string, n: number) => {
    for (let i = 0; i < 400 && (await lastSeq(id)) < n; i++)
      await new Promise((r) => setTimeout(r, 10));
  };
  /** A thread whose agent is held at a step, the response of its first run still open. */
  async function working(text: string) {
    const threadId = newId();
    const first = await postRun(base, "reviewer", {
      threadId,
      runId: "run-1",
      messages: [{ id: "m-1", role: "user", content: text }],
    });
    expect(first.status).toBe(200);
    await waitForState(threadId, ["working"]);
    return { threadId, first };
  }
  const messagesOf = (threadId: string, text: string, run = "run-2") => ({
    threadId,
    runId: run,
    messages: [{ id: "m-2", role: "user" as const, content: text }],
  });

  it("serves a steer as a run of its own, and ends the run that was open at the message", async () => {
    const { threadId, first } = await working("gate hold");
    const second = await postRun(base, "reviewer", {
      ...messagesOf(threadId, "echo hurry"),
      forwardedProps: { "vymalo.send": "steer" },
    });
    await expectDocumented("/agui/agents/{agentId}", "post", second);
    const open = await validated(await frames(first), "first response");
    expect(open.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      runId: "run-1",
      outcome: { type: "success" },
    });
    expect(
      open.some(
        (f) =>
          f.event.type === "SUBAGENT_FINISHED" &&
          (f.event.outcome as { type?: string } | undefined)?.type === "suspended",
      ),
    ).toBe(true);
    await release(threadId);
    const mine = await validated(await frames(second), "second response");
    expect(mine[0]?.event).toMatchObject({ type: "RUN_STARTED", runId: "run-2" });
    expect(types(mine).filter((t) => t === "TEXT_MESSAGE_START")).toEqual([]);
    // the message reaches the agent after its turn: job 2, in a run of its own
    expect(mine.at(-1)?.event).toMatchObject({ type: "RUN_FINISHED", runId: "run-2" });
    await untilSeq(threadId, 11);
    const all = await frames(await connect(base, threadId, { mode: "run" }));
    const sent = all.find(
      (f) => f.event.type === "TEXT_MESSAGE_START" && f.event.messageId === "m-2",
    );
    expect(sent?.event.metadata).toMatchObject({ "vymalo.delivery": "steer" });
  });

  it("serves an interrupt in the run of the message: the cancelled task, then the next job", async () => {
    const { threadId, first } = await working("slow work");
    const second = await postRun(base, "reviewer", {
      ...messagesOf(threadId, "echo do X instead"),
      forwardedProps: { "vymalo.send": "interrupt" },
    });
    const open = await frames(first);
    expect(open.at(-1)?.event).toMatchObject({ type: "RUN_FINISHED", runId: "run-1" });
    const mine = await validated(await frames(second), "second response");
    expect(mine[0]?.event).toMatchObject({ type: "RUN_STARTED", runId: "run-2" });
    expect(mine.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      runId: "run-2",
      outcome: { type: "success" },
    });
    const statuses = mine
      .filter((f) => f.event.activityType === "vymalo.status")
      .map((f) => (f.event.content as { status: string }).status);
    expect(statuses).toEqual(["canceled", "working", "completed"]);
    expect(
      mine.some(
        (f) => (f.event.snapshot as { thread?: { state?: string } })?.thread?.state === "cancelled",
      ),
    ).toBe(false);
  });

  it("is a 409 without the member, and a 400 with another value, before anything is written", async () => {
    const { threadId, first } = await working("gate hold");
    const plain = await postRun(base, "reviewer", messagesOf(threadId, "hurry"));
    expect(plain.status).toBe(409);
    const body = (await expectDocumented("/agui/agents/{agentId}", "post", plain)) as {
      detail: string;
    };
    expect(body.detail).toContain("vymalo.send");
    for (const bad of ["stop", true, ["steer"]]) {
      const res = await postRun(base, "reviewer", {
        ...messagesOf(threadId, "hurry"),
        forwardedProps: { "vymalo.send": bad },
      });
      expect(res.status).toBe(refusalStatus("/agui/agents/{agentId}", "post", 400));
      await expectDocumented("/agui/agents/{agentId}", "post", res);
    }
    expect(await lastSeq(threadId)).toBe(2);
    await release(threadId);
    await frames(first);
  });
});

describe("MCP servers attached to a thread (ADR 0024), as the mock does it", () => {
  type ToolServer = components["schemas"]["ToolServer"];
  type ThreadTools = components["schemas"]["ThreadTools"];
  type Problem = { title: string; status: number; detail?: string; code?: string };
  type Exported = {
    thread: Thread;
    events: { seq: number; kind: string; actor: { type: string; name: string }; data: unknown }[];
  };

  let sessions = 0;
  /** A session of its own, as the web carries it (a cookie): `me`, and the deployment's servers. */
  async function session(opts: { me?: string; servers?: ToolServer[] } = {}) {
    const name = `tools-${++sessions}`;
    if (opts.me)
      expect((await post(`/__mock/config?me=${opts.me}&session=${name}`)).status).toBe(204);
    if (opts.servers) {
      expect((await post(`/__mock/tool-servers?session=${name}`, opts.servers)).status).toBe(204);
    }
    return { Cookie: `mock-registry=${name}` };
  }
  const send = (method: string, p: string, headers: Record<string, string>, body?: unknown) =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": "application/json", ...headers },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
  const put = (threadId: string, headers: Record<string, string>, body: unknown) =>
    send("PUT", `/api/threads/${threadId}/tools`, headers, body);

  /** A thread of `headers`' session, run to its end; `tools` ride the run that creates it. */
  async function threadOf(
    headers: Record<string, string>,
    opts: { agent?: string; tools?: unknown; text?: string } = {},
  ) {
    const threadId = newId();
    const res = await fetch(`${base}/agui/agents/${opts.agent ?? "adam"}`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "text/event-stream", ...headers },
      body: JSON.stringify({
        state: {},
        tools: [],
        context: [],
        forwardedProps: opts.tools === undefined ? {} : { "vymalo.tools": opts.tools },
        threadId,
        runId: "run-1",
        messages: [{ id: "m-1", role: "user", content: opts.text ?? "echo tools" }],
      }),
    });
    return { threadId, res };
  }
  async function finished(
    headers: Record<string, string>,
    opts: Parameters<typeof threadOf>[1] = {},
  ) {
    const { threadId, res } = await threadOf(headers, opts);
    expect(res.status).toBe(200);
    await frames(res);
    for (let i = 0; i < 200; i++) {
      const t = (await (
        await fetch(`${base}/api/threads/${threadId}`, { headers })
      ).json()) as Thread;
      if (t.state === "done") break;
      await new Promise((r) => setTimeout(r, 10));
    }
    return threadId;
  }
  const exported = async (threadId: string, headers: Record<string, string> = {}) =>
    (await (await fetch(`${base}/api/threads/${threadId}/export`, { headers })).json()) as Exported;
  const toolEvents = (log: Exported["events"]) =>
    log.filter((e) => e.kind === "tools_attached" || e.kind === "tools_detached");
  const problemOf = async (
    template: string,
    method: string,
    res: Response,
    status: number,
    code?: string,
  ): Promise<Problem> => {
    expect(res.status).toBe(refusalStatus(template, method, status));
    const body = (await expectDocumented(template, method, res)) as Problem;
    expect(body.code).toBe(code);
    return body;
  };

  it("listToolServers: the deployment's servers in its order, icons as data: URIs, no URL or credential, never cached", async () => {
    const res = await fetch(`${base}/api/tool-servers`);
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    const list = (await expectDocumented("/api/tool-servers", "get", res)) as ToolServer[];
    expect(list.map((s) => s.id)).toEqual(["websearch", "github", "docs"]);
    expect(list[0]?.icon).toMatch(/^data:image\/svg\+xml;base64,/);
    expect(list[1]?.icon).toBeUndefined();
    expect(list[1]?.agents).toEqual(["adam"]);
    expect(list[2]?.icon).toMatch(/^data:image\/png;base64,/);
    for (const s of list) {
      expect(
        Object.keys(s).every((k) => ["id", "name", "description", "icon", "agents"].includes(k)),
      ).toBe(true);
    }
    // a test sets the list of its own session; the others keep theirs
    const own = await session({ servers: [{ id: "only", name: "Only one" }] });
    const mine = await fetch(`${base}/api/tool-servers`, { headers: own });
    expect(((await mine.json()) as ToolServer[]).map((s) => s.id)).toEqual(["only"]);
    expect(((await (await fetch(`${base}/api/tool-servers`)).json()) as ToolServer[]).length).toBe(
      3,
    );
    // an empty list is a deployment with nothing to attach
    const none = await session({ servers: [] });
    const empty = await fetch(`${base}/api/tool-servers`, { headers: none });
    expect(await expectDocumented("/api/tool-servers", "get", empty)).toEqual([]);
  });

  it("listToolServers takes thread.write: a role without it is 403 forbidden, one that grants nothing no_access", async () => {
    const viewer = await session({ me: "read-only" });
    const body = await problemOf(
      "/api/tool-servers",
      "get",
      await fetch(`${base}/api/tool-servers`, { headers: viewer }),
      403,
      "forbidden",
    );
    expect(body.detail).toBe("your roles do not grant thread.write");
    const nobody = await session({ me: "no-access" });
    await problemOf(
      "/api/tool-servers",
      "get",
      await fetch(`${base}/api/tool-servers`, { headers: nobody }),
      403,
      "no_access",
    );
  });

  it("putThreadTools: the whole set, sorted, in any state; one tools_attached and one tools_detached for what differs, the same set nothing", async () => {
    const threadId = await finished({});
    const before = (await exported(threadId)).events.length;

    const attach = await put(threadId, {}, { servers: ["docs", "websearch", "docs"] });
    expect(attach.status).toBe(200);
    expect(
      ((await expectDocumented("/api/threads/{threadId}/tools", "put", attach)) as ThreadTools)
        .servers,
    ).toEqual(["docs", "websearch"]);
    let doc = await exported(threadId);
    expect(doc.thread.tools).toEqual(["docs", "websearch"]);
    expect(toolEvents(doc.events)).toEqual([
      expect.objectContaining({
        kind: "tools_attached",
        actor: { type: "user", name: "dev@example.com" },
        data: { servers: ["docs", "websearch"] },
      }),
    ]);
    expect(doc.events.length).toBe(before + 1);

    // the same set writes nothing and is still a 200
    const same = await put(threadId, {}, { servers: ["websearch", "docs"] });
    expect(same.status).toBe(200);
    await same.text();
    expect((await exported(threadId)).events.length).toBe(before + 1);

    // one more and one fewer: an attach and a detach, each with the ids that came or went
    const swap = await put(threadId, {}, { servers: ["websearch", "github"] });
    expect(((await swap.json()) as ThreadTools).servers).toEqual(["github", "websearch"]);
    doc = await exported(threadId);
    expect(
      toolEvents(doc.events)
        .slice(1)
        .map((e) => [e.kind, e.data]),
    ).toEqual([
      ["tools_attached", { servers: ["github"] }],
      ["tools_detached", { servers: ["docs"] }],
    ]);

    // none at all: `tools` is absent from the thread
    const none = await put(threadId, {}, { servers: [] });
    expect(((await none.json()) as ThreadTools).servers).toEqual([]);
    const thread = (await (await fetch(`${base}/api/threads/${threadId}`)).json()) as Thread;
    expect(thread.tools).toBeUndefined();
    expect(thread.state).toBe("done");
  });

  it("the stream says an attach as a snapshot with thread.tools and a vymalo.tools card, in a run of its own for a finished thread", async () => {
    const threadId = await finished({});
    expect((await put(threadId, {}, { servers: ["websearch"] })).status).toBe(200);
    const read = await validated(
      await frames(await connect(base, threadId, { mode: "run" })),
      "tools frames",
    );
    const card = read.find(
      (f) => f.event.type === "ACTIVITY_SNAPSHOT" && f.event.activityType === "vymalo.tools",
    );
    expect(card?.event.content).toMatchObject({ attached: ["websearch"] });
    const snapshots = read.filter((f) => f.event.type === "STATE_SNAPSHOT");
    expect(snapshots.at(-1)?.event).toMatchObject({
      snapshot: { thread: { state: "done", tools: ["websearch"] } },
    });
    // a snapshot from before the attach says no tools
    expect(snapshots[0]?.event).not.toHaveProperty("snapshot.thread.tools");
  });

  it("putThreadTools: 400 for a body that is not exactly {servers: [ids]} or an id that is not a server id, and nothing is written", async () => {
    const threadId = await finished({});
    const bodies: unknown[] = [
      null,
      [],
      "websearch",
      {},
      { servers: "websearch" },
      { servers: [1] },
      { servers: ["Web Search"] },
      { servers: ["-x"] },
      { servers: ["a".repeat(32)] },
      { servers: [""] },
    ];
    for (const body of bodies) {
      await problemOf("/api/threads/{threadId}/tools", "put", await put(threadId, {}, body), 400);
    }
    const notJson = await fetch(`${base}/api/threads/${threadId}/tools`, {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: "{",
    });
    await problemOf("/api/threads/{threadId}/tools", "put", notJson, 400);
    expect(toolEvents((await exported(threadId)).events)).toEqual([]);
  });

  it("putThreadTools: 422 for a server the deployment does not list or does not offer for the thread's agent, or more than 16; the detail names the id", async () => {
    const reviewed = await finished({}, { agent: "reviewer" });
    const unlisted = await problemOf(
      "/api/threads/{threadId}/tools",
      "put",
      await put(reviewed, {}, { servers: ["nope"] }),
      422,
    );
    expect(unlisted.detail).toContain("nope");
    const notForAgent = await problemOf(
      "/api/threads/{threadId}/tools",
      "put",
      await put(reviewed, {}, { servers: ["websearch", "github"] }),
      422,
    );
    expect(notForAgent.detail).toContain("github");
    expect(notForAgent.detail).toContain("reviewer");
    // one refused server attaches nothing: not even the one that was fine
    expect(((await exported(reviewed)).thread.tools ?? []).length).toBe(0);

    const many = Array.from({ length: 17 }, (_, i) => `s${i}`);
    const own = await session({ servers: many.map((id) => ({ id, name: id })) });
    const crowded = await finished(own);
    await problemOf(
      "/api/threads/{threadId}/tools",
      "put",
      await put(crowded, own, { servers: many }),
      422,
    );
    // sixteen are fine
    const sixteen = await put(crowded, own, { servers: many.slice(0, 16) });
    expect(sixteen.status).toBe(200);
    expect(((await sixteen.json()) as ThreadTools).servers.length).toBe(16);
  });

  it("putThreadTools: a server the thread has is not checked again; a person can detach what the deployment stopped listing", async () => {
    const own = await session({
      servers: [
        { id: "websearch", name: "Web search" },
        { id: "files", name: "Files" },
      ],
    });
    const threadId = await finished(own);
    expect((await put(threadId, own, { servers: ["websearch", "files"] })).status).toBe(200);
    // the deployment stops listing `files`
    expect(
      (
        await post(`/__mock/tool-servers?session=${own.Cookie.split("=")[1]}`, [
          { id: "websearch", name: "Web search" },
        ])
      ).status,
    ).toBe(204);
    // keeping it is no new attach: 200; and so is dropping it
    const kept = await put(threadId, own, { servers: ["files", "websearch"] });
    expect(kept.status).toBe(200);
    await kept.text();
    const dropped = await put(threadId, own, { servers: ["websearch"] });
    expect(((await dropped.json()) as ThreadTools).servers).toEqual(["websearch"]);
    // but it cannot be attached again
    await problemOf(
      "/api/threads/{threadId}/tools",
      "put",
      await put(threadId, own, { servers: ["websearch", "files"] }),
      422,
    );
  });

  it("putThreadTools: 404 for a thread that is not there or not the caller's (an administrator's included), 403 forbidden without thread.write", async () => {
    await problemOf(
      "/api/threads/{threadId}/tools",
      "put",
      await put(newId(), {}, { servers: [] }),
      404,
    );
    const theirs = await finished({});
    const stranger = await session({ me: "limited" });
    await problemOf(
      "/api/threads/{threadId}/tools",
      "put",
      await put(theirs, stranger, { servers: ["websearch"] }),
      404,
    );
    const admin = await session({ me: "admin" });
    await problemOf(
      "/api/threads/{threadId}/tools",
      "put",
      await put(theirs, admin, { servers: ["websearch"] }),
      404,
    );
    const viewer = await session({ me: "read-only" });
    await problemOf(
      "/api/threads/{threadId}/tools",
      "put",
      await put(theirs, viewer, { servers: ["websearch"] }),
      403,
      "forbidden",
    );
    expect(toolEvents((await exported(theirs)).events)).toEqual([]);
  });

  it("a run that creates a thread attaches the servers it names, in the creation commit after the message", async () => {
    const { threadId, res } = await threadOf({}, { tools: ["websearch", "docs"] });
    expect(res.status).toBe(200);
    const body = await validated(await frames(res), "creation frames");
    const card = body.find(
      (f) => f.event.type === "ACTIVITY_SNAPSHOT" && f.event.activityType === "vymalo.tools",
    );
    expect(card?.event.content).toMatchObject({ attached: ["docs", "websearch"] });
    const doc = await exported(threadId);
    expect(doc.events.slice(0, 2).map((e) => e.kind)).toEqual(["user_message", "tools_attached"]);
    expect(doc.thread.tools).toEqual(["docs", "websearch"]);
    // the first snapshot has no tools; the one after the attach has them
    const snapshots = body.filter((f) => f.event.type === "STATE_SNAPSHOT");
    expect(snapshots[0]?.event).not.toHaveProperty("snapshot.thread.tools");
    expect(snapshots.at(-1)?.event).toMatchObject({
      snapshot: { thread: { tools: ["docs", "websearch"] } },
    });
  });

  it("vymalo.tools that is [], null or absent attaches none; one that is not an array of strings is a 400 before the stream, a server not offered for the agent a 422, and no thread is made", async () => {
    for (const tools of [[], null, undefined]) {
      const { threadId, res } = await threadOf({}, { tools });
      expect(res.status).toBe(200);
      await frames(res);
      expect((await exported(threadId)).thread.tools).toBeUndefined();
    }
    for (const tools of ["websearch", { id: "websearch" }, [1], [["websearch"]]]) {
      const { threadId, res } = await threadOf({}, { tools });
      await problemOf("/agui/agents/{agentId}", "post", res, 400);
      expect((await fetch(`${base}/api/threads/${threadId}`)).status).toBe(404);
    }
    const refused = await threadOf({}, { tools: ["websearch", "github"], agent: "reviewer" });
    const body = await problemOf("/agui/agents/{agentId}", "post", refused.res, 422);
    expect(body.detail).toContain("github");
    expect((await fetch(`${base}/api/threads/${refused.threadId}`)).status).toBe(404);
    const crowded = await threadOf({}, { tools: Array.from({ length: 17 }, (_, i) => `s${i}`) });
    await problemOf("/agui/agents/{agentId}", "post", crowded.res, 422);
  });

  it("a run on a thread that exists carries vymalo.tools and attaches nothing (the set is changed with PUT)", async () => {
    const threadId = await finished({});
    const res = await postRun(base, "adam", {
      threadId,
      runId: "run-2",
      messages: [
        { id: "m-1", role: "user", content: "echo tools" },
        { id: "m-2", role: "user", content: "echo more" },
      ],
      forwardedProps: { "vymalo.tools": ["websearch"] },
    });
    expect(res.status).toBe(200);
    await frames(res);
    expect(toolEvents((await exported(threadId)).events)).toEqual([]);
  });

  it("vymalo.temporary on the run that creates a thread makes a temporary chat, which the read and the list say, and an edit of it is one too", async () => {
    const run = async (props: Record<string, unknown>) => {
      const { threadId, body } = await startThread("echo hi", "adam", { forwardedProps: props });
      expect(types(body).at(-1)).toBe("RUN_FINISHED");
      return threadId;
    };
    const temporary = await run({ "vymalo.temporary": true });
    const read = (await (await fetch(`${base}/api/threads/${temporary}`)).json()) as Thread;
    expect(read.temporary).toBe(true);
    const listed = (await (await fetch(`${base}/api/threads?limit=100`)).json()) as Thread[];
    expect(listed.find((t) => t.id === temporary)?.temporary).toBe(true);
    // false, null and no member are an ordinary thread, which says nothing of it
    for (const props of [{ "vymalo.temporary": false }, { "vymalo.temporary": null }, {}]) {
      const plain = await run(props);
      const t = (await (await fetch(`${base}/api/threads/${plain}`)).json()) as Thread;
      expect(t.temporary).toBeUndefined();
    }
    // a run that continues a thread cannot make it one
    const ordinary = await run({});
    const next = await postRun(base, "adam", {
      threadId: ordinary,
      runId: "run-2",
      messages: [
        { id: "m-1", role: "user", content: "echo hi" },
        { id: "m-2", role: "user", content: "echo more" },
      ],
      forwardedProps: { "vymalo.temporary": true },
    });
    expect(next.status).toBe(200);
    await frames(next);
    expect(
      ((await (await fetch(`${base}/api/threads/${ordinary}`)).json()) as Thread).temporary,
    ).toBeUndefined();
    // a value that is not a boolean is a 400 before the stream, on any run, and no thread is made
    for (const bad of ["true", 1, ["true"], { on: true }]) {
      const id = newId();
      const res = await postRun(base, "adam", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "m-1", role: "user", content: "echo hi" }],
        forwardedProps: { "vymalo.temporary": bad },
      });
      await problemOf("/agui/agents/{agentId}", "post", res, 400);
      expect((await fetch(`${base}/api/threads/${id}`)).status).toBe(404);
    }
    // a fork of a temporary chat is temporary too
    const forked = await fetch(`${base}/api/threads/${temporary}/fork`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ after: 1 }),
    });
    expect(forked.status).toBe(200);
    expect(((await forked.json()) as Thread).temporary).toBe(true);
  });

  it("a thread keeps its servers from job to job, and a fork keeps what its agent may use and detaches the rest first", async () => {
    const threadId = await finished({}, { tools: ["docs", "github", "websearch"] });
    const next = await postRun(base, "adam", {
      threadId,
      runId: "run-2",
      messages: [
        { id: "m-1", role: "user", content: "echo tools" },
        { id: "m-2", role: "user", content: "echo second" },
      ],
    });
    await frames(next);
    expect(
      ((await (await fetch(`${base}/api/threads/${threadId}`)).json()) as Thread).tools,
    ).toEqual(["docs", "github", "websearch"]);

    const same = await fetch(`${base}/api/threads/${threadId}/fork`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ after: 1 }),
    });
    expect(same.status).toBe(200);
    expect(((await same.json()) as Thread).tools).toEqual(["docs", "github", "websearch"]);

    // to the reviewer, which may use `docs` and `websearch` but not `github`
    const toReviewer = await fetch(`${base}/api/threads/${threadId}/fork`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ after: 1, target: { agentId: "reviewer" } }),
    });
    expect(toReviewer.status).toBe(200);
    const fork = (await expectDocumented(
      "/api/threads/{threadId}/fork",
      "post",
      toReviewer,
    )) as Thread;
    expect(fork.tools).toEqual(["docs", "websearch"]);
    const log = (await exported(fork.id)).events;
    expect(toolEvents(log).at(-1)).toMatchObject({
      kind: "tools_detached",
      data: { servers: ["github"] },
    });
    const forkedAt = log.findIndex((e) => e.kind === "thread_forked");
    expect(log[forkedAt + 1]?.kind).toBe("tools_detached");
  });

  it("capabilities: only the agents whose card lists thread-tools/v1 say so, in custom", async () => {
    const uri = "https://agents.vymalo.com/a2a/extensions/thread-tools/v1";
    const custom = async (agent: string) =>
      (
        (await (await fetch(`${base}/agui/agents/${agent}/capabilities`)).json()) as {
          custom?: Record<string, unknown>;
        }
      ).custom;
    expect(Object.keys((await custom("adam")) ?? {})).toContain(uri);
    expect(Object.keys((await custom("reviewer")) ?? {})).not.toContain(uri);
    expect(Object.keys((await custom("verifier")) ?? {})).not.toContain(uri);
  });

  it("capabilities: only the agents whose card lists steer/v1 say so, in custom (the web words Send by it)", async () => {
    const uri = "https://agents.vymalo.com/a2a/extensions/steer/v1";
    const custom = async (agent: string) =>
      (
        (await (await fetch(`${base}/agui/agents/${agent}/capabilities`)).json()) as {
          custom?: Record<string, unknown>;
        }
      ).custom;
    expect(Object.keys((await custom("adam")) ?? {})).toContain(uri);
    expect(Object.keys((await custom("reviewer")) ?? {})).not.toContain(uri);
  });
});

describe("mentions (ADR 0026, docs/api/mentions-v1.md), as the mock does it", () => {
  type Problem = { title: string; status: number; detail?: string; code?: string };
  type Exported = {
    thread: Thread;
    events: { seq: number; kind: string; data: { text?: string; mentions?: unknown[] } }[];
  };
  let sessions = 0;
  /** A session of its own: a registry, a profile; the headers that carry it and the hook for it. */
  async function session(me?: "user" | "limited") {
    const name = `mentions-${++sessions}`;
    if (me) expect((await post(`/__mock/config?me=${me}&session=${name}`)).status).toBe(204);
    return {
      name,
      headers: { Cookie: `mock-registry=${name}` },
      hook: (p: string, body?: unknown) =>
        post(`${p}${p.includes("?") ? "&" : "?"}session=${name}`, body),
    };
  }
  const run = (
    agent: string,
    headers: Record<string, string>,
    input: {
      threadId?: string;
      runId?: string;
      text: string;
      mentions?: unknown;
      props?: Record<string, unknown>;
      messageId?: string;
    },
  ) => {
    const forwardedProps = {
      ...(input.mentions === undefined ? {} : { "vymalo.mentions": input.mentions }),
      ...input.props,
    };
    return fetch(`${base}/agui/agents/${agent}`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "text/event-stream", ...headers },
      body: JSON.stringify({
        state: {},
        tools: [],
        context: [],
        forwardedProps,
        threadId: input.threadId ?? newId(),
        runId: input.runId ?? "run-1",
        messages: [{ id: input.messageId ?? "m-1", role: "user", content: input.text }],
      }),
    });
  };
  const ref = (text: string, id: string, extra: Record<string, unknown> = {}) => {
    const label = `@${id}`;
    const start = text.indexOf(label);
    return { agentId: id, label, start, end: start + label.length, ...extra };
  };
  const problemOf = async (res: Response, status: number): Promise<Problem> => {
    expect(res.status).toBe(refusalStatus("/agui/agents/{agentId}", "post", status));
    return (await expectDocumented("/agui/agents/{agentId}", "post", res)) as Problem;
  };
  const exported = async (threadId: string) =>
    (await (await fetch(`${base}/api/threads/${threadId}/export`)).json()) as Exported;
  const cardOf = async (id: string) =>
    ((await (await fetch(`${base}/api/agents`)).json()) as { id: string; cardUrl?: string }[]).find(
      (a) => a.id === id,
    )?.cardUrl;

  it("records a mention as sent, in UTF-16 code units, and the connect stream says it on the message", async () => {
    const s = await session();
    const text = "😄 ask @adam to plot é";
    const mention = ref(text, "adam", { cardUrl: await cardOf("adam") });
    expect(mention.start).toBe(7); // the emoji is two code units, then " ask "
    const threadId = newId();
    const res = await run("reviewer", s.headers, { threadId, text, mentions: [mention] });
    expect(res.status).toBe(200);
    await validated(await frames(res), "mentions run");
    const log = await exported(threadId);
    const message = log.events.find((e) => e.kind === "user_message");
    expect(message?.data.mentions).toEqual([mention]);
    const all = await frames(await connect(base, threadId, { mode: "run" }));
    const start = all.find((f) => f.event.type === "TEXT_MESSAGE_START" && f.event.role === "user");
    expect(start?.event.metadata).toMatchObject({ "vymalo.mentions": [mention] });
    expect(text.slice(mention.start, mention.end)).toBe("@adam");
  });

  it("a message that mentions nobody has no member, and null or [] mean none", async () => {
    const s = await session();
    for (const mentions of [undefined, null, []]) {
      const threadId = newId();
      const res = await run("reviewer", s.headers, { threadId, text: "echo plain", mentions });
      expect(res.status).toBe(200);
      await frames(res);
      const message = (await exported(threadId)).events.find((e) => e.kind === "user_message");
      expect("mentions" in (message?.data ?? {})).toBe(false);
    }
  });

  it("is a 400 for a shape that is not a list of at most 16 references with exactly their members", async () => {
    const s = await session();
    const text = "ask @adam";
    const ok = ref(text, "adam");
    const sixteen = Array.from({ length: 17 }, () => ok);
    for (const bad of [
      "adam",
      { agentId: "adam" },
      sixteen,
      [{ ...ok, extra: 1 }],
      [{ ...ok, start: 4.5 }],
      [{ ...ok, agentId: 7 }],
      [{ ...ok, cardUrl: 7 }],
      ["@adam"],
    ]) {
      await problemOf(await run("reviewer", s.headers, { text, mentions: bad }), 400);
    }
  });

  it("is a 422 for a label that is not the text, an offset inside a surrogate pair, and references out of order or overlapping", async () => {
    const s = await session();
    const text = "😄 @adam and @verifier";
    const coder = ref(text, "adam");
    const verifier = ref(text, "verifier");
    const cases: [string, unknown][] = [
      ["not the text", [{ ...coder, start: coder.start + 1, end: coder.end + 1 }]],
      ["label without @", [{ ...coder, label: "adam", start: coder.start + 1 }]],
      ["inside a pair", [{ ...coder, start: 1, end: 1 + coder.label.length }]],
      ["past the end", [{ ...coder, end: text.length + 5 }]],
      ["start is not before end", [{ ...coder, end: coder.start }]],
      ["out of order", [verifier, coder]],
      [
        "overlapping",
        [
          coder,
          { ...verifier, start: coder.start + 2, end: coder.start + 2 + verifier.label.length },
        ],
      ],
      ["label too long", [{ agentId: "adam", label: `@${"a".repeat(64)}`, start: 0, end: 65 }]],
    ];
    for (const [name, mentions] of cases) {
      const body = await problemOf(await run("reviewer", s.headers, { text, mentions }), 422);
      expect(body.detail, name).toContain("vymalo.mentions[");
    }
  });

  it("is a 422 for an unknown agent, a card that moved, the thread's own agent and one the roles may not invoke", async () => {
    const s = await session();
    const text = "ask @ghost and @adam";
    const unknown = await problemOf(
      await run("reviewer", s.headers, { text, mentions: [ref(text, "ghost")] }),
      422,
    );
    expect(unknown.detail).toBe("unknown agent 'ghost' in mentions");
    const moved = await problemOf(
      await run("reviewer", s.headers, {
        text,
        mentions: [ref(text, "adam", { cardUrl: "http://elsewhere/card.json" })],
      }),
      422,
    );
    expect(moved.detail).toBe("the card of 'adam' moved; refresh the agent list");
    const own = await problemOf(
      await run("adam", s.headers, { text, mentions: [ref(text, "adam")] }),
      422,
    );
    expect(own.detail).toBe("an agent cannot be mentioned in its own thread");
    // a thread of the reviewer's for a person who may invoke the reviewer only: the coder is not theirs
    const limited = await session("limited");
    const may = await problemOf(
      await run("reviewer", limited.headers, { text, mentions: [ref(text, "adam")] }),
      422,
    );
    expect(may.detail).toBe("you may not use 'adam'");
    // roles first: an id the registry does not list is the same answer, so nothing is learned of the registry
    const none = await problemOf(
      await run("reviewer", limited.headers, { text, mentions: [ref(text, "ghost")] }),
      422,
    );
    expect(none.detail).toBe("you may not use 'ghost'");
  });

  it("a registry's agent can be mentioned, and when the registry cannot answer it is a 503", async () => {
    const s = await session();
    expect((await s.hook("/__mock/registry/agents", { id: "helper", name: "Helper" })).status).toBe(
      204,
    );
    const text = "ask @helper";
    const listed = await run("reviewer", s.headers, { text, mentions: [ref(text, "helper")] });
    expect(listed.status).toBe(200);
    await frames(listed);
    expect((await s.hook("/__mock/registry?down=true")).status).toBe(204);
    const down = await problemOf(
      await run("reviewer", s.headers, { text, mentions: [ref(text, "helper")] }),
      503,
    );
    expect(down.detail).toContain("registry");
    // a configured agent does not need the registry
    const configured = "ask @adam";
    const fine = await run("reviewer", s.headers, {
      text: configured,
      mentions: [ref(configured, "adam")],
    });
    expect(fine.status).toBe(200);
    await frames(fine);
  });

  it("a refusal writes nothing: no thread is made, and an open thread's log does not grow", async () => {
    const s = await session();
    const text = "ask @ghost";
    const threadId = newId();
    await problemOf(
      await run("reviewer", s.headers, { threadId, text, mentions: [ref(text, "ghost")] }),
      422,
    );
    expect((await fetch(`${base}/api/threads/${threadId}`, { headers: s.headers })).status).toBe(
      404,
    );
    const open = newId();
    const first = await run("reviewer", s.headers, { threadId: open, text: "echo hi" });
    await frames(first);
    const before = (await exported(open)).events.length;
    await problemOf(
      await run("reviewer", s.headers, {
        threadId: open,
        runId: "run-2",
        messageId: "m-2",
        text,
        mentions: [ref(text, "ghost")],
      }),
      422,
    );
    expect((await exported(open)).events.length).toBe(before);
  });

  it("a follow-up and a message sent while the agent works keep their mentions", async () => {
    const s = await session();
    const threadId = newId();
    const first = await run("reviewer", s.headers, { threadId, text: "gate hold" });
    expect(first.status).toBe(200);
    for (let i = 0; i < 200; i++) {
      const state = (
        (await (
          await fetch(`${base}/api/threads/${threadId}`, { headers: s.headers })
        ).json()) as Thread
      ).state;
      if (state === "working") break;
      await new Promise((r) => setTimeout(r, 10));
    }
    const text = "echo 😄 and @adam";
    const steered = await run("reviewer", s.headers, {
      threadId,
      runId: "run-2",
      messageId: "m-2",
      text,
      mentions: [ref(text, "adam")],
      props: { "vymalo.send": "steer" },
    });
    expect(steered.status).toBe(200);
    expect((await post(`/__mock/release?thread=${threadId}`)).status).toBe(204);
    await frames(first);
    await frames(steered);
    // the message of the next job has its mentions too, whichever way the log is read
    const log = await exported(threadId);
    const sent = log.events.filter((e) => e.kind === "user_message");
    expect(sent.map((e) => e.data.mentions)).toEqual([undefined, [ref(text, "adam")]]);
    // and a follow-up on the finished thread: the message sent while the agent worked starts a job
    // of its own after the turn (the gate script does not list steer/v1), so the thread is `done`
    // twice; wait for the `done` that ends that job (after its `job_started`), not the first one
    for (let i = 0; i < 400; i++) {
      const kinds = (await exported(threadId)).events.map((e) => e.kind);
      const job2 = kinds.lastIndexOf("job_started");
      const after = job2 < 0 ? [] : kinds.slice(job2);
      const state = (
        (await (
          await fetch(`${base}/api/threads/${threadId}`, { headers: s.headers })
        ).json()) as Thread
      ).state;
      if (state === "done" && after.includes("thread_state")) break;
      await new Promise((r) => setTimeout(r, 10));
    }
    const again = "echo @verifier too";
    const follow = await run("reviewer", s.headers, {
      threadId,
      runId: "run-3",
      messageId: "m-3",
      text: again,
      mentions: [ref(again, "verifier")],
    });
    expect(follow.status).toBe(200);
    await frames(follow);
    const last = (await exported(threadId)).events.filter((e) => e.kind === "user_message").at(-1);
    expect(last?.data.mentions).toEqual([ref(again, "verifier")]);
  });

  it("a run with no message ignores the member (after its shape is checked)", async () => {
    const s = await session();
    const threadId = newId();
    await frames(await run("reviewer", s.headers, { threadId, text: "echo hi" }));
    const cancel = await fetch(`${base}/agui/agents/reviewer`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "text/event-stream", ...s.headers },
      body: JSON.stringify({
        state: {},
        tools: [],
        context: [],
        forwardedProps: {
          "vymalo.mentions": [{ agentId: "ghost", label: "@ghost", start: 0, end: 6 }],
        },
        threadId,
        runId: "run-9",
        messages: [],
      }),
    });
    // nothing to run is the mock's own 422, not the mention's: the reference is not read against a text
    const body = (await cancel.json()) as Problem;
    expect(body.detail ?? "").not.toContain("ghost");
  });

  it("capabilities: the coder and the verifier list mentions/v1, the reviewer does not; the coder alone lists thread-tools/v1", async () => {
    const uri = "https://agents.vymalo.com/a2a/extensions/mentions/v1";
    const custom = async (agent: string) =>
      Object.keys(
        (
          (await (await fetch(`${base}/agui/agents/${agent}/capabilities`)).json()) as {
            custom?: Record<string, unknown>;
          }
        ).custom ?? {},
      );
    expect(await custom("adam")).toContain(uri);
    expect(await custom("verifier")).toContain(uri);
    expect(await custom("reviewer")).not.toContain(uri);
    const tools = "https://agents.vymalo.com/a2a/extensions/thread-tools/v1";
    expect(await custom("verifier")).not.toContain(tools);
    expect(await custom("adam")).toContain(tools);
  });
});

describe("asked agents (ADR 0026, ask_agent), as the mock plays them", () => {
  type Ev = Record<string, unknown>;
  const kinds = (list: Frame[]) => list.map((f) => f.event as Ev);
  const asks = (list: Frame[]) =>
    kinds(list)
      .filter((e) => e.activityType === "vymalo.ask")
      .map(
        (e): Ev => ({
          id: e.messageId,
          run: e.subagentRunId,
          ...(e.content as Ev),
        }),
      );
  const subagents = (list: Frame[], type: string) =>
    kinds(list)
      .filter((e) => e.type === type)
      .map((e) => e.subagentRunId);

  it("ask-agent: the reviewer, the verifier it asks under it, both answer; then a failed ask, all validated", async () => {
    const { threadId, body } = await startThread("ask-agent coordinate the review");
    expect(body.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "success" },
    });
    // the asked agents are subagents named after them, nested by parentSubagentRunId
    const started = kinds(body).filter((e) => e.type === "SUBAGENT_STARTED");
    const invocation = started[0]?.subagentRunId;
    expect(started.map((e) => [e.subagentRunId, e.name, e.parentSubagentRunId])).toEqual([
      [invocation, "adam", undefined],
      ["sub-ask-1", "reviewer", invocation],
      ["sub-ask-2", "verifier", "sub-ask-1"],
      ["sub-ask-3", "verifier", invocation],
    ]);
    // children end before their parents; the one that failed ends in an error
    const ends = kinds(body)
      .filter((e) => e.type === "SUBAGENT_FINISHED" || e.type === "SUBAGENT_ERROR")
      .map((e) => [e.type, e.subagentRunId, (e.result as Ev | undefined)?.state ?? e.code]);
    expect(ends).toEqual([
      ["SUBAGENT_FINISHED", "sub-ask-2", "completed"],
      ["SUBAGENT_FINISHED", "sub-ask-1", "completed"],
      ["SUBAGENT_ERROR", "sub-ask-3", "ask_failed"],
      ["SUBAGENT_FINISHED", invocation, undefined],
    ]);
    // the activity: one id per ask, said again at its end, attributed to the subagent that asked
    const told = asks(body);
    expect(told.map((a) => [a.id, a.state, a.run])).toEqual([
      ["ask-1", "running", invocation],
      ["ask-2", "running", "sub-ask-1"],
      ["ask-2", "completed", "sub-ask-1"],
      ["ask-1", "completed", invocation],
      ["ask-3", "running", invocation],
      ["ask-3", "failed", invocation],
    ]);
    expect(told[1]).toMatchObject({
      agent: "verifier",
      by: "ask:1",
      depth: 2,
      parentStepId: "ask-1",
      stepId: "ask-2",
    });
    expect(told[2]).toMatchObject({
      answer: "The claims hold: the sources agree with the plan.",
      artifacts: [{ name: "sources" }],
    });
    expect(told[5]).toMatchObject({ error: "the verifier did not answer: connection refused" });
    // the search the verifier relayed is a step of its ask: path ask-2, in sub-ask-2
    const relayed = kinds(body).find(
      (e) => e.activityType === "vymalo.step" && (e.content as Ev).id === "tool-ask-2a",
    );
    expect(relayed).toMatchObject({
      subagentRunId: "sub-ask-2",
      content: { path: ["ask-2"], state: "running" },
    });
    expect((await waitForState(threadId, ["done"])).state).toBe("done");
    // the log carries them as events (the export), and a viewer that connects later reads the same asks
    const exported = (await (await fetch(`${base}/api/threads/${threadId}/export`)).json()) as {
      events: { kind: string; data: Ev; actor: { name: string } }[];
    };
    expect(
      exported.events
        .filter((e) => e.kind === "ask_started" || e.kind === "ask_finished")
        .map((e) => [e.kind, e.data.ask, e.actor.name]),
    ).toEqual([
      ["ask_started", 1, "adam"],
      ["ask_started", 2, "reviewer"],
      ["ask_finished", 2, "verifier"],
      ["ask_finished", 1, "reviewer"],
      ["ask_started", 3, "adam"],
      ["ask_finished", 3, "verifier"],
    ]);
    const later = await validated(
      await frames(await connect(base, threadId, { mode: "run" })),
      "ask-agent replay",
    );
    expect(asks(later).map((a) => [a.id, a.state])).toEqual(told.map((a) => [a.id, a.state]));
  });

  it("ask-hold: both asks run until Cancel; a client that joins is told about them, parents first, and they end canceled, deepest first, before the run does", async () => {
    const { threadId } = await startThread("ask-hold coordinate the review");
    for (let i = 0; i < 200; i++) {
      const t = (await (await fetch(`${base}/api/threads/${threadId}`)).json()) as Thread;
      if (t.lastSeq >= 5) break; // the search of the verifier is the 5th event: the script now waits
      await new Promise((r) => setTimeout(r, 10));
    }
    const ac = new AbortController();
    const live = frames(await connect(base, threadId, { lastEventId: 5, signal: ac.signal }), (f) =>
      isTerminal(f),
    );
    expect((await post(`/api/threads/${threadId}/cancel`)).status).toBe(200);
    const list = await validated(await live, "ask-hold cancel");
    ac.abort();
    // the preamble: the invocation, then the asks that run, outermost first, before the first snapshot
    const preamble = list.filter((f) => f.id === undefined).slice(0, 4);
    expect(preamble.map((f) => f.event.type)).toEqual([
      "RUN_STARTED",
      "SUBAGENT_STARTED",
      "SUBAGENT_STARTED",
      "SUBAGENT_STARTED",
    ]);
    const joined = subagents(list, "SUBAGENT_STARTED");
    expect(joined.slice(1, 3)).toEqual(["sub-ask-1", "sub-ask-2"]);
    // Cancel: the asks that ran end canceled, "the asking task ended", deepest first, then the invocation
    const ended = kinds(list)
      .filter((e) => e.type === "SUBAGENT_FINISHED")
      .map((e) => [e.subagentRunId, (e.result as Ev | undefined)?.status]);
    expect(ended.slice(0, 2)).toEqual([
      ["sub-ask-2", "canceled"],
      ["sub-ask-1", "canceled"],
    ]);
    expect(ended).toHaveLength(3);
    const told = asks(list).filter((a) => a.state !== "running");
    expect(told.map((a) => [a.id, a.state, a.error])).toEqual([
      ["ask-2", "canceled", "the asking task ended"],
      ["ask-1", "canceled", "the asking task ended"],
    ]);
    expect(list.at(-1)?.event).toMatchObject({
      type: "RUN_FINISHED",
      outcome: { type: "cancelled" },
    });
    await waitForState(threadId, ["cancelled"]);
  });

  it("ask-hold: released, the asks end as in ask-agent, the second fails and the run is done", async () => {
    const { threadId } = await startThread("ask-hold coordinate the review");
    for (let i = 0; i < 200; i++) {
      const t = (await (await fetch(`${base}/api/threads/${threadId}`)).json()) as Thread;
      if (t.lastSeq >= 5) break;
      await new Promise((r) => setTimeout(r, 10));
    }
    expect((await post(`/__mock/release?thread=${threadId}`)).status).toBe(204);
    expect((await waitForState(threadId, ["done"])).state).toBe("done");
    const list = await validated(
      await frames(await connect(base, threadId, { mode: "run" })),
      "ask-hold released",
    );
    expect(asks(list).map((a) => [a.id, a.state])).toEqual([
      ["ask-1", "running"],
      ["ask-2", "running"],
      ["ask-2", "completed"],
      ["ask-1", "completed"],
      ["ask-3", "running"],
      ["ask-3", "failed"],
    ]);
  });
});

describe("sharing a thread by a link (ADR 0040), as the mock does it", () => {
  type Me = components["schemas"]["Me"];
  type Link = components["schemas"]["ThreadShareLink"];
  type Shared = components["schemas"]["SharedThread"];
  type Problem = { title: string; status: number; detail?: string; code?: string };

  let sessions = 0;
  /** A session of its own, as `me`, under a deployment whose cap on sharing is `cap`. */
  async function as(
    me: "user" | "admin" | "read-only",
    cap: "disabled" | "internal" | "public" = "public",
    signedIn = true,
  ) {
    const session = `share-${++sessions}`;
    const query = `me=${me}&sharing=${cap}&signedIn=${signedIn}&session=${session}`;
    expect((await post(`/__mock/config?${query}`)).status).toBe(204);
    return { Cookie: `mock-registry=${session}` };
  }
  const call = (method: string, p: string, headers: Record<string, string>, body?: unknown) =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": "application/json", ...headers },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
  async function threadOf(headers: Record<string, string>, text = "echo shared", agent = "adam") {
    const threadId = newId();
    const res = await fetch(`${base}/agui/agents/${agent}`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "text/event-stream", ...headers },
      body: JSON.stringify({
        state: {},
        tools: [],
        context: [],
        forwardedProps: {},
        threadId,
        runId: "run-1",
        messages: [{ id: "m-1", role: "user", content: text }],
      }),
    });
    expect(res.status).toBe(200);
    await frames(res);
    return threadId;
  }
  const share = (id: string, headers: Record<string, string>, visibility: unknown) =>
    call("PUT", `/api/threads/${id}/share`, headers, { visibility });
  const link = async (res: Response, status = 200): Promise<Link> => {
    expect(res.status).toBe(status);
    return (await expectDocumented("/api/threads/{threadId}/share", "put", res)) as Link;
  };
  const tokenOf = (l: Link) => (l.url ?? "").replace("/s/", "");
  const problemOf = async (
    template: string,
    method: string,
    res: Response,
    status: number,
    code?: string,
  ): Promise<Problem> => {
    expect(res.status).toBe(refusalStatus(template, method, status));
    const body = (await expectDocumented(template, method, res)) as Problem;
    expect(body.code).toBe(code);
    return body;
  };
  const NOT_FOUND = "/api/shared/{token}";

  it("getMe says what the person may share as: the cap for a role that holds thread.share, else disabled", async () => {
    for (const [me, cap, said] of [
      ["user", "internal", "internal"],
      ["user", "public", "public"],
      ["user", "disabled", "disabled"],
      ["admin", "public", "public"],
      ["read-only", "public", "disabled"],
    ] as const) {
      const res = await call("GET", "/api/me", await as(me, cap));
      expect(((await expectDocumented("/api/me", "get", res)) as Me).sharing).toBe(said);
    }
    expect((await post("/__mock/config?sharing=everyone&session=share-bad")).status).toBe(400);
  });

  it("shareThread: a first share makes a link, a widening keeps it, the same level writes nothing", async () => {
    const owner = await as("user");
    const id = await threadOf(owner);
    const first = await link(await share(id, owner, "internal"));
    expect(first).toMatchObject({ visibility: "internal", effective: "internal" });
    expect(first.url).toMatch(/^\/s\/[A-Za-z0-9_-]{43}$/);

    const again = await link(await share(id, owner, "internal"));
    expect(again).toEqual(first);
    const wider = await link(await share(id, owner, "public"));
    expect(wider).toMatchObject({ visibility: "public", effective: "public" });
    expect(wider.url).toBe(first.url);

    // the thread says so: the link only to its owner, in `getThread`
    const one = await call("GET", `/api/threads/${id}`, owner);
    const thread = (await expectDocumented("/api/threads/{threadId}", "get", one)) as Thread;
    expect(thread.share).toEqual({ visibility: "public", effective: "public", url: first.url });
    // and the list marks it without the link
    const list = await call("GET", "/api/threads", owner);
    const items = (await expectDocumented("/api/threads", "get", list)) as Thread[];
    expect(items.find((t) => t.id === id)?.share).toEqual({
      visibility: "public",
      effective: "public",
    });
    // the log has the events, and the export carries no link
    const exported = await call("GET", `/api/threads/${id}/export`, owner);
    const document = (await exported.json()) as {
      thread: Thread;
      events: { kind: string; data: Record<string, unknown> }[];
    };
    expect(document.thread.share).toBeUndefined();
    const shared = document.events.filter((e) => e.kind === "thread_shared");
    expect(shared).toHaveLength(2);
    expect(JSON.stringify(document)).not.toContain(tokenOf(first));
  });

  it("shareThread: what it refuses, and why", async () => {
    const owner = await as("user", "internal");
    const id = await threadOf(owner);
    const T = "/api/threads/{threadId}/share";
    // `private` is not a value, nor is anything else (a member the type does not name is dropped, not refused)
    for (const body of [{ visibility: "private" }, { visibility: "world" }, {}]) {
      await problemOf(T, "put", await call("PUT", `/api/threads/${id}/share`, owner, body), 400);
    }
    // above the cap
    await problemOf(T, "put", await share(id, owner, "public"), 409, "over_cap");
    // a deployment that has turned sharing off
    const off = await as("user", "disabled");
    const offId = await threadOf(off);
    await problemOf(T, "put", await share(offId, off, "internal"), 403, "sharing_disabled");
    // a role without thread.share
    const viewer = await as("read-only");
    await problemOf(T, "put", await share(id, viewer, "internal"), 403, "forbidden");
    // somebody else's thread is a 404 for every role, an administrator's included
    const other = await as("admin");
    await problemOf(T, "put", await share(id, other, "internal"), 404);
  });

  it("rotateThreadShare: a new link, and the old one is a 404; a private thread has none to replace", async () => {
    const owner = await as("user");
    const id = await threadOf(owner);
    const R = "/api/threads/{threadId}/share/rotate";
    await problemOf(
      R,
      "post",
      await call("POST", `/api/threads/${id}/share/rotate`, owner),
      409,
      "not_shared",
    );
    const first = await link(await share(id, owner, "internal"));
    const res = await call("POST", `/api/threads/${id}/share/rotate`, owner);
    const next = (await expectDocumented(R, "post", res)) as Link;
    expect(next.visibility).toBe("internal");
    expect(next.url).not.toBe(first.url);
    const reader = await as("admin");
    await problemOf(
      NOT_FOUND,
      "get",
      await call("GET", `/api/shared/${tokenOf(first)}`, reader),
      404,
    );
    const read = await call("GET", `/api/shared/${tokenOf(next)}`, reader);
    expect(read.status).toBe(200);
  });

  it("unshareThread: needs only ownership, is 204 whether or not it was shared, and the link is a 404", async () => {
    const owner = await as("user");
    const id = await threadOf(owner);
    const made = await link(await share(id, owner, "public"));
    // another person's DELETE is the 404 of a thread that is not theirs
    const other = await as("admin");
    await problemOf(
      "/api/threads/{threadId}/share",
      "delete",
      await call("DELETE", `/api/threads/${id}/share`, other),
      404,
    );
    // the owner takes it down even where the deployment has turned sharing off (the same person, a cap of disabled)
    const off = await as("user", "disabled");
    expect((await call("DELETE", `/api/threads/${id}/share`, off)).status).toBe(200);
    expect((await call("DELETE", `/api/threads/${id}/share`, off)).status).toBe(200);
    await problemOf(
      NOT_FOUND,
      "get",
      await call("GET", `/api/shared/${tokenOf(made)}`, await as("admin")),
      404,
    );
    const one = await call("GET", `/api/threads/${id}`, owner);
    expect(((await one.json()) as Thread).share).toBeUndefined();
    const log = (await (await call("GET", `/api/threads/${id}/export`, owner)).json()) as {
      events: { kind: string }[];
    };
    expect(log.events.filter((e) => e.kind === "thread_unshared")).toHaveLength(1);
  });

  it("getSharedThread: the reader's projection, with no owner; the owner is told so; every failure is one 404", async () => {
    const owner = await as("user");
    const id = await threadOf(owner, "echo what I pasted");
    const made = await link(await share(id, owner, "internal"));
    const token = tokenOf(made);

    const reader = await as("admin");
    const res = await call("GET", `/api/shared/${token}`, reader);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    expect(res.headers.get("x-robots-tag")).toBe("noindex, nofollow");
    const view = (await expectDocumented("/api/shared/{token}", "get", res)) as Shared;
    expect(view).toMatchObject({ id, visibility: "internal", isOwner: false, state: "done" });
    expect(JSON.stringify(view)).not.toContain("dev@example.com");
    expect(view).not.toHaveProperty("owner");
    expect(view).not.toHaveProperty("share");
    const mine = await call("GET", `/api/shared/${token}`, owner);
    expect(((await mine.json()) as Shared).isOwner).toBe(true);

    // a token that is wrong in any way, one nobody holds, and a role without thread.read: the same body
    const bodies = new Set<string>();
    for (const bad of [
      "short",
      `${token.slice(0, 42)}${token.endsWith("A") ? "B" : "A"}`,
      "A".repeat(43),
      `${token}x`,
    ]) {
      const miss = await call("GET", `/api/shared/${bad}`, reader);
      expect(miss.status).toBe(404);
      bodies.add(JSON.stringify(await miss.json()));
    }
    expect(bodies.size).toBe(1);
    // an internal link is not for anybody, and a public one is for both
    const out = await as("user", "public", false);
    await problemOf(
      "/api/public/shared/{token}",
      "get",
      await call("GET", `/api/public/shared/${token}`, out),
      404,
    );
    await link(await share(id, owner, "public"));
    const open = await call("GET", `/api/public/shared/${token}`, out);
    expect(open.headers.get("x-robots-tag")).toBe("noindex, nofollow");
    const anybody = (await expectDocumented("/api/public/shared/{token}", "get", open)) as Shared;
    expect(anybody).toMatchObject({ visibility: "public", isOwner: false });
    // not signed in: the signed-in route is the 401 that sends a browser to the public one
    await problemOf(
      "/api/shared/{token}",
      "get",
      await call("GET", `/api/shared/${token}`, out),
      401,
    );
    // a cap that was lowered pauses it, and `getThread` says so
    const lowered = await as("user", "internal");
    const paused = await call("GET", `/api/threads/${id}`, lowered);
    expect(((await paused.json()) as Thread).share).toMatchObject({
      visibility: "public",
      effective: "internal",
    });
    await problemOf(
      "/api/public/shared/{token}",
      "get",
      await call("GET", `/api/public/shared/${token}`, await as("user", "internal", false)),
      404,
    );
  });

  it("the stream of a reader: the log without the owner's address, ended when the link goes", async () => {
    const owner = await as("user");
    const id = await threadOf(owner, "echo hello there");
    const made = await link(await share(id, owner, "public"));
    const token = tokenOf(made);
    const reader = await as("admin");

    for (const route of [`/agui/shared/${token}/connect`, `/agui/public/shared/${token}/connect`]) {
      const res = await fetch(`${base}${route}?mode=run`, {
        headers: { Accept: "text/event-stream", ...reader },
      });
      expect(res.status).toBe(200);
      const list = await validated(await frames(res), route);
      const text = JSON.stringify(list);
      expect(text).not.toContain("dev@example.com");
      expect(text).toContain("the owner");
      expect(list.at(-1)?.event.type).toBe("RUN_FINISHED");
      // the numbering of the log holds: the sharing events say nothing, so the last id is the run's
      expect(Math.max(...list.flatMap((f) => (f.id === undefined ? [] : [f.id])))).toBeGreaterThan(
        0,
      );
    }

    // a stream that is open when the link is replaced ends, and its reconnect is the 404
    const open = await fetch(`${base}/agui/shared/${token}/connect`, {
      headers: { Accept: "text/event-stream", ...reader },
    });
    expect(open.status).toBe(200);
    const done = frames(open);
    await new Promise((r) => setTimeout(r, 50));
    const next = (await expectDocumented(
      "/api/threads/{threadId}/share/rotate",
      "post",
      await call("POST", `/api/threads/${id}/share/rotate`, owner),
    )) as Link;
    await done; // ends by itself
    const again = await fetch(`${base}/agui/shared/${token}/connect`, {
      headers: { Accept: "text/event-stream", ...reader },
    });
    await problemOf("/agui/shared/{token}/connect", "get", again, 404);
    expect(tokenOf(next)).not.toBe(token);
  });

  it("the files of a shared thread: by the shared route for a signed-in reader, and not for the public", async () => {
    const owner = await as("user");
    const id = await threadOf(owner, "files make some", "reviewer");
    const made = await link(await share(id, owner, "public"));
    const token = tokenOf(made);
    const log = (await (await call("GET", `/api/threads/${id}/export`, owner)).json()) as {
      events: { kind: string; data: { file?: { sha256: string } } }[];
    };
    const sha = log.events.find((e) => e.data.file)?.data.file?.sha256 as string;
    expect(sha).toMatch(/^[0-9a-f]{64}$/);

    const reader = await as("admin");
    const file = await call("GET", `/api/shared/${token}/artifacts/${sha}`, reader);
    expect(file.status).toBe(200);
    expect(file.headers.get("cache-control")).toBe("no-store");
    // one the log does not name is the 404
    const other = "0".repeat(64);
    await problemOf(
      "/api/shared/{token}/artifacts/{sha256}",
      "get",
      await call("GET", `/api/shared/${token}/artifacts/${other}`, reader),
      404,
    );
    // anybody has no files unless the deployment says so, and the stream does not name them
    const out = await as("user", "public", false);
    await problemOf(
      "/api/public/shared/{token}/artifacts/{sha256}",
      "get",
      await call("GET", `/api/public/shared/${token}/artifacts/${sha}`, out),
      404,
    );
    const stream = await fetch(`${base}/agui/public/shared/${token}/connect?mode=run`, {
      headers: { Accept: "text/event-stream", ...out },
    });
    expect(JSON.stringify(await frames(stream))).not.toContain(sha);
    const signed = await fetch(`${base}/agui/shared/${token}/connect?mode=run`, {
      headers: { Accept: "text/event-stream", ...reader },
    });
    expect(JSON.stringify(await frames(signed))).toContain(sha);
  });
});

describe("the stand-in for the edge's own routes (web/README.md, Signing in again)", () => {
  let sessions = 0;
  const as = async (query = "") => {
    const session = `edge-${++sessions}`;
    expect((await post(`/__mock/config?session=${session}&${query}`)).status).toBe(204);
    return { session, headers: { Cookie: `mock-registry=${session}` } };
  };
  const edge = async (session: string) =>
    (await fetch(`${base}/__mock/edge?session=${session}`)).json() as Promise<{
      signedIn: boolean;
      stale: boolean;
      refreshes: number;
      signIns: number;
    }>;

  it("a session is a 200 on userinfo and nothing else changes", async () => {
    const { session, headers } = await as();
    const res = await fetch(`${base}/oauth2/userinfo`, { headers });
    expect(res.status).toBe(200);
    expect(await res.json()).toMatchObject({ user: expect.any(String) });
    expect(await edge(session)).toMatchObject({ stale: false, refreshes: 0 });
  });

  it("no session is a plain 401 on userinfo, and on every route that is not public", async () => {
    const { headers } = await as("signedIn=false");
    const userinfo = await fetch(`${base}/oauth2/userinfo`, { headers });
    expect(userinfo.status).toBe(401);
    expect(await userinfo.text()).toContain("Unauthorized");
    expect((await fetch(`${base}/api/me`, { headers })).status).toBe(401);
  });

  it("a stale token is a 401 on the API until userinfo refreshes it, once", async () => {
    const { session, headers } = await as("stale=true");
    expect((await fetch(`${base}/api/me`, { headers })).status).toBe(401);
    expect((await fetch(`${base}/agui/agents/adam`, { method: "POST", headers })).status).toBe(401);
    expect((await fetch(`${base}/oauth2/userinfo`, { headers })).status).toBe(200);
    expect((await fetch(`${base}/api/me`, { headers })).status).toBe(200);
    // a second question has nothing to refresh
    expect((await fetch(`${base}/oauth2/userinfo`, { headers })).status).toBe(200);
    expect(await edge(session)).toMatchObject({ stale: false, refreshes: 1 });
  });

  it("start signs the session in and sends the browser to a path of this origin, never anywhere else", async () => {
    const { session, headers } = await as("signedIn=false");
    const back = await fetch(`${base}/oauth2/start?rd=/signed-in`, { headers, redirect: "manual" });
    expect(back.status).toBe(302);
    expect(back.headers.get("location")).toBe("/signed-in");
    expect((await fetch(`${base}/api/me`, { headers })).status).toBe(200);
    expect(await edge(session)).toMatchObject({ signedIn: true, signIns: 1 });
    for (const rd of ["//evil.example/x", "https://evil.example/x"]) {
      const res = await fetch(`${base}/oauth2/start?rd=${encodeURIComponent(rd)}`, {
        headers,
        redirect: "manual",
      });
      expect(res.headers.get("location")).toBe("/");
    }
  });

  it("the public routes are outside it: a stale or signed-out session still reads a public link", async () => {
    const { headers } = await as("signedIn=false&stale=true");
    // not a link that exists, but the answer is the route's own (404), never the identity layer's 401
    const res = await fetch(`${base}/api/public/shared/${"x".repeat(43)}`, { headers });
    expect(res.status).toBe(404);
  });
});

describe("the network tier (ADR 0062, docs/api/network-tier-v1.md), as the mock does it", () => {
  const NETWORK_URI = "https://agents.vymalo.com/a2a/extensions/network-tier/v1";
  const ALL = { tiers: ["offline", "allow-list", "open"], default: "open" };
  type Exported = { events: { kind: string; data: { networkTier?: string } }[] };
  let sessions = 0;
  async function session() {
    const name = `network-${++sessions}`;
    const headers = { Cookie: `mock-registry=${name}` };
    const lists = async (params: unknown) =>
      expect(
        (await post(`/__mock/network-tiers?session=${name}`, { agent: "adam", params })).status,
      ).toBe(204);
    const capsAt = async (cap: string) =>
      expect((await post(`/__mock/config?maxNetworkTier=${cap}&session=${name}`)).status).toBe(204);
    const run = (threadId: string, networkTier?: unknown) =>
      fetch(`${base}/agui/agents/adam`, {
        method: "POST",
        headers: { "Content-Type": "application/json", Accept: "text/event-stream", ...headers },
        body: JSON.stringify({
          state: {},
          tools: [],
          context: [],
          forwardedProps: networkTier === undefined ? {} : { "vymalo.networkTier": networkTier },
          threadId,
          runId: "run-1",
          messages: [{ id: "m-1", role: "user", content: "echo tier" }],
        }),
      });
    /** The problem of a refused run: nothing was written. */
    const refused = async (networkTier: unknown, status: number) => {
      const threadId = newId();
      const res = await run(threadId, networkTier);
      expect(res.status).toBe(refusalStatus("/agui/agents/{agentId}", "post", status));
      const problem = (await expectDocumented("/agui/agents/{agentId}", "post", res)) as {
        detail?: string;
      };
      expect((await fetch(`${base}/api/threads/${threadId}`, { headers })).status).toBe(404);
      return problem.detail;
    };
    const logged = async (threadId: string) =>
      (
        (await (
          await fetch(`${base}/api/threads/${threadId}/export`, { headers })
        ).json()) as Exported
      ).events
        .filter((e) => e.kind === "user_message")
        .map((e) => e.data.networkTier);
    const custom = async () => {
      const res = await fetch(`${base}/agui/agents/adam/capabilities`, { headers });
      return ((await res.json()) as { custom?: Record<string, unknown> }).custom?.[NETWORK_URI];
    };
    return { headers, lists, capsAt, run, refused, logged, custom };
  }

  it("the capabilities carry the tiers, the default and the person's cap, only for a well-formed card", async () => {
    const s = await session();
    expect(await s.custom()).toBeUndefined();
    await s.lists({ tiers: ["open", "offline"], default: "open" });
    expect(await s.custom()).toEqual({ tiers: ["offline", "open"], default: "open" });
    await s.capsAt("allow-list");
    expect(await s.custom()).toEqual({
      tiers: ["offline", "open"],
      default: "open",
      maxNetworkTier: "allow-list",
    });
    await s.lists({ tiers: ["Open"], default: "Open" });
    expect(await s.custom()).toBeUndefined();
  });

  it("a tier the card enforces is logged on the message and on its TEXT_MESSAGE_START", async () => {
    const s = await session();
    await s.lists(ALL);
    const threadId = newId();
    const all = await frames(await s.run(threadId, "offline"));
    expect(all.length).toBeGreaterThan(0);
    expect(await s.logged(threadId)).toEqual(["offline"]);
    const replay = await frames(await connect(base, threadId, { mode: "run", headers: s.headers }));
    const start = replay.find(
      (f) => f.event.type === "TEXT_MESSAGE_START" && f.event.role === "user",
    );
    expect(start?.event.metadata).toMatchObject({ "vymalo.networkTier": "offline" });
  });

  it("refuses what it cannot keep, and writes nothing", async () => {
    const s = await session();
    expect(await s.refused("offline", 422)).toBe(
      "this agent does not take the network tier 'offline'",
    );
    await s.lists(ALL);
    expect(await s.refused("Open", 400)).toBe(
      "vymalo.networkTier must be one of offline, allow-list, open",
    );
    await s.capsAt("offline");
    expect(await s.refused("open", 422)).toBe(
      "the network tier 'open' is above what your role allows",
    );
    await s.lists("unreadable");
    await s.refused("offline", 503);
    await s.lists({ tiers: ["open"], default: "open" });
    expect(await s.refused(undefined, 422)).toBe(
      "this agent has no network tier at or below 'offline', the most your role allows",
    );
  });

  it("a capped person who names none runs at the highest the agent offers within the cap", async () => {
    const s = await session();
    await s.lists(ALL);
    await s.capsAt("allow-list");
    const threadId = newId();
    await frames(await s.run(threadId));
    expect(await s.logged(threadId)).toEqual(["allow-list"]);
  });
});

describe("the access tier (ADR 0061, docs/api/access-tier-v1.md), as the mock does it", () => {
  type Problem = { title: string; status: number; detail?: string; code?: string };
  type Me = components["schemas"]["Me"];
  type Exported = {
    events: { seq: number; kind: string; data: { text?: string; tier?: string } }[];
  };
  const ALL = { tiers: ["plan", "edits", "auto", "bypass"], default: "auto" };
  let sessions = 0;
  /** A session of its own: the headers that carry it, and the hooks for it. */
  async function session(me?: "user" | "capped") {
    const name = `tier-${++sessions}`;
    if (me) expect((await post(`/__mock/config?me=${me}&session=${name}`)).status).toBe(204);
    const hook = (p: string, body?: unknown) =>
      post(`${p}${p.includes("?") ? "&" : "?"}session=${name}`, body);
    return {
      headers: { Cookie: `mock-registry=${name}` },
      lists: async (agent: string, params: unknown) =>
        expect((await hook("/__mock/tiers", { agent, params })).status).toBe(204),
      /** The cap of the person's roles changes (the same person). */
      capsAt: async (cap: string) =>
        expect((await post(`/__mock/config?maxTier=${cap}&session=${name}`)).status).toBe(204),
      /** The thread, read by the session's person, once it is in one of `states`. */
      settled: async (threadId: string, states: string[]) => {
        for (let i = 0; i < 200; i++) {
          const res = await fetch(`${base}/api/threads/${threadId}`, {
            headers: { Cookie: `mock-registry=${name}` },
          });
          if (states.includes(((await res.json()) as { state: string }).state)) return;
          await new Promise((r) => setTimeout(r, 10));
        }
        throw new Error(`thread ${threadId} never reached ${states.join("|")}`);
      },
    };
  }
  const run = (
    agent: string,
    headers: Record<string, string>,
    input: { threadId?: string; runId?: string; text?: string; id?: string; tier?: unknown },
  ) =>
    fetch(`${base}/agui/agents/${agent}`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "text/event-stream", ...headers },
      body: JSON.stringify({
        state: {},
        tools: [],
        context: [],
        forwardedProps: input.tier === undefined ? {} : { "vymalo.tier": input.tier },
        threadId: input.threadId ?? newId(),
        runId: input.runId ?? "run-1",
        messages: [{ id: input.id ?? "m-1", role: "user", content: input.text ?? "echo tier" }],
      }),
    });
  const problemOf = async (res: Response, status: number): Promise<Problem> => {
    expect(res.status).toBe(refusalStatus("/agui/agents/{agentId}", "post", status));
    return (await expectDocumented("/agui/agents/{agentId}", "post", res)) as Problem;
  };
  const exported = async (threadId: string, headers: Record<string, string>) =>
    (await (await fetch(`${base}/api/threads/${threadId}/export`, { headers })).json()) as Exported;
  const tierOf = async (threadId: string, headers: Record<string, string>) =>
    (await exported(threadId, headers)).events
      .filter((e) => e.kind === "user_message")
      .map((e) => e.data.tier);
  const custom = async (agent: string, headers: Record<string, string>) => {
    const res = await fetch(`${base}/agui/agents/${agent}/capabilities`, { headers });
    const body = (await expectDocumented("/agui/agents/{agentId}/capabilities", "get", res)) as {
      custom?: Record<string, unknown>;
    };
    return body.custom?.[TIER_URI];
  };
  const TIER_URI = "https://agents.vymalo.com/a2a/extensions/access-tier/v1";
  const notThere = async (threadId: string, headers: Record<string, string>) =>
    expect((await fetch(`${base}/api/threads/${threadId}`, { headers })).status).toBe(404);

  it("an agent whose card lists the extension has its tiers and default in the capabilities, and others have no key", async () => {
    const s = await session();
    expect(await custom("adam", s.headers)).toBeUndefined();
    await s.lists("adam", ALL);
    expect(await custom("adam", s.headers)).toEqual(ALL);
    // the card is read live: another agent of the session lists nothing, and the listing can go
    expect(await custom("reviewer", s.headers)).toBeUndefined();
    await s.lists("adam", { tiers: ["edits", "plan"], default: "plan" });
    expect(await custom("adam", s.headers)).toEqual({ tiers: ["plan", "edits"], default: "plan" });
    await s.lists("adam", null);
    expect(await custom("adam", s.headers)).toBeUndefined();
  });

  it("the capabilities carry the person's cap on the agent beside its offer, and only for a capped role", async () => {
    // the chip is drawn from this document (the cap of GET /api/me spans every agent)
    const capped = await session("capped");
    await capped.lists("adam", ALL);
    expect(await custom("adam", capped.headers)).toEqual({ ...ALL, maxTier: "edits" });
    const free = await session("user");
    await free.lists("adam", ALL);
    expect(await custom("adam", free.headers)).toEqual(ALL);
  });

  it("a card that lists it badly does not list it", async () => {
    const s = await session();
    for (const params of [
      {},
      { tiers: [], default: "plan" },
      { tiers: ["plan", "plan"], default: "plan" },
      { tiers: ["plan"], default: "auto" },
      { tiers: ["all"], default: "all" },
      { tiers: ["Plan"], default: "Plan" },
      "plan",
      ["plan"],
    ]) {
      await s.lists("adam", params);
      expect(await custom("adam", s.headers), JSON.stringify(params)).toBeUndefined();
    }
  });

  it("GET /api/me says the cap of a role that has one, and leaves it out otherwise", async () => {
    for (const me of ["user", "capped"] as const) {
      const s = await session(me);
      const res = await fetch(`${base}/api/me`, { headers: s.headers });
      const body = (await expectDocumented("/api/me", "get", res)) as Me;
      if (me === "capped") expect(body.maxTier).toBe("edits");
      else expect("maxTier" in body).toBe(false);
    }
  });

  it("a tier the card honours is logged on the message and on its TEXT_MESSAGE_START", async () => {
    const s = await session();
    await s.lists("adam", ALL);
    const threadId = newId();
    const res = await run("adam", s.headers, { threadId, tier: "plan" });
    expect(res.status).toBe(200);
    await validated(await frames(res), "tier run");
    expect(await tierOf(threadId, s.headers)).toEqual(["plan"]);
    const all = await frames(await connect(base, threadId, { mode: "run" }));
    const start = all.find((f) => f.event.type === "TEXT_MESSAGE_START" && f.event.role === "user");
    expect(start?.event.metadata).toMatchObject({ "vymalo.tier": "plan" });
  });

  it("each message names its own tier: a follow-up without one has none, and one with one has its own", async () => {
    const s = await session();
    await s.lists("adam", ALL);
    const threadId = newId();
    await frames(await run("adam", s.headers, { threadId, tier: "bypass" }));
    await waitForState(threadId, ["done"]);
    await frames(await run("adam", s.headers, { threadId, runId: "run-2", id: "m-2" }));
    await waitForState(threadId, ["done"]);
    await frames(
      await run("adam", s.headers, { threadId, runId: "run-3", id: "m-3", tier: "edits" }),
    );
    expect(await tierOf(threadId, s.headers)).toEqual(["bypass", undefined, "edits"]);
    const all = await frames(await connect(base, threadId, { mode: "run" }));
    const users = all.filter(
      (f) => f.event.type === "TEXT_MESSAGE_START" && f.event.role === "user",
    );
    expect(users.map((f) => (f.event.metadata as Record<string, unknown>)["vymalo.tier"])).toEqual([
      "bypass",
      undefined,
      "edits",
    ]);
  });

  it("null and an absent member mean none, and an agent that lists nothing runs as it always did", async () => {
    const s = await session();
    for (const tier of [undefined, null]) {
      const threadId = newId();
      const res = await run("reviewer", s.headers, { threadId, tier });
      expect(res.status).toBe(200);
      await frames(res);
      expect(await tierOf(threadId, s.headers)).toEqual([undefined]);
    }
  });

  it("is a 400 for anything but one of the four words, and nothing is written", async () => {
    const s = await session();
    await s.lists("adam", ALL);
    for (const bad of ["Plan", "yolo", "", " plan", 1, true, ["plan"], { tier: "plan" }]) {
      const threadId = newId();
      const problem = await problemOf(await run("adam", s.headers, { threadId, tier: bad }), 400);
      expect(problem.detail, JSON.stringify(bad)).toBe(
        "vymalo.tier must be one of plan, edits, auto, bypass",
      );
      await notThere(threadId, s.headers);
    }
  });

  it("is a 422 above the cap of the person's role, whatever the card says, and nothing is written", async () => {
    const s = await session("capped");
    await s.lists("adam", ALL);
    const threadId = newId();
    const problem = await problemOf(
      await run("adam", s.headers, { threadId, tier: "bypass" }),
      422,
    );
    expect(problem.detail).toBe("the tier 'bypass' is above what your role allows");
    await notThere(threadId, s.headers);
    // one more is above it, however low the card's default
    const above = newId();
    await problemOf(await run("adam", s.headers, { threadId: above, tier: "auto" }), 422);
    await notThere(above, s.headers);
    // up to the cap goes
    const ok = newId();
    const res = await run("adam", s.headers, { threadId: ok, tier: "edits" });
    expect(res.status).toBe(200);
    await frames(res);
    expect(await tierOf(ok, s.headers)).toEqual(["edits"]);
  });

  it("a capped person who names no tier is run at the highest the agent offers within the cap, never at its default", async () => {
    const s = await session("capped");
    await s.lists("adam", ALL);
    const threadId = newId();
    const res = await run("adam", s.headers, { threadId });
    expect(res.status).toBe(200);
    await frames(res);
    await s.settled(threadId, ["done"]);
    // and so is every message after it that names none
    await frames(await run("adam", s.headers, { threadId, runId: "run-2", id: "m-2" }));
    expect(await tierOf(threadId, s.headers)).toEqual(["edits", "edits"]);
    const all = await frames(await connect(base, threadId, { mode: "run", headers: s.headers }));
    const users = all.filter(
      (f) => f.event.type === "TEXT_MESSAGE_START" && f.event.role === "user",
    );
    expect(users.map((f) => (f.event.metadata as Record<string, unknown>)["vymalo.tier"])).toEqual([
      "edits",
      "edits",
    ]);
    // a card that skips the cap: the highest below it; the default below the cap: the default
    await s.lists("adam", { tiers: ["plan", "auto"], default: "auto" });
    const skipped = newId();
    await frames(await run("adam", s.headers, { threadId: skipped }));
    expect(await tierOf(skipped, s.headers)).toEqual(["plan"]);
    await s.lists("adam", { tiers: ["plan", "edits", "auto"], default: "plan" });
    const lowDefault = newId();
    await frames(await run("adam", s.headers, { threadId: lowDefault }));
    expect(await tierOf(lowDefault, s.headers)).toEqual(["plan"]);
  });

  it("a capped person and an agent with no tier within the cap is a 422, an agent that lists none runs as it always did, and a card that cannot be read is a 503", async () => {
    const s = await session("capped");
    await s.lists("adam", { tiers: ["auto", "bypass"], default: "auto" });
    const none = newId();
    const problem = await problemOf(await run("adam", s.headers, { threadId: none }), 422);
    expect(problem.detail).toBe("this agent has no tier your role allows");
    await notThere(none, s.headers);
    // the cap cannot be said to an agent that lists no extension: the message is the one it always was
    const plain = newId();
    const res = await run("reviewer", s.headers, { threadId: plain });
    expect(res.status).toBe(200);
    await frames(res);
    expect(await tierOf(plain, s.headers)).toEqual([undefined]);
    await s.lists("adam", "unreadable");
    const down = newId();
    const unreadable = await run("adam", s.headers, { threadId: down });
    await problemOf(unreadable, 503);
    await notThere(down, s.headers);
  });

  it("an answer to a blocked job continues the tier of the job, lowered to the card; a card without the extension refuses it", async () => {
    const s = await session();
    await s.lists("adam", ALL);
    const threadId = newId();
    await frames(
      await run("adam", s.headers, { threadId, text: "ask which branch", tier: "bypass" }),
    );
    await s.settled(threadId, ["blocked"]);
    await s.lists("adam", { tiers: ["plan", "edits"], default: "plan" });
    const answer = (runId: string) =>
      fetch(`${base}/agui/agents/adam`, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Accept: "text/event-stream",
          ...s.headers,
        },
        body: JSON.stringify({
          state: {},
          tools: [],
          context: [],
          forwardedProps: {},
          threadId,
          runId,
          messages: [],
          resume: [
            {
              interruptId: "int-3",
              status: "resolved",
              payload: { askId: "int-3", answers: [{ id: "answer", value: "main" }] },
            },
          ],
        }),
      });
    // the agent lists no tier at all any more: refused, nothing written
    await s.lists("adam", null);
    const gone = await answer("run-2");
    expect(gone.status).toBe(422);
    expect(((await gone.json()) as Problem).detail).toBe(
      "this agent no longer lists access tiers, so the tier 'bypass' of this chat cannot be kept: start a new chat",
    );
    expect(await tierOf(threadId, s.headers)).toEqual(["bypass"]);
    // it lists less: the answer goes under the highest it still honours, never above the choice
    await s.lists("adam", { tiers: ["plan", "edits"], default: "plan" });
    const ok = await answer("run-3");
    expect(ok.status).toBe(200);
    await frames(ok);
    expect(await tierOf(threadId, s.headers)).toEqual(["bypass", "edits"]);
  });

  it("is a 422 for a tier the live card does not honour, whether it lists nothing or not that tier", async () => {
    const s = await session();
    // lists nothing
    let threadId = newId();
    let problem = await problemOf(await run("adam", s.headers, { threadId, tier: "plan" }), 422);
    expect(problem.detail).toBe("this agent does not take the tier 'plan'");
    await notThere(threadId, s.headers);
    // lists some
    await s.lists("adam", { tiers: ["plan", "edits"], default: "edits" });
    threadId = newId();
    problem = await problemOf(await run("adam", s.headers, { threadId, tier: "auto" }), 422);
    expect(problem.detail).toBe("this agent does not take the tier 'auto'");
    await notThere(threadId, s.headers);
    // lists it badly: the same as not at all
    await s.lists("adam", { tiers: ["plan"], default: "auto" });
    threadId = newId();
    await problemOf(await run("adam", s.headers, { threadId, tier: "plan" }), 422);
    await notThere(threadId, s.headers);
  });

  it("a card that went away between the chip and the send is a 422 on a thread that exists, and the log is untouched", async () => {
    const s = await session();
    await s.lists("adam", ALL);
    const threadId = newId();
    await frames(await run("adam", s.headers, { threadId, tier: "edits" }));
    await s.settled(threadId, ["done"]);
    await s.lists("adam", { tiers: ["plan"], default: "plan" });
    await problemOf(
      await run("adam", s.headers, { threadId, runId: "run-2", id: "m-2", tier: "edits" }),
      422,
    );
    expect(await tierOf(threadId, s.headers)).toEqual(["edits"]);
  });

  it("an edit names its tier, or keeps that of the message it replaces, lowered to the cap and the card", async () => {
    const s = await session("user");
    await s.lists("adam", ALL);
    const edit = (parent: string, body: Record<string, unknown>) =>
      fetch(`${base}/api/threads/${parent}/fork`, {
        method: "POST",
        headers: { "Content-Type": "application/json", ...s.headers },
        body: JSON.stringify({ replace: 1, text: "echo instead", ...body }),
      });
    const forked = async (res: Response) => {
      expect(res.status).toBe(200);
      const fork = (await expectDocumented("/api/threads/{threadId}/fork", "post", res)) as {
        id: string;
      };
      return (await tierOf(fork.id, s.headers)).at(-1);
    };
    const parent = newId();
    await frames(await run("adam", s.headers, { threadId: parent, tier: "bypass" }));
    await s.settled(parent, ["done"]);
    // none named: the replaced message's tier; named: its own
    expect(await forked(await edit(parent, {}))).toBe("bypass");
    expect(await forked(await edit(parent, { tier: "plan" }))).toBe("plan");
    // the person's roles now cap at edits, and the card lists less: lowered, never raised
    await s.capsAt("edits");
    expect(await forked(await edit(parent, {}))).toBe("edits");
    await s.capsAt("none");
    await s.lists("adam", { tiers: ["plan", "auto"], default: "auto" });
    expect(await forked(await edit(parent, {}))).toBe("auto");
    // a message that named none stays plain
    const plain = newId();
    await s.lists("reviewer", null);
    await frames(await run("reviewer", s.headers, { threadId: plain }));
    await s.settled(plain, ["done"]);
    expect(await forked(await edit(plain, {}))).toBeUndefined();
  });

  it("an edit that cannot keep its tier, a tier above the cap and a tier that is no word are refused, and nothing is made", async () => {
    const s = await session("user");
    await s.lists("adam", ALL);
    const parent = newId();
    await frames(await run("adam", s.headers, { threadId: parent, tier: "edits" }));
    await s.settled(parent, ["done"]);
    const edit = (body: Record<string, unknown>) =>
      fetch(`${base}/api/threads/${parent}/fork`, {
        method: "POST",
        headers: { "Content-Type": "application/json", ...s.headers },
        body: JSON.stringify({ replace: 1, text: "echo instead", ...body }),
      });
    const refused = async (res: Response, status: number, detail: string) => {
      expect(res.status).toBe(status);
      const problem = (await expectDocumented(
        "/api/threads/{threadId}/fork",
        "post",
        res,
      )) as Problem;
      expect(problem.detail).toBe(detail);
    };
    await refused(
      await edit({ tier: "yolo" }),
      400,
      "vymalo.tier must be one of plan, edits, auto, bypass",
    );
    await refused(
      await fetch(`${base}/api/threads/${parent}/fork`, {
        method: "POST",
        headers: { "Content-Type": "application/json", ...s.headers },
        body: JSON.stringify({ after: 1, tier: "plan" }),
      }),
      400,
      "`text`, `messageId`, `tier` and `networkTier` go with `replace`",
    );
    await s.lists("adam", { tiers: ["plan"], default: "plan" });
    await refused(await edit({ tier: "auto" }), 422, "this agent does not take the tier 'auto'");
    await s.lists("adam", { tiers: ["auto", "bypass"], default: "auto" });
    await refused(
      await edit({}),
      422,
      "this agent has no tier at or below 'edits' any more, so the tier 'edits' of this chat cannot be kept: start a new chat",
    );
    await s.lists("adam", null);
    await refused(
      await edit({}),
      422,
      "this agent no longer lists access tiers, so the tier 'edits' of this chat cannot be kept: start a new chat",
    );
    await s.lists("adam", "unreadable");
    const down = await edit({});
    await refused(down, 503, "the card of the agent adam could not be read");
    const branches = await fetch(`${base}/api/threads/${parent}/branches`, { headers: s.headers });
    expect(((await branches.json()) as { points: unknown[] }).points).toEqual([]);
  });

  // `Retry-After` is not kept by a procedure: the refusal is `unavailable` and says why
  it("is unavailable when the card cannot be read, and nothing is written", async () => {
    const s = await session();
    await s.lists("adam", "unreadable");
    const threadId = newId();
    const res = await run("adam", s.headers, { threadId, tier: "plan" });
    const problem = await problemOf(res, 503);
    expect(problem.detail).toBe("the card of the agent adam could not be read");
    await notThere(threadId, s.headers);
    // a message that names no tier does not read the card
    const plain = await run("adam", s.headers, { threadId: newId() });
    expect(plain.status).toBe(200);
    await frames(plain);
  });
});

describe("the person's own list (ADR 0042) and deleting a thread (ADR 0043), as the mock does them", () => {
  type Problem = { title: string; status: number; detail?: string; code?: string };

  let sessions = 0;
  /**
   * A person of their own (`?user=`: a name no other test has) in a session of their own, so that the
   * list is theirs alone and an order can be asserted; `me` is the profile of their roles.
   */
  async function person(me: "user" | "read-only" | "admin" = "user") {
    const name = `rail-${++sessions}`;
    const user = `rail${sessions}@example.com`;
    expect((await post(`/__mock/config?me=${me}&user=${user}&session=${name}`)).status).toBe(204);
    return { user, headers: { Cookie: `mock-registry=${name}` } };
  }
  type Who = Awaited<ReturnType<typeof person>>;

  const send = (method: string, p: string, who: Who, body?: unknown) =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": "application/json", ...who.headers },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });

  /** A thread of `who`, run to its end; its title is its text. */
  async function threadOf(who: Who, text: string, agent = "adam"): Promise<string> {
    const threadId = newId();
    const res = await fetch(`${base}/agui/agents/${agent}`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Accept: "text/event-stream",
        ...who.headers,
      },
      body: JSON.stringify({
        threadId,
        runId: "run-1",
        messages: [{ id: "m-1", role: "user", content: text }],
      }),
    });
    expect(res.status).toBe(200);
    await frames(res);
    return threadId;
  }

  const list = async (who: Who, query = ""): Promise<Thread[]> => {
    const res = await send("GET", `/api/threads?limit=100${query}`, who);
    return (await expectDocumented("/api/threads", "get", res)) as Thread[];
  };
  const ids = async (who: Who, query = "") => (await list(who, query)).map((t) => t.id);

  const arrange = (who: Who, id: string, body: unknown) =>
    send("PATCH", `/api/threads/${id}/rail`, who, body);
  const arranged = async (who: Who, id: string, body: unknown): Promise<Thread> => {
    const res = await arrange(who, id, body);
    expect(res.status).toBe(200);
    return (await expectDocumented("/api/threads/{threadId}/rail", "patch", res)) as Thread;
  };
  const refused = async (res: Response, template: string, method: string, status: number) => {
    expect(res.status).toBe(refusalStatus(template, method, status));
    return (await expectDocumented(template, method, res)) as Problem;
  };

  /** Waits for a thread of `who` to stop working (a deleted one is `404`, and the tests that delete wait for this first). */
  async function settled(who: Who, id: string): Promise<void> {
    for (let i = 0; i < 300; i++) {
      const got = (await (await send("GET", `/api/threads/${id}`, who)).json()) as Thread;
      if (!["queued", "working", "verifying"].includes(got.state)) return;
      await new Promise((r) => setTimeout(r, 10));
    }
    throw new Error(`thread ${id} never settled`);
  }

  /** The thread `after` its first turn, made into a fork of `parent` as the web does it. */
  async function forkOf(who: Who, parent: string): Promise<Thread> {
    const log = (await (await send("GET", `/api/threads/${parent}/export`, who)).json()) as {
      events: { seq: number; kind: string }[];
    };
    const first = log.events.find((e) => e.kind === "user_message")?.seq ?? 1;
    const res = await send("POST", `/api/threads/${parent}/fork`, who, { after: first });
    expect(res.status).toBe(200);
    return (await expectDocumented("/api/threads/{threadId}/fork", "post", res)) as Thread;
  }

  it("getMe: the built-in roles hold thread.delete (no scope), a role that only reads does not", async () => {
    type Me = components["schemas"]["Me"];
    const held = async (me: "user" | "admin" | "read-only") => {
      const who = await person(me);
      const res = await send("GET", "/api/me", who);
      const got = (await expectDocumented("/api/me", "get", res)) as Me;
      return got.permissions.find((p) => p.permission === "thread.delete");
    };
    expect(await held("user")).toEqual({ permission: "thread.delete" });
    expect(await held("admin")).toEqual({ permission: "thread.delete" });
    expect(await held("read-only")).toBeUndefined();
  });

  it("the hook gives a session a person of its own with the profile's roles, and refuses what is not an e-mail", async () => {
    const who = await person("admin");
    const res = await send("GET", "/api/me", who);
    expect(await res.json()).toMatchObject({ user: who.user, email: who.user, roles: ["admin"] });
    expect((await post("/__mock/config?user=nobody&session=rail-bad")).status).toBe(400);
  });

  describe("listThreads with order=rail", () => {
    it("puts a new thread on top, and keeps `recent` as it was: newest first", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      const b = await threadOf(who, "echo b");
      const c = await threadOf(who, "echo c");
      expect(await ids(who, "&order=rail")).toEqual([c, b, a]);
      expect(await ids(who, "&order=recent")).toEqual([c, b, a]);
      expect(await ids(who)).toEqual([c, b, a]);
    });

    it("pins to the top of Pinned, unpins to the top of the rest", async () => {
      const who = await person();
      const [a, b, c, d] = [
        await threadOf(who, "echo a"),
        await threadOf(who, "echo b"),
        await threadOf(who, "echo c"),
        await threadOf(who, "echo d"),
      ] as [string, string, string, string];
      expect(await ids(who, "&order=rail")).toEqual([d, c, b, a]);
      const pinned = await arranged(who, a, { pinned: true });
      expect(pinned.pinned).toBe(true);
      expect(await ids(who, "&order=rail")).toEqual([a, d, c, b]);
      await arranged(who, c, { pinned: true });
      expect(await ids(who, "&order=rail")).toEqual([c, a, d, b]);
      const unpinned = await arranged(who, c, { pinned: false });
      expect(unpinned.pinned).toBeUndefined();
      // on top of the rest, not back where its age put it
      expect(await ids(who, "&order=rail")).toEqual([a, c, d, b]);
      // `recent` knows nothing of the arrangement
      expect(await ids(who, "&order=recent")).toEqual([d, c, b, a]);
    });

    it("says pinned, archived and nestedUnder on the thread itself, and a plain thread says none", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      const plain = (await (await send("GET", `/api/threads/${a}`, who)).json()) as Thread;
      expect(plain).not.toHaveProperty("pinned");
      expect(plain).not.toHaveProperty("archived");
      expect(plain).not.toHaveProperty("nestedUnder");
      await arranged(who, a, { pinned: true, archived: true });
      const res = await send("GET", `/api/threads/${a}`, who);
      const got = (await expectDocumented("/api/threads/{threadId}", "get", res)) as Thread;
      expect(got).toMatchObject({ pinned: true, archived: true });
    });

    it("lists the archived only with archived=only (or include, last), and unarchive keeps the place", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      const b = await threadOf(who, "echo b");
      const c = await threadOf(who, "echo c");
      await arranged(who, b, { archived: true });
      expect(await ids(who, "&order=rail")).toEqual([c, a]);
      expect(await ids(who, "&order=rail&archived=exclude")).toEqual([c, a]);
      expect(await ids(who, "&order=rail&archived=only")).toEqual([b]);
      expect(await ids(who, "&order=rail&archived=include")).toEqual([c, a, b]);
      expect(await ids(who, "&order=recent&archived=only")).toEqual([b]);
      const back = await arranged(who, b, { archived: false });
      expect(back.archived).toBeUndefined();
      expect(await ids(who, "&order=rail")).toEqual([c, b, a]);
    });

    it("orders the archived by when they were archived, newest first", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      const b = await threadOf(who, "echo b");
      const c = await threadOf(who, "echo c");
      await arranged(who, a, { archived: true });
      await arranged(who, c, { archived: true });
      await arranged(who, b, { archived: true });
      expect(await ids(who, "&order=rail&archived=only")).toEqual([b, c, a]);
    });

    it("counts the threads of the list's own level in `limit`, and `before` is the last of them", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      const b = await threadOf(who, "echo b");
      const c = await threadOf(who, "echo c");
      const kid = await forkOf(who, b);
      expect(await ids(who, "&order=rail")).toEqual([c, b, kid.id, a]);
      const first = await send("GET", "/api/threads?order=rail&limit=2", who);
      const page = (await expectDocumented("/api/threads", "get", first)) as Thread[];
      // two threads of the list's own level, and the fork that is under the second one
      expect(page.map((t) => t.id)).toEqual([c, b, kid.id]);
      const next = await send("GET", `/api/threads?order=rail&limit=2&before=${b}`, who);
      expect(((await next.json()) as Thread[]).map((t) => t.id)).toEqual([a]);
    });

    it("refuses an order or a filter it does not have with a documented 400", async () => {
      const who = await person();
      const bad = await send("GET", "/api/threads?order=hot", who);
      await refused(bad, "/api/threads", "get", 400);
      const worse = await send("GET", "/api/threads?archived=maybe", who);
      await refused(worse, "/api/threads", "get", 400);
    });
  });

  describe("a fork is nested under the thread the person sees", () => {
    it("lists a fork right under its parent, newest first, with nestedUnder", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      const b = await threadOf(who, "echo b");
      const first = await forkOf(who, a);
      const second = await forkOf(who, a);
      expect(first.nestedUnder).toBe(a);
      expect(await ids(who, "&order=rail")).toEqual([b, a, second.id, first.id]);
      // `recent` is flat and has no idea of nesting
      expect(await ids(who, "&order=recent")).toEqual([second.id, first.id, b, a]);
    });

    it("nests a fork of a fork under the same root", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      const kid = await forkOf(who, a);
      const grandkid = await forkOf(who, kid.id);
      expect(grandkid.nestedUnder).toBe(a);
    });

    it("cannot pin or place a nested thread (422 nested_row), and says so with the code", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      const b = await threadOf(who, "echo b");
      const kid = await forkOf(who, a);
      for (const body of [{ pinned: true }, { place: "top" }, { place: { before: b } }]) {
        const problem = await refused(
          await arrange(who, kid.id, body),
          "/api/threads/{threadId}/rail",
          "patch",
          422,
        );
        expect(problem.code).toBe("nested_row");
      }
      // it can be archived on its own: it shows in Archived, and the parent's block loses it
      await arranged(who, kid.id, { archived: true });
      expect(await ids(who, "&order=rail")).toEqual([b, a]);
      expect(await ids(who, "&order=rail&archived=only")).toEqual([kid.id]);
      const back = await arranged(who, kid.id, { archived: false });
      expect(back.nestedUnder).toBe(a);
      expect(await ids(who, "&order=rail")).toEqual([b, a, kid.id]);
    });

    it("ejects a thread right after the block it left, forkedFrom untouched", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      const b = await threadOf(who, "echo b");
      const kid = await forkOf(who, b);
      expect(await ids(who, "&order=rail")).toEqual([b, kid.id, a]);
      const out = await arranged(who, kid.id, { nested: false });
      expect(out.nestedUnder).toBeUndefined();
      expect(out.forkedFrom).toMatchObject({ threadId: b, kind: "fork" });
      expect(await ids(who, "&order=rail")).toEqual([b, kid.id, a]);
      // now it is a row of its own: it can be pinned
      await arranged(who, kid.id, { pinned: true });
      expect(await ids(who, "&order=rail")).toEqual([kid.id, b, a]);
    });

    it("ejects to the top of the rest when the block it left is pinned", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      const b = await threadOf(who, "echo b");
      const kid = await forkOf(who, a);
      await arranged(who, a, { pinned: true });
      expect(await ids(who, "&order=rail")).toEqual([a, kid.id, b]);
      await arranged(who, kid.id, { nested: false });
      expect(await ids(who, "&order=rail")).toEqual([a, kid.id, b]);
      const out = (await list(who, "&order=rail")).find((t) => t.id === kid.id);
      expect(out?.pinned).toBeUndefined();
      expect(out?.nestedUnder).toBeUndefined();
    });
  });

  describe("arrangeThread", () => {
    it("places by an anchor: top, before, after; the server makes the rank", async () => {
      const who = await person();
      const [a, b, c, d] = [
        await threadOf(who, "echo a"),
        await threadOf(who, "echo b"),
        await threadOf(who, "echo c"),
        await threadOf(who, "echo d"),
      ] as [string, string, string, string];
      expect(await ids(who, "&order=rail")).toEqual([d, c, b, a]);
      await arranged(who, a, { place: "top" });
      expect(await ids(who, "&order=rail")).toEqual([a, d, c, b]);
      await arranged(who, a, { place: { after: c } });
      expect(await ids(who, "&order=rail")).toEqual([d, c, a, b]);
      await arranged(who, b, { place: { before: d } });
      expect(await ids(who, "&order=rail")).toEqual([b, d, c, a]);
      // a place the thread has already: nothing changes
      await arranged(who, b, { place: "top" });
      expect(await ids(who, "&order=rail")).toEqual([b, d, c, a]);
    });

    it("is 422 bad_anchor for an anchor that is gone, archived, itself, nested or another person's", async () => {
      const who = await person();
      const other = await person();
      const a = await threadOf(who, "echo a");
      const b = await threadOf(who, "echo b");
      const archived = await threadOf(who, "echo archived");
      await arranged(who, archived, { archived: true });
      const kid = await forkOf(who, b);
      const theirs = await threadOf(other, "echo theirs");
      for (const anchor of [newId(), archived, a, kid.id, theirs]) {
        const problem = await refused(
          await arrange(who, a, { place: { before: anchor } }),
          "/api/threads/{threadId}/rail",
          "patch",
          422,
        );
        expect(problem.code, `anchor ${anchor}`).toBe("bad_anchor");
      }
    });

    it("refuses a body that is not an arrangement: 400, and `nested: true` is a 422 with no code", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      for (const body of [{}, { colour: "red" }, { pinned: "yes" }, { place: "middle" }, []]) {
        await refused(await arrange(who, a, body), "/api/threads/{threadId}/rail", "patch", 400);
      }
      const problem = await refused(
        await arrange(who, a, { nested: true }),
        "/api/threads/{threadId}/rail",
        "patch",
        422,
      );
      expect(problem.code).toBeUndefined();
    });

    it("needs thread.read and the thread to be the caller's: 404 for another's, 403 for a role without thread.read", async () => {
      const who = await person();
      const other = await person();
      const a = await threadOf(who, "echo a");
      await refused(
        await arrange(other, a, { pinned: true }),
        "/api/threads/{threadId}/rail",
        "patch",
        404,
      );
      await refused(
        await arrange(who, newId(), { pinned: true }),
        "/api/threads/{threadId}/rail",
        "patch",
        404,
      );
      const none = `rail-none-${++sessions}`;
      expect((await post(`/__mock/config?me=no-access&session=${none}`)).status).toBe(204);
      const res = await fetch(`${base}/api/threads/${a}/rail`, {
        method: "PATCH",
        headers: { "Content-Type": "application/json", Cookie: `mock-registry=${none}` },
        body: JSON.stringify({ pinned: true }),
      });
      const problem = await refused(res, "/api/threads/{threadId}/rail", "patch", 403);
      expect(problem.code).toBe("no_access");
    });

    it("is allowed to a role that reads and does not write (it changes nothing in the conversation)", async () => {
      const viewer = await person("read-only");
      const handed = await person();
      const a = await threadOf(handed, "echo a");
      expect((await post(`/__mock/owner?thread=${a}&owner=${viewer.user}`)).status).toBe(204);
      const got = await arranged(viewer, a, { pinned: true });
      expect(got.pinned).toBe(true);
    });
  });

  describe("deleteThread", () => {
    it("erases a finished thread: 204, then 404 for the thread, its export, and a second delete", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      const b = await threadOf(who, "echo b");
      const res = await send("DELETE", `/api/threads/${a}`, who);
      expect(res.status).toBe(200);
      await expectDocumented("/api/threads/{threadId}", "delete", res);
      expect(await ids(who, "&order=rail")).toEqual([b]);
      expect((await send("GET", `/api/threads/${a}`, who)).status).toBe(404);
      expect((await send("GET", `/api/threads/${a}/export`, who)).status).toBe(404);
      const again = await send("DELETE", `/api/threads/${a}`, who);
      await refused(again, "/api/threads/{threadId}", "delete", 404);
    });

    it("refuses a thread that works with 409 thread_active, and takes it once it has stopped", async () => {
      const who = await person();
      const started = newId();
      const res = await fetch(`${base}/agui/agents/reviewer`, {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          Accept: "text/event-stream",
          ...who.headers,
        },
        body: JSON.stringify({
          threadId: started,
          runId: "run-1",
          messages: [{ id: "m-1", role: "user", content: "slow task" }],
        }),
      });
      expect(res.status).toBe(200);
      await frames(res, (f) => f.event.type === "RUN_STARTED");
      const waiting = async (states: Thread["state"][]) => {
        for (let i = 0; i < 300; i++) {
          const got = (await (await send("GET", `/api/threads/${started}`, who)).json()) as Thread;
          if (states.includes(got.state)) return got;
          await new Promise((r) => setTimeout(r, 10));
        }
        throw new Error(`never ${states.join("|")}`);
      };
      await waiting(["working"]);
      const busy = await refused(
        await send("DELETE", `/api/threads/${started}`, who),
        "/api/threads/{threadId}",
        "delete",
        409,
      );
      expect(busy.code).toBe("thread_active");
      // nothing was deleted
      expect((await send("GET", `/api/threads/${started}`, who)).status).toBe(200);
      expect((await send("POST", `/api/threads/${started}/cancel`, who)).status).toBe(200);
      await waiting(["cancelled"]);
      expect((await send("DELETE", `/api/threads/${started}`, who)).status).toBe(200);
    });

    it("is another person's 404, and a role without thread.delete a 403 whatever the id", async () => {
      const who = await person();
      const other = await person();
      const viewer = await person("read-only");
      const a = await threadOf(who, "echo a");
      await refused(
        await send("DELETE", `/api/threads/${a}`, other),
        "/api/threads/{threadId}",
        "delete",
        404,
      );
      expect((await post(`/__mock/owner?thread=${a}&owner=${viewer.user}`)).status).toBe(204);
      const denied = await refused(
        await send("DELETE", `/api/threads/${a}`, viewer),
        "/api/threads/{threadId}",
        "delete",
        403,
      );
      expect(denied.code).toBe("forbidden");
      const unknown = await refused(
        await send("DELETE", `/api/threads/${newId()}`, viewer),
        "/api/threads/{threadId}",
        "delete",
        403,
      );
      expect(unknown.code).toBe("forbidden");
      // it was not deleted
      expect((await send("GET", `/api/threads/${a}`, viewer)).status).toBe(200);
    });

    it("deletes the threads made from it by an edit, and keeps a fork whole in the place of its parent", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      const b = await threadOf(who, "echo b");
      const kid = await forkOf(who, a);
      await arranged(who, a, { pinned: true });
      const edited = await send("POST", `/api/threads/${a}/fork`, who, {
        replace: 1,
        text: "echo edited",
        messageId: "edit-1",
      });
      expect(edited.status).toBe(200);
      const edit = (await edited.json()) as Thread;
      await settled(who, edit.id);
      expect(await ids(who, "&order=rail")).toEqual([a, kid.id, b]);
      expect((await send("DELETE", `/api/threads/${a}`, who)).status).toBe(200);
      // the edit went with it
      expect((await send("GET", `/api/threads/${edit.id}`, who)).status).toBe(404);
      // the fork stands alone, where its parent was: pinned, top of the list
      const rows = await list(who, "&order=rail");
      expect(rows.map((t) => t.id)).toEqual([kid.id, b]);
      const kept = rows[0] as Thread;
      expect(kept.pinned).toBe(true);
      expect(kept.nestedUnder).toBeUndefined();
      expect(kept.forkedFrom).toMatchObject({ kind: "fork" });
      expect(kept.forkedFrom?.threadId).toBeUndefined();
    });

    it("takes the open streams of the thread with it: a connect is then a 404", async () => {
      const who = await person();
      const a = await threadOf(who, "echo a");
      expect((await send("DELETE", `/api/threads/${a}`, who)).status).toBe(200);
      const res = await fetch(`${base}/agui/threads/${a}/connect`, {
        headers: { Accept: "text/event-stream", ...who.headers },
      });
      expect(res.status).toBe(404);
    });
  });
});

describe("people's own MCP servers (ADR 0046), as the mock does them", () => {
  type Own = components["schemas"]["UserToolServer"];
  type Listing = components["schemas"]["UserToolServers"];
  type ToolServer = components["schemas"]["ToolServer"];
  type Authorization = components["schemas"]["UserToolAuthorization"];
  type Problem = { title: string; status: number; detail?: string; code?: string };

  const LIST = "/api/user-tool-servers";
  const ONE = "/api/user-tool-servers/{serverId}";
  const AUTHORIZE = "/api/user-tool-servers/{serverId}/authorize";
  const CALLBACK = "/api/user-tool-servers/oauth/callback";
  /** A token of the shape a person pastes: it must be in no answer, whatever the answer. */
  const SECRET = "tok-9f3a-this-is-a-secret-value";

  let sessions = 0;
  /** A session of its own, as the web carries it (a cookie): who it is, and the deployment's rules for the servers. */
  async function session(me = "tool-maker", rules: Record<string, unknown> = {}) {
    const name = `user-tools-${++sessions}`;
    expect((await post(`/__mock/config?me=${me}&session=${name}`)).status).toBe(204);
    if (Object.keys(rules).length > 0) {
      expect((await post(`/__mock/user-tools?session=${name}`, rules)).status).toBe(204);
    }
    return { Cookie: `mock-registry=${name}` };
  }
  const nameOf = (who: Record<string, string>) => who.Cookie?.split("=")[1] ?? "";
  const rules = async (who: Record<string, string>, body: unknown) =>
    expect((await post(`/__mock/user-tools?session=${nameOf(who)}`, body)).status).toBe(204);
  const send = (method: string, p: string, headers: Record<string, string>, body?: unknown) =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": "application/json", ...headers },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
  /** Every `code` the mock answered, with the operation: the contract must name each (`Problem.code` is a free string). */
  const answered: { template: string; method: string; code: string }[] = [];
  /** The answer is documented, the problem has the code, and nothing a person typed is in it. */
  const problemOf = async (
    template: string,
    method: string,
    res: Response,
    status: number,
    code?: string,
  ): Promise<Problem> => {
    expect(res.status).toBe(status);
    expect(await res.clone().text()).not.toContain(SECRET);
    const body = (await expectDocumented(template, method, res)) as Problem;
    expect(body.code).toBe(code);
    if (body.code) answered.push({ template, method, code: body.code });
    return body;
  };
  /** Adds a server; the answer is documented and the secret is not in it. */
  async function add(headers: Record<string, string>, body: unknown): Promise<Own> {
    const res = await send("POST", LIST, headers, body);
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    expect(await res.clone().text()).not.toContain(SECRET);
    return (await expectDocumented(LIST, "post", res)) as Own;
  }
  const listing = async (headers: Record<string, string>): Promise<Listing> => {
    const res = await send("GET", LIST, headers);
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    expect(await res.clone().text()).not.toContain(SECRET);
    return (await expectDocumented(LIST, "get", res)) as Listing;
  };
  const bearer = (name: string, url = "https://mcp.example.com/mcp") => ({
    name,
    url,
    auth: { kind: "bearer" },
    secret: SECRET,
  });
  const oauth = (name: string, url = "https://oauth.example.com/mcp") => ({
    name,
    url,
    auth: { kind: "oauth2", scopes: ["read"] },
  });
  const plain = (name: string, url = "https://a.example.com/mcp") => ({
    name,
    url,
    auth: { kind: "none" },
  });

  /** The headers every page of the callback has (`finishUserToolAuthorization`, ADR 0046, slice 4c), and that it is a page. */
  const CALLBACK_HEADERS: Record<string, string> = {
    "content-security-policy":
      "default-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
    "referrer-policy": "no-referrer",
    "cache-control": "no-store",
    "x-content-type-options": "nosniff",
    "x-frame-options": "DENY",
    "x-robots-tag": "noindex, nofollow",
  };

  /** Asserts a page of the callback is the one the documentation gives for `status`: its headers, and fixed words. */
  async function expectPage(res: Response, status: number): Promise<string> {
    expect(res.status).toBe(status);
    expect(res.headers.get("content-type")).toContain("text/html");
    for (const [name, value] of Object.entries(CALLBACK_HEADERS)) {
      expect(res.headers.get(name), name).toBe(value);
    }
    return res.text();
  }

  it("listUserToolServers: empty, the limit and the kinds a deployment accepts, never cached, and readable without the permission", async () => {
    const own = await listing(await session());
    expect(own).toEqual({ servers: [], limit: 8, kinds: ["none", "bearer", "api_key", "oauth2"] });
    // a deployment that keeps no credentials takes `none` alone
    expect((await listing(await session("tool-maker", { credentials: false }))).kinds).toEqual([
      "none",
    ]);
    // reading needs no `tools.user.add`: the built-in `user` role has none and still reads
    expect((await listing(await session("user"))).servers).toEqual([]);
    // a person whose roles grant nothing is refused by the identity layer's own answer
    const nobody = await session("no-access");
    await problemOf(LIST, "get", await send("GET", LIST, nobody), 403, "no_access");
  });

  it("every route of the feature is a 404 in a deployment that has it off", async () => {
    const off = await session("tool-maker", { enabled: false });
    await problemOf(LIST, "get", await send("GET", LIST, off), 404);
    await problemOf(LIST, "post", await send("POST", LIST, off, bearer("A")), 404);
    await problemOf(ONE, "delete", await send("DELETE", `${LIST}/u-abcdefghij`, off), 404);
    await problemOf(
      AUTHORIZE,
      "post",
      await send("POST", `${LIST}/u-abcdefghij/authorize`, off),
      404,
    );
    // the deployment's own list is what it was
    const res = await send("GET", "/api/tool-servers", off);
    const list = (await expectDocumented("/api/tool-servers", "get", res)) as ToolServer[];
    expect(list.every((s) => s.own === undefined)).toBe(true);
  });

  it("createUserToolServer: each kind, sorted by name, the secret kept nowhere, the ninth refused", async () => {
    const who = await session();
    const none = await add(who, plain("Zed", "https://zed.example.com/mcp"));
    expect(none).toMatchObject({
      own: true,
      status: "ready",
      state: "connected",
      hasCredential: false,
    });
    expect(none.id).toMatch(/^u-[a-z0-9]{10}$/);
    const key = await add(who, {
      name: "Key",
      url: "https://key.example.com/mcp",
      auth: { kind: "api_key", header: "X-Api-Key" },
      secret: SECRET,
    });
    expect(key).toMatchObject({ status: "ready", state: "connected", hasCredential: true });
    expect(key.auth).toEqual({ kind: "api_key", header: "X-Api-Key" });
    expect(await add(who, bearer("Bear"))).toMatchObject({ status: "ready", hasCredential: true });
    const flow = await add(who, oauth("Auth"));
    expect(flow).toMatchObject({
      status: "needs_auth",
      reason: "not_connected",
      state: "added",
      hasCredential: false,
    });
    expect(flow.auth).toEqual({ kind: "oauth2", scopes: ["read"] });
    // sorted by name, and every answer is the listing's
    expect((await listing(who)).servers.map((s) => s.name)).toEqual(["Auth", "Bear", "Key", "Zed"]);
    // another person (session) holds none of them
    expect((await listing(await session())).servers).toEqual([]);
    // up to eight, and the ninth is refused with its code, nothing written
    for (let i = 0; i < 4; i++) {
      await add(who, bearer(`More ${i}`, `https://more${i}.example.com/mcp`));
    }
    const ninth = await send("POST", LIST, who, bearer("Ninth"));
    const body = await problemOf(LIST, "post", ninth, 409, "too_many_servers");
    expect(body.detail).toContain("8");
    expect((await listing(who)).servers).toHaveLength(8);
  });

  it("createUserToolServer refuses before it writes: the permission, the values, the address, a deployment without credentials", async () => {
    const who = await session();
    // a role without `tools.user.add` (the built-in `user`)
    const user = await session("user");
    await problemOf(LIST, "post", await send("POST", LIST, user, bearer("A")), 403, "forbidden");
    // values: each is a 400 that quotes nothing
    const url = "https://a.example.com/mcp";
    const bad: unknown[] = [
      { ...bearer("A"), secret: "short" },
      { ...bearer("A"), secret: ` ${SECRET}` },
      { name: "A", url, auth: { kind: "bearer" } },
      { name: "A", url, auth: { kind: "none" }, secret: SECRET },
      { name: "A", url, auth: { kind: "api_key", header: "Authorization" }, secret: SECRET },
      { name: "A", url, auth: { kind: "api_key", header: "Mcp-Session" }, secret: SECRET },
      { name: "A", url: "http://a.example.com/mcp", auth: { kind: "none" } },
      { name: "A", url: "https://user:pass@a.example.com/mcp", auth: { kind: "none" } },
      { name: "A", url: "https://a.example.com/mcp?token=1", auth: { kind: "none" } },
      { name: "  ", url, auth: { kind: "none" } },
      { name: "two\nlines", url, auth: { kind: "none" } },
      // (a member the type does not name, `extra`, is dropped: it is no longer refused, and is never echoed)
    ];
    for (const body of bad) {
      const problem = await problemOf(LIST, "post", await send("POST", LIST, who, body), 400);
      expect(problem.detail ?? "").not.toContain("extra");
    }
    expect((await send("POST", LIST, who, undefined)).status).toBe(400);
    // an address the guard refuses is `url_refused`, with the reason for a person and no address in it
    for (const refused of [
      "https://localhost/mcp",
      "https://127.0.0.1/mcp",
      "https://10.1.2.3/mcp",
      "https://192.168.0.9/mcp",
      "https://169.254.169.254/mcp",
      "https://db.internal/mcp",
    ]) {
      const problem = await problemOf(
        LIST,
        "post",
        await send("POST", LIST, who, bearer("A", refused)),
        400,
        "url_refused",
      );
      expect(problem.detail).not.toMatch(/\d+\.\d+\.\d+\.\d+|localhost|internal/);
    }
    expect((await listing(who)).servers).toEqual([]);
    // a deployment that keeps no credentials: only `none`
    const keeps = await session("tool-maker", { credentials: false });
    await problemOf(
      LIST,
      "post",
      await send("POST", LIST, keeps, bearer("A")),
      422,
      "credentials_not_kept",
    );
    expect((await add(keeps, plain("A"))).status).toBe("ready");
  });

  it("updateUserToolServer: a rename keeps the credential, a re-key reconnects, a move forgets it, a stale revision is a 409, nothing that differs writes nothing", async () => {
    const who = await session();
    const server = await add(who, bearer("Bear"));
    const patch = (body: unknown, id = server.id) => send("PATCH", `${LIST}/${id}`, who, body);
    const changed = async (body: unknown) =>
      (await expectDocumented(ONE, "patch", await patch(body))) as Own;
    // a rename
    const renamed = await changed({ name: " Renamed ", revision: server.revision });
    expect(renamed).toMatchObject({ name: "Renamed", state: "connected", hasCredential: true });
    expect(renamed.revision).not.toBe(server.revision);
    // the old revision is stale, and the answer says what to do; nothing is written
    const stale = await problemOf(
      ONE,
      "patch",
      await patch({ name: "Again", revision: server.revision }),
      409,
      "stale_revision",
    );
    expect(stale.detail).toContain("read it again");
    expect((await listing(who)).servers[0]?.name).toBe("Renamed");
    // a move forgets the credential: `added`, needs a key again
    const moved = await changed({
      url: "https://moved.example.com/mcp",
      revision: renamed.revision,
    });
    expect(moved).toMatchObject({
      status: "needs_auth",
      reason: "not_connected",
      state: "added",
      hasCredential: false,
    });
    // a new key reconnects it (nothing else is needed)
    const rekeyed = await changed({ secret: SECRET, revision: moved.revision });
    expect(rekeyed).toMatchObject({ status: "ready", state: "connected", hasCredential: true });
    // a grant that ended is `needs_auth` / `reauthorize`, and a new key brings it back
    await rules(who, { mark: { name: "Renamed", state: "needs_reauth" } });
    const ended = (await listing(who)).servers[0] as Own;
    expect(ended).toMatchObject({
      status: "needs_auth",
      reason: "reauthorize",
      state: "needs_reauth",
    });
    const back = await changed({ secret: SECRET, revision: ended.revision });
    expect(back.status).toBe("ready");
    // nothing that differs: nothing is written, the revision stays
    expect((await changed({ name: "Renamed" })).revision).toBe(back.revision);
    // without a revision the change is made to the server as it is now
    const free = await changed({ name: "Free" });
    expect(free.name).toBe("Free");
    // refusals: nothing named, a secret for a kind that takes none, a refused address, another person's server
    await problemOf(ONE, "patch", await patch({ revision: free.revision }), 400);
    await problemOf(ONE, "patch", await patch({ url: "https://10.0.0.1/mcp" }), 400, "url_refused");
    await problemOf(ONE, "patch", await patch({ auth: { kind: "none" }, secret: SECRET }), 400);
    await problemOf(ONE, "patch", await patch({ name: "X" }, "u-aaaaaaaaaa"), 404);
    const other = await session();
    const theirs = await send("PATCH", `${LIST}/${server.id}`, other, { name: "Mine now" });
    await problemOf(ONE, "patch", theirs, 404);
    // a role without the permission cannot change it
    const user = await session("user");
    const denied = await send("PATCH", `${LIST}/${server.id}`, user, { name: "Y" });
    await problemOf(ONE, "patch", denied, 403, "forbidden");
    expect((await listing(who)).servers).toHaveLength(1);
  });

  it("updateUserToolServer in a deployment that keeps no credentials: a change that needs the broker is a 422", async () => {
    const who = await session();
    const server = await add(who, bearer("Bear"));
    await rules(who, { credentials: false });
    const move = await send("PATCH", `${LIST}/${server.id}`, who, {
      url: "https://moved.example.com/mcp",
    });
    await problemOf(ONE, "patch", move, 422, "credentials_not_kept");
    // it is `unavailable` to its owner meanwhile, and a rename still works
    expect((await listing(who)).servers[0]).toMatchObject({
      status: "unavailable",
      reason: "broker_down",
    });
    const renamed = await send("PATCH", `${LIST}/${server.id}`, who, { name: "Renamed" });
    expect(renamed.status).toBe(200);
  });

  it("deleteUserToolServer needs no permission and a second delete is a 404", async () => {
    const who = await session();
    const server = await add(who, bearer("Bear"));
    // the permission is taken away: the server is `unavailable` / `not_permitted`, and can still be deleted
    expect((await post(`/__mock/config?me=user&session=${nameOf(who)}`)).status).toBe(204);
    expect((await listing(who)).servers[0]).toMatchObject({
      status: "unavailable",
      reason: "not_permitted",
    });
    const gone = await send("DELETE", `${LIST}/${server.id}`, who);
    expect(gone.status).toBe(200);
    expect(await expectDocumented(ONE, "delete", gone)).toBeUndefined();
    expect((await listing(who)).servers).toEqual([]);
    await problemOf(ONE, "delete", await send("DELETE", `${LIST}/${server.id}`, who), 404);
  });

  it("deleteUserToolServer with a revision deletes only a server still at it, and a stale one is a 409 that keeps it", async () => {
    const who = await session();
    const server = await add(who, bearer("Bear"));
    const patched = await send("PATCH", `${LIST}/${server.id}`, who, { name: "Bear 2" });
    const second = ((await patched.json()) as { revision: string }).revision;
    expect(second).not.toBe(server.revision);
    // the revision the first read gave is stale: the existing refusal, and nothing is removed
    await problemOf(
      ONE,
      "delete",
      await send("DELETE", `${LIST}/${server.id}?revision=${server.revision}`, who),
      409,
      "stale_revision",
    );
    expect((await listing(who)).servers).toHaveLength(1);
    // a revision that is not the digits of a listing is a 400
    await problemOf(
      ONE,
      "delete",
      await send("DELETE", `${LIST}/${server.id}?revision=x`, who),
      400,
    );
    // another person's server is a 404 whatever the revision
    const other = await session();
    await problemOf(
      ONE,
      "delete",
      await send("DELETE", `${LIST}/${server.id}?revision=${second}`, other),
      404,
    );
    // the current revision deletes
    const gone = await send("DELETE", `${LIST}/${server.id}?revision=${second}`, who);
    expect(gone.status).toBe(200);
    expect(await expectDocumented(ONE, "delete", gone)).toBeUndefined();
    expect((await listing(who)).servers).toEqual([]);
    // without a revision it is what it was
    const plain = await add(who, bearer("Plain"));
    expect((await send("DELETE", `${LIST}/${plain.id}`, who)).status).toBe(200);
  });

  it("getConfig says whether people's own servers are on, per deployment", async () => {
    const on = await session();
    const res = await send("GET", "/api/config", on);
    const config = (await expectDocumented("/api/config", "get", res)) as {
      userToolServers?: { enabled: boolean };
    };
    expect(config.userToolServers).toEqual({ enabled: true });
    const off = await session("tool-maker", { enabled: false });
    const none = (await expectDocumented(
      "/api/config",
      "get",
      await send("GET", "/api/config", off),
    )) as { userToolServers?: { enabled: boolean } };
    expect(none.userToolServers).toEqual({ enabled: false });
    // the routes are what it says
    await problemOf(LIST, "get", await send("GET", LIST, off), 404);
  });

  it("listToolServers has the person's own servers after the deployment's, with their status; the deployment's have none", async () => {
    const who = await session();
    const ready = await add(who, bearer("Beta"));
    const waiting = await add(who, oauth("Alpha"));
    const res = await send("GET", "/api/tool-servers", who);
    const list = (await expectDocumented("/api/tool-servers", "get", res)) as ToolServer[];
    expect(list.map((s) => s.id)).toEqual(["websearch", "github", "docs", waiting.id, ready.id]);
    expect(list.slice(0, 3).every((s) => s.own === undefined && s.status === undefined)).toBe(true);
    expect(list[3]).toEqual({
      id: waiting.id,
      name: "Alpha",
      own: true,
      status: "needs_auth",
      reason: "not_connected",
      authKind: "oauth2",
    });
    expect(list[4]).toEqual({
      id: ready.id,
      name: "Beta",
      own: true,
      status: "ready",
      authKind: "bearer",
    });
    // the deployment's servers have no kind: it is the person's own definition's
    expect(list.slice(0, 3).every((s) => s.authKind === undefined)).toBe(true);
    // no URL, header or credential of a person's server is in it
    expect(JSON.stringify(list)).not.toMatch(/example\.com|X-Api-Key|secret/i);
  });

  it("putThreadTools attaches a person's `ready` server for any agent, and refuses one that is not, by code", async () => {
    const who = await session();
    const ready = await add(who, bearer("Beta"));
    const waiting = await add(who, oauth("Alpha"));
    const threadId = newId();
    const run = await fetch(`${base}/agui/agents/reviewer`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "text/event-stream", ...who },
      body: JSON.stringify({
        state: {},
        tools: [],
        context: [],
        forwardedProps: {},
        threadId,
        runId: "run-1",
        messages: [{ id: "m-1", role: "user", content: "echo tools" }],
      }),
    });
    expect(run.status).toBe(200);
    await frames(run);
    const TOOLS = "/api/threads/{threadId}/tools";
    const put = (servers: string[]) =>
      send("PUT", `/api/threads/${threadId}/tools`, who, { servers });
    // a person's server has no `agents` list: the reviewer may have it
    expect((await put([ready.id])).status).toBe(200);
    // a call to action
    const needs = await problemOf(
      TOOLS,
      "put",
      await put([ready.id, waiting.id]),
      422,
      "tool_server_needs_auth",
    );
    expect(needs.detail).toContain(waiting.id);
    // a cause that clears by itself: today's lists refuse the address. The server the thread has is not checked again
    await rules(who, { denyHosts: ["mcp.example.com"] });
    expect((await put([ready.id])).status).toBe(200);
    const other = await add(who, bearer("Gamma", "https://gamma.example.com/mcp"));
    await rules(who, { denyHosts: ["gamma.example.com"] });
    await problemOf(TOOLS, "put", await put([ready.id, other.id]), 422, "tool_server_unavailable");
    // an id that is not the person's and not the deployment's is not offered, with no code
    await problemOf(TOOLS, "put", await put(["u-aaaaaaaaaa"]), 422);
  });

  it("authorizeUserToolServer: where to send the person, the issuer to show first, one flow at a time, and its refusals", async () => {
    const who = await session("tool-maker", { issuer: "https://login.stranger.example" });
    const server = await add(who, oauth("Alpha"));
    const res = await send("POST", `${LIST}/${server.id}/authorize`, who);
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    const flow = (await expectDocumented(AUTHORIZE, "post", res)) as Authorization;
    expect(flow.issuer).toBe("https://login.stranger.example");
    const first = new URL(flow.authorizeUrl).searchParams.get("state") ?? "";
    expect(first).not.toBe("");
    expect(new Date(flow.expiresAt).getTime()).toBeGreaterThan(Date.now());
    // the server is written nothing
    expect((await listing(who)).servers[0]).toMatchObject({
      status: "needs_auth",
      revision: server.revision,
    });
    // a later call ends the earlier flow: its state is no longer one
    const again = await send("POST", `${LIST}/${server.id}/authorize`, who);
    const second = (await again.json()) as Authorization;
    await expectPage(await fetch(`${base}${CALLBACK}?code=c&state=${first}`), 400);
    expect(new URL(second.authorizeUrl).searchParams.get("state")).not.toBe(first);
    // a server that is not oauth2, another person's, or unknown is one 404
    const token = await add(who, bearer("Beta"));
    await problemOf(
      AUTHORIZE,
      "post",
      await send("POST", `${LIST}/${token.id}/authorize`, who),
      404,
    );
    const strangers = await send("POST", `${LIST}/${server.id}/authorize`, await session());
    await problemOf(AUTHORIZE, "post", strangers, 404);
    // no permission: 403 `forbidden`
    const user = await send("POST", `${LIST}/${server.id}/authorize`, await session("user"));
    await problemOf(AUTHORIZE, "post", user, 403, "forbidden");
    // the deployment's refusals, each with its code
    for (const [rule, status] of [
      ["egress_refused", 422],
      ["oauth_not_configured", 422],
      ["authorization_unavailable", 503],
    ] as const) {
      await rules(who, { authorize: rule });
      const refused = await send("POST", `${LIST}/${server.id}/authorize`, who);
      await problemOf(AUTHORIZE, "post", refused, status, rule);
    }
    // ten calls a minute: the eleventh is a 429 (its `Retry-After` is not kept by a procedure)
    const limited = await session();
    const only = await add(limited, oauth("Alpha"));
    let last: Response | undefined;
    for (let i = 0; i < 11; i++) last = await send("POST", `${LIST}/${only.id}/authorize`, limited);
    await problemOf(AUTHORIZE, "post", last as Response, 429, "rate_limited");
  });

  it("the callback connects the server for the state alone, once, with a page of fixed words; a decline or a reused state changes nothing", async () => {
    const who = await session();
    const server = await add(who, oauth("Alpha"));
    const authorize = async () => {
      const res = await send("POST", `${LIST}/${server.id}/authorize`, who);
      return (await res.json()) as Authorization;
    };
    // the consent page's stand-in sends the browser to the callback, which carries no session at all
    const done = await authorize();
    const approved = await fetch(done.authorizeUrl, { redirect: "manual" });
    expect(approved.status).toBe(302);
    const where = approved.headers.get("location") ?? "";
    expect(where.startsWith(CALLBACK)).toBe(true);
    const page = await expectPage(await fetch(base + where), 200);
    // nothing of the request is in the page
    expect(page).not.toContain(new URL(done.authorizeUrl).searchParams.get("state") ?? "x");
    expect(page).not.toContain("mock-code");
    expect((await listing(who)).servers[0]).toMatchObject({
      status: "ready",
      state: "connected",
      hasCredential: true,
    });
    expect((await listing(who)).servers[0]?.revision).not.toBe(server.revision);
    // the state was taken once
    await expectPage(await fetch(base + where), 400);
    // a person who declined: the page says it was not completed, the server stays as it was
    const second = await authorize();
    const declined = await fetch(`${second.authorizeUrl}&decline=1`, { redirect: "manual" });
    await expectPage(await fetch(base + (declined.headers.get("location") ?? "")), 400);
    expect((await listing(who)).servers[0]?.status).toBe("ready");
    // `HEAD` is a 405 that spends nothing; a parameter twice is invalid and spends nothing
    const third = await authorize();
    const state = new URL(third.authorizeUrl).searchParams.get("state") ?? "";
    const head = await fetch(`${base}${CALLBACK}?code=c&state=${state}`, { method: "HEAD" });
    expect(head.status).toBe(405);
    expect(head.headers.get("allow")).toBe("GET");
    await expectPage(await fetch(`${base}${CALLBACK}?code=a&code=b&state=${state}`), 400);
    await expectPage(await fetch(`${base}${CALLBACK}?code=c&state=${state}`), 200);
    // no state, an unknown one
    await expectPage(await fetch(`${base}${CALLBACK}?code=c`), 400);
    await expectPage(await fetch(`${base}${CALLBACK}?code=c&state=nope`), 400);
  });

  it("a `tool-maker` is a person with `tools.user.add`; the built-in roles hold none", async () => {
    const me = async (who: string) => {
      const res = await send("GET", "/api/me", await session(who));
      return (await res.json()) as components["schemas"]["Me"];
    };
    expect((await me("tool-maker")).permissions).toContainEqual({ permission: "tools.user.add" });
    for (const role of ["user", "admin", "read-only", "limited", "capped"]) {
      expect((await me(role)).permissions, role).not.toContainEqual({
        permission: "tools.user.add",
      });
    }
  });

  it("every code the mock answered on these routes is one the orchestrator names", () => {
    // `Problem.code` is a free string, which the schemas do not list: the codes are the orchestrator's own words
    const sources = readdirSync(ORCHESTRATOR_API, { recursive: true, encoding: "utf8" })
      .filter((f) => f.endsWith(".rs"))
      .map((f) => readFileSync(path.join(ORCHESTRATOR_API, f), "utf8"))
      .join("\n");
    expect(answered.length).toBeGreaterThan(15);
    const codes = new Set(answered.map((a) => a.code));
    // the codes the web acts on are all among them
    for (const code of [
      "stale_revision",
      "too_many_servers",
      "url_refused",
      "egress_refused",
      "rate_limited",
    ]) {
      expect(codes.has(code), code).toBe(true);
    }
    for (const { template, method, code } of answered) {
      expect(
        sources.includes(code),
        `${method} ${template} answered \`${code}\`, which the orchestrator does not name`,
      ).toBe(true);
    }
  });
});

describe("searching the caller's own threads (ADR 0068, docs/api/thread-search-v1.md), as the mock does it", () => {
  type Page = components["schemas"]["ThreadSearchPage"];
  type Problem = { title: string; status: number; detail?: string; code?: string };
  type Who = { headers: Record<string, string> };

  let sessions = 0;
  /** A session of its own that is `me`. */
  async function as(me: "user" | "admin" | "read-only" | "no-access"): Promise<Who> {
    const session = `search-${++sessions}`;
    expect((await post(`/__mock/config?me=${me}&session=${session}`)).status).toBe(204);
    return { headers: { Cookie: `mock-registry=${session}` } };
  }
  const send = (method: string, p: string, who: Who, body?: unknown, type = "application/json") =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": type, ...who.headers },
      ...(body === undefined
        ? {}
        : { body: typeof body === "string" ? body : JSON.stringify(body) }),
    });
  const search = (who: Who, body: unknown) => send("POST", "/api/search/threads", who, body);
  async function threadOf(who: Who, text: string): Promise<string> {
    const threadId = newId();
    const res = await fetch(`${base}/agui/agents/adam`, {
      method: "POST",
      headers: { "Content-Type": "application/json", Accept: "text/event-stream", ...who.headers },
      body: JSON.stringify({
        threadId,
        runId: "run-1",
        messages: [{ id: "m-1", role: "user", content: text }],
      }),
    });
    expect(res.status).toBe(200);
    await frames(res);
    return threadId;
  }
  const found = async (who: Who, body: unknown): Promise<Page> => {
    const res = await search(who, body);
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    return (await expectDocumented("/api/search/threads", "post", res)) as Page;
  };
  const refused = async (res: Response, status: number, code?: string): Promise<Problem> => {
    expect(res.status).toBe(status);
    const body = (await expectDocumented("/api/search/threads", "post", res)) as Problem;
    expect(body.code).toBe(code);
    return body;
  };
  /** A word no other test has: letters only (a digit would be a word of its own in the title). */
  const word = (stem: string) =>
    `${stem}${Math.random().toString(36).slice(2, 10).replace(/[0-9]/g, "q")}`;

  it("getConfig says the route exists, and what it bounds", async () => {
    const res = await fetch(`${base}/api/config`);
    const config = (await expectDocumented("/api/config", "get", res)) as {
      search?: { maxQueryLength: number; maxTerms: number };
    };
    expect(config.search).toEqual({ maxQueryLength: 200, maxTerms: 8 });
  });

  it("finds a thread by the words of its message, with the seq, the role and the snippet, validated against the contract", async () => {
    const who = await as("user");
    const unique = word("walrus");
    const id = await threadOf(who, `echo ${unique} is here`);
    const page = await found(who, { q: unique.toUpperCase() });
    expect(page.query.terms).toEqual([unique]);
    expect(page.results.map((r) => r.thread.id)).toEqual([id]);
    const hit = page.results[0];
    expect(hit?.messageHits).toBeGreaterThanOrEqual(1);
    const message = hit?.hits.find((h) => h.field === "message");
    expect(message).toMatchObject({ role: "person", seq: expect.any(Number) });
    const marked = message?.snippet.matches.map((m) => message.snippet.text.slice(m.start, m.end));
    expect(marked?.every((w) => w.toLowerCase().startsWith(unique))).toBe(true);
    expect(page.next).toBeUndefined();
  });

  it("another person's thread is never a hit, by title or by words, for any role", async () => {
    const mine = await as("user");
    const theirs = await as("admin");
    const unique = word("pineapple");
    await threadOf(mine, `echo ${unique}`);
    const adminPage = await found(theirs, { q: unique });
    expect(adminPage.results).toEqual([]);
    const own = await found(mine, { q: unique });
    expect(own.results.length).toBe(1);
  });

  it("every hit is a thread the caller's list has: the result is a subset of listThreads", async () => {
    const who = await as("user");
    const unique = word("subset");
    for (let i = 0; i < 3; i++) await threadOf(who, `echo ${unique} ${i}`);
    const page = await found(who, { q: unique });
    const list = (await (
      await send("GET", "/api/threads?limit=100&archived=include", who)
    ).json()) as Thread[];
    const listed = new Set(list.map((t) => t.id));
    expect(page.results.length).toBe(3);
    expect(page.results.every((r) => listed.has(r.thread.id))).toBe(true);
  });

  it("a deleted thread is gone from the results at once", async () => {
    const who = await as("user");
    const unique = word("gone");
    const id = await threadOf(who, `echo ${unique}`);
    expect((await found(who, { q: unique })).results.length).toBe(1);
    const deleted = await send("DELETE", `/api/threads/${id}`, who);
    expect(deleted.status).toBeLessThan(300);
    expect((await found(who, { q: unique })).results).toEqual([]);
  });

  it("archived: included by default, `exclude` and `only` as asked", async () => {
    const who = await as("user");
    const unique = word("shelf");
    const id = await threadOf(who, `echo ${unique}`);
    const arranged = await send("PATCH", `/api/threads/${id}/rail`, who, { archived: true });
    expect(arranged.status).toBe(200);
    expect((await found(who, { q: unique })).results.length).toBe(1);
    expect((await found(who, { q: unique, archived: "exclude" })).results).toEqual([]);
    expect((await found(who, { q: unique, archived: "only" })).results.length).toBe(1);
  });

  it("pages: a cursor goes with its own request, and one that is not is `bad_cursor`", async () => {
    const who = await as("user");
    const unique = word("paged");
    const made: string[] = [];
    for (let i = 0; i < 3; i++) made.push(await threadOf(who, `echo ${unique} ${i}`));
    const first = await found(who, { q: unique, limit: 2 });
    expect(first.results.length).toBe(2);
    expect(first.next).toBeDefined();
    const second = await found(who, { q: unique, limit: 2, cursor: first.next });
    expect(second.results.length).toBe(1);
    expect(second.next).toBeUndefined();
    expect([...first.results, ...second.results].map((r) => r.thread.id).sort()).toEqual(
      [...made].sort(),
    );
    await refused(
      await search(who, { q: `${unique} more`, limit: 2, cursor: first.next }),
      400,
      "bad_cursor",
    );
    await refused(await search(who, { q: unique, cursor: "nonsense" }), 400, "bad_cursor");
  });

  it("the refusals carry the codes of the contract", async () => {
    const who = await as("user");
    await refused(await search(who, { q: "  \t " }), 400, "query_empty");
    await refused(await search(who, { q: "x".repeat(201) }), 400, "query_too_long");
    await refused(await search(who, { q: "ok", limit: 0 }), 400, "bad_request");
    await refused(await search(who, { q: "ok", limit: 51 }), 400, "bad_request");
    await refused(await search(who, { q: "ok", archived: "maybe" }), 400, "bad_request");
    await refused(await search(who, { q: "ok", branches: "exclude" }), 400, "bad_request");
    // there is no `owner`, and a member the type does not name is dropped, not refused: the search is the caller's own
    expect((await search(who, { q: "ok", owner: "someone@example.com" })).status).toBe(200);
    // a body that is not JSON is no argument: the endpoint refuses it, with the words of CrateStack and no code of ours
    await refused(await search(who, "not json"), 400);
    await refused(await send("POST", "/api/search/threads", who, "q=ok", "text/plain"), 415);
    await refused(await search(await as("no-access"), { q: "ok" }), 403, "no_access");
  });

  it("a query that keeps no term is a 200 with no term and no result; text that looks like SQL is words", async () => {
    const who = await as("user");
    expect(await found(who, { q: "!!" })).toEqual({ query: { terms: [] }, results: [] });
    const page = await found(who, { q: "' OR 1=1 --; DROP TABLE threads" });
    expect(page.query.terms).toEqual(["or", "drop", "table", "threads"]);
  });

  it("a person searches in a burst and then more slowly: 429 with Retry-After", async () => {
    const who = await as("read-only");
    let limited: Response | undefined;
    for (let i = 0; i < 60 && !limited; i++) {
      const res = await search(who, { q: "burst" });
      if (res.status === 429) limited = res;
      else expect(res.status).toBe(200);
    }
    expect(limited, "a burst of 60 searches is limited").toBeDefined();
    await refused(limited as Response, 429, "rate_limited");
  });
});

describe("a person's prompt library (ADR 0070, docs/api/prompts-v1.md), as the mock does it", () => {
  type Prompt = components["schemas"]["Prompt"];
  type List = components["schemas"]["PromptList"];
  type Problem = {
    title: string;
    status: number;
    detail?: string;
    code?: string;
    at?: string;
    offset?: number;
    question?: string;
    rule?: string;
  };
  type Who = { headers: Record<string, string>; session: string };

  let sessions = 0;
  /** A session of its own that is `me`. */
  async function as(me: "user" | "admin" | "prompt-sharer" | "no-access"): Promise<Who> {
    const session = `prompts-contract-${++sessions}`;
    expect((await post(`/__mock/config?me=${me}&session=${session}`)).status).toBe(204);
    return { session, headers: { Cookie: `mock-registry=${session}` } };
  }
  const send = (method: string, p: string, who: Who, body?: unknown, type = "application/json") =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": type, ...who.headers },
      ...(body === undefined
        ? {}
        : { body: typeof body === "string" ? body : JSON.stringify(body) }),
    });
  const LIST = "/api/prompts";
  const ONE = "/api/prompts/{promptId}";
  const RENDER = "/api/prompts/{promptId}/render";
  const seed = (who: Who, prompts: unknown[]) =>
    post(`/__mock/prompts/shared?session=${who.session}`, prompts);
  const made = async (who: Who, body: Record<string, unknown>): Promise<Prompt> => {
    const res = await send("POST", LIST, who, { title: "T", body: "x", ...body });
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    return (await expectDocumented(LIST, "post", res)) as Prompt;
  };
  const listing = async (who: Who, query = ""): Promise<List> => {
    const res = await send("GET", `${LIST}${query}`, who);
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    return (await expectDocumented(LIST, "get", res)) as List;
  };
  const refused = async (
    template: string,
    method: string,
    res: Response,
    status: number,
    code?: string,
  ): Promise<Problem> => {
    expect(res.status).toBe(refusalStatus(template, method, status));
    const body = (await expectDocumented(template, method, res)) as Problem;
    expect(body.code).toBe(code);
    return body;
  };
  const SEL = {
    id: "focus",
    question: "Focus?",
    type: "select",
    options: [
      { value: "security", label: "Security" },
      { value: "speed", label: "Speed" },
    ],
  };

  it("the profile `prompt-sharer` holds `prompts.share` and no built-in role does", async () => {
    const me = async (who: string) => {
      const res = await send("GET", "/api/me", await as(who as "user"));
      return (await res.json()) as components["schemas"]["Me"];
    };
    expect((await me("prompt-sharer")).permissions).toContainEqual({ permission: "prompts.share" });
    for (const role of ["user", "admin", "read-only", "limited", "capped", "tool-maker"]) {
      expect((await me(role)).permissions, role).not.toContainEqual({
        permission: "prompts.share",
      });
    }
  });

  it("creates, lists as summaries, reads, renders, edits, and deletes: each answer is the documented one", async () => {
    const who = await as("prompt-sharer");
    const p = await made(who, {
      name: "review",
      title: "Review",
      body: "Review for {{focus}}.",
      variables: [SEL],
    });
    expect(p).toMatchObject({ own: true, audience: [], revision: expect.stringMatching(/^[1-9]/) });
    const page = await listing(who);
    expect(page).toMatchObject({ limit: 100, held: 1 });
    expect(page.items[0]).toMatchObject({ id: p.id, variableCount: 1, own: true });
    expect(page.items[0]).not.toHaveProperty("body");
    expect(page.items[0]).not.toHaveProperty("variables");
    const got = await send("GET", `${LIST}/${p.id}`, who);
    expect(await expectDocumented(ONE, "get", got)).toEqual(p);
    const answers = [{ id: "focus", values: ["speed"] }];
    const rendered = await send("POST", `${LIST}/${p.id}/render`, who, {
      revision: p.revision,
      answers,
    });
    expect(await expectDocumented(RENDER, "post", rendered)).toEqual({
      text: "Review for Speed.",
      revision: p.revision,
    });
    // it wrote nothing
    expect(((await (await send("GET", `${LIST}/${p.id}`, who)).json()) as Prompt).revision).toBe(
      p.revision,
    );
    const edited = await send("PATCH", `${LIST}/${p.id}`, who, {
      revision: p.revision,
      title: "Reviewing",
    });
    const next = (await expectDocumented(ONE, "patch", edited)) as Prompt;
    expect(next.title).toBe("Reviewing");
    expect(next.revision).not.toBe(p.revision);
    const stale = await send("PATCH", `${LIST}/${p.id}`, who, {
      revision: p.revision,
      title: "Again",
    });
    await refused(ONE, "patch", stale, 409, "stale_revision");
    const same = await send("PATCH", `${LIST}/${p.id}`, who, {
      revision: next.revision,
      title: "Reviewing",
    });
    expect(((await expectDocumented(ONE, "patch", same)) as Prompt).revision).toBe(next.revision);
    const gone = await send("DELETE", `${LIST}/${p.id}?revision=${next.revision}`, who);
    expect(gone.status).toBe(200);
    await refused(ONE, "get", await send("GET", `${LIST}/${p.id}`, who), 404);
    await refused(ONE, "delete", await send("DELETE", `${LIST}/${p.id}`, who), 404);
  });

  it("a save the rules refuse says where, and a render the answer does not fit says which rule", async () => {
    const who = await as("prompt-sharer");
    const bad = await send("POST", LIST, who, { name: "a", title: "T", body: "{{ x }}" });
    // the problem's `at` and `offset` are not kept by a procedure (only its code and its words)
    expect(await refused(LIST, "post", bad, 400, "bad_reference")).toBeDefined();
    const p = await made(who, { name: "r", body: "{{focus}}", variables: [SEL] });
    const wrong = await send("POST", `${LIST}/${p.id}/render`, who, {
      answers: [{ id: "focus", values: ["zzz"] }],
    });
    // the problem's `question` and `rule` are not kept by a procedure (its code and its words are)
    expect(await refused(RENDER, "post", wrong, 422, "invalid_answer")).toBeDefined();
    const long = await made(who, {
      name: "long",
      body: `{{t}}`.repeat(2100),
      variables: [{ id: "t", question: "T?", type: "longText" }],
    });
    const big = await send("POST", `${LIST}/${long.id}/render`, who, {
      answers: [{ id: "t", values: [], text: "x".repeat(2000) }],
    });
    await refused(RENDER, "post", big, 422, "rendered_too_long");
  });

  it("the limit is 100, and the 101st is `too_many_prompts`", async () => {
    const who = await as("user");
    for (let i = 0; i < 100; i++) await made(who, { name: `p${i}` });
    const res = await send("POST", LIST, who, { name: "one-more", title: "T", body: "x" });
    await refused(LIST, "post", res, 409, "too_many_prompts");
    expect((await listing(who)).held).toBe(100);
    await refused(
      LIST,
      "post",
      await send("POST", LIST, who, { name: "p1", title: "T", body: "x" }),
      409,
      "name_taken",
    );
  });

  it("sharing needs `prompts.share`, unsharing and deleting do not, and a prompt shared before is frozen", async () => {
    const plain = await as("user");
    await refused(
      LIST,
      "post",
      await send("POST", LIST, plain, { name: "s", title: "T", body: "x", audience: ["*"] }),
      403,
      "forbidden",
    );
    const mine = await made(plain, { name: "mine" });
    await refused(
      ONE,
      "patch",
      await send("PATCH", `${LIST}/${mine.id}`, plain, {
        revision: mine.revision,
        audience: ["team"],
      }),
      403,
      "forbidden",
    );
    // somebody shared it before the permission was taken away: the mock has one person per session, so it is the same session that
    // changes profile
    const who = await as("prompt-sharer");
    const shared = await made(who, { name: "shared", audience: ["team"] });
    expect(shared.audience).toEqual(["team"]);
    expect((await post(`/__mock/config?me=user&session=${who.session}`)).status).toBe(204);
    const frozen = await send("PATCH", `${LIST}/${shared.id}`, who, {
      revision: shared.revision,
      title: "New",
    });
    await refused(ONE, "patch", frozen, 403, "forbidden");
    const unshared = await send("PATCH", `${LIST}/${shared.id}`, who, {
      revision: shared.revision,
      audience: [],
    });
    expect(((await expectDocumented(ONE, "patch", unshared)) as Prompt).audience).toEqual([]);
  });

  it("a shared prompt is seen by its audience only, never names its author, and cannot be changed by them", async () => {
    const who = await as("user");
    expect(
      (
        await seed(who, [
          { name: "team-only", title: "Team", body: "Hello", audience: ["team"] },
          {
            name: "everybody",
            title: "All",
            body: "Hi {{x}}",
            audience: ["*"],
            variables: [{ id: "x", question: "X?", type: "text" }],
          },
          { name: "user-role", title: "Users", body: "U", audience: ["user"] },
          { name: "mixed-case", title: "Case", body: "C", audience: ["User"] },
        ])
      ).status,
    ).toBe(204);
    const shared = await listing(who, "?scope=shared");
    expect(shared.items.map((i) => i.name).sort()).toEqual(["everybody", "user-role"]);
    for (const item of shared.items) {
      expect(item.own).toBe(false);
      expect(item).not.toHaveProperty("audience");
    }
    expect(shared.held).toBe(0);
    const everybody = shared.items.find(
      (i) => i.name === "everybody",
    ) as components["schemas"]["PromptSummary"];
    const got = await send("GET", `${LIST}/${everybody.id}`, who);
    const prompt = (await expectDocumented(ONE, "get", got)) as Prompt;
    expect(prompt).toMatchObject({ own: false, body: "Hi {{x}}" });
    expect(prompt).not.toHaveProperty("audience");
    const text = await send("POST", `${LIST}/${everybody.id}/render`, who, {
      answers: [{ id: "x", values: [], text: "there" }],
    });
    expect(((await expectDocumented(RENDER, "post", text)) as { text: string }).text).toBe(
      "Hi there",
    );
    await refused(
      ONE,
      "patch",
      await send("PATCH", `${LIST}/${everybody.id}`, who, {
        revision: prompt.revision,
        title: "Mine",
      }),
      404,
    );
    await refused(ONE, "delete", await send("DELETE", `${LIST}/${everybody.id}`, who), 404);
    // `all` is the caller's own and the shared ones; a prompt outside the audience is a 404 even by its id
    expect((await listing(who)).items.length).toBe(2);
    const hidden = (await listing(await as("prompt-sharer"), "")).items.length;
    expect(hidden).toBe(0);
  });

  it("an administrator has no bypass: a prompt for `team` is a 404 for `admin`", async () => {
    const who = await as("admin");
    await seed(who, [{ name: "t", title: "T", body: "x", audience: ["team"] }]);
    expect((await listing(who)).items).toEqual([]);
  });

  it("pages by id with a cursor, and refuses a scope or a cursor it does not know", async () => {
    const who = await as("user");
    for (let i = 0; i < 3; i++) await made(who, { name: `p${i}` });
    const all = (await listing(who)).items.map((i) => i.id);
    expect(all).toEqual([...all].sort());
    expect((await listing(who, `?cursor=${all[0]}`)).items.map((i) => i.id)).toEqual(all.slice(1));
    await refused(
      LIST,
      "get",
      await send("GET", `${LIST}?scope=everything`, who),
      400,
      "bad_scope",
    );
    await refused(LIST, "get", await send("GET", `${LIST}?cursor=x`, who), 400, "bad_cursor");
  });

  it("the refusals carry the codes of the contract", async () => {
    const who = await as("user");
    await refused(LIST, "post", await send("POST", LIST, who, "not json"), 400);
    await refused(LIST, "post", await send("POST", LIST, who, "{}", "text/plain"), 415);
    await refused(ONE, "get", await send("GET", `${LIST}/nope`, who), 400, "bad_request");
    await refused(ONE, "get", await send("GET", `${LIST}/p-zzzzzzzzzzzz`, who), 404);
    await refused(LIST, "get", await send("GET", LIST, await as("no-access")), 403, "no_access");
  });
});

describe("a person's links to external accounts (ADR 0064), as the mock does them", () => {
  type View = components["schemas"]["AccountLinkView"];
  type Listing = components["schemas"]["MyLinks"];
  type Started = components["schemas"]["StartedGithubLink"];
  type Deleted = components["schemas"]["DeletedGithubLink"];

  const LIST = "/api/me/links";
  const START = "/api/me/links/github";
  const COMPLETE = "/api/me/links/github/complete";
  const REDIRECT = "https://chat.example.test/settings/connections/github";
  /** What GitHub sent back: one-time values, in no answer. */
  const CODE = "test-only-one-time-code";

  let sessions = 0;
  /** A session of its own, as the web carries it (a cookie): who it is, and the deployment's rules for the links. */
  async function session(me = "linker", rules: Record<string, unknown> = {}) {
    const name = `links-${++sessions}`;
    expect((await post(`/__mock/config?me=${me}&session=${name}`)).status).toBe(204);
    if (Object.keys(rules).length > 0) {
      expect((await post(`/__mock/links?session=${name}`, rules)).status).toBe(204);
    }
    return { Cookie: `mock-registry=${name}` };
  }
  const send = (method: string, p: string, headers: Record<string, string>, body?: unknown) =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": "application/json", ...headers },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
  /** The answer is documented, never cached, and holds neither the code nor the state it was sent. */
  async function ok<T>(
    template: string,
    method: string,
    res: Response,
    secrets: string[] = [],
  ): Promise<T> {
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    const text = await res.clone().text();
    for (const secret of secrets) expect(text).not.toContain(secret);
    return (await expectDocumented(template, method, res)) as T;
  }
  const refused = async (
    template: string,
    method: string,
    res: Response,
    status: number,
    code?: string,
    secrets: string[] = [],
  ) => {
    expect(res.status).toBe(status);
    const text = await res.clone().text();
    for (const secret of secrets) expect(text).not.toContain(secret);
    const body = (await expectDocumented(template, method, res)) as { code?: string };
    expect(body.code).toBe(code);
    return res;
  };
  /** Starts a link and answers the `state` of its URL. */
  async function started(who: Record<string, string>): Promise<{ state: string; url: string }> {
    const answer = await ok<Started>(
      START,
      "post",
      await send("POST", START, who, { redirectUri: REDIRECT }),
    );
    const url = new URL(answer.authorizeUrl);
    return { state: url.searchParams.get("state") ?? "", url: answer.authorizeUrl };
  }

  it("listMyLinks: unlinked, then linked, the caller's own, and readable without the permission", async () => {
    const who = await session("user");
    const none = await ok<Listing>(LIST, "get", await send("GET", LIST, who));
    expect(none.github).toEqual({ available: true, state: "unlinked" });
    const linker = await session();
    const flow = await started(linker);
    const linked = await ok<View>(
      COMPLETE,
      "post",
      await send("POST", COMPLETE, linker, { code: CODE, state: flow.state }),
      [CODE, flow.state],
    );
    expect(linked).toMatchObject({
      available: true,
      state: "linked",
      id: 583231,
      login: "octocat",
    });
    const listed = await ok<Listing>(LIST, "get", await send("GET", LIST, linker));
    expect(listed.github).toEqual(linked);
    // another session is another person
    expect((await ok<Listing>(LIST, "get", await send("GET", LIST, who))).github.state).toBe(
      "unlinked",
    );
  });

  it("a deployment that links nothing says so, and its other procedures are a 404", async () => {
    const who = await session("linker", { available: false });
    const none = await ok<Listing>(LIST, "get", await send("GET", LIST, who));
    expect(none.github).toEqual({ available: false, state: "unlinked" });
    await refused(START, "post", await send("POST", START, who, { redirectUri: REDIRECT }), 404);
    await refused(
      COMPLETE,
      "post",
      await send("POST", COMPLETE, who, { code: CODE, state: "x".repeat(22) }),
      404,
    );
    await refused(START, "delete", await send("DELETE", START, who), 404);
  });

  it("startGithubLink needs account.link, names a page the deployment lists, and gives a URL that carries the state", async () => {
    const plain = await session("user");
    await refused(
      START,
      "post",
      await send("POST", START, plain, { redirectUri: REDIRECT }),
      403,
      "forbidden",
    );
    const who = await session();
    await refused(
      START,
      "post",
      await send("POST", START, who, { redirectUri: "https://evil.example.test/cb" }),
      422,
      "redirect_not_listed",
    );
    await refused(START, "post", await send("POST", START, who, {}), 400);
    const flow = await started(who);
    expect(flow.state.length).toBeGreaterThanOrEqual(16);
    expect(new URL(flow.url).pathname).toBe("/__mock/github/authorize");
  });

  it("startGithubLink is limited to ten a minute per person", async () => {
    const who = await session();
    for (let i = 0; i < 10; i++) {
      expect((await send("POST", START, who, { redirectUri: REDIRECT })).status).toBe(200);
    }
    // a procedure's answer carries no `Retry-After` (docs/api/chat-rpc.md): the code is what a client reads
    const limited = await send("POST", START, who, { redirectUri: REDIRECT });
    await refused(START, "post", limited, 429, "rate_limited");
  });

  it("completeGithubLink: a state is used once, and a second start voids the first", async () => {
    const who = await session();
    const first = await started(who);
    const second = await started(who);
    await refused(
      COMPLETE,
      "post",
      await send("POST", COMPLETE, who, { code: CODE, state: first.state }),
      404,
      "unknown_flow",
      [CODE, first.state],
    );
    await ok<View>(
      COMPLETE,
      "post",
      await send("POST", COMPLETE, who, { code: CODE, state: second.state }),
    );
    await refused(
      COMPLETE,
      "post",
      await send("POST", COMPLETE, who, { code: CODE, state: second.state }),
      404,
      "unknown_flow",
    );
  });

  it("completeGithubLink answers each refusal of the flow with its status and code, and echoes nothing it was sent", async () => {
    for (const [code, status, name] of [
      ["mock-denied", 422, "authorization_refused"],
      ["mock-taken", 409, "account_taken"],
      ["mock-no-refresh", 422, "no_refresh_token"],
      ["mock-down", 503, "provider_unavailable"],
    ] as const) {
      const who = await session();
      const flow = await started(who);
      await refused(
        COMPLETE,
        "post",
        await send("POST", COMPLETE, who, { code, state: flow.state }),
        status,
        name,
        [flow.state],
      );
      expect((await ok<Listing>(LIST, "get", await send("GET", LIST, who))).github.state).toBe(
        "unlinked",
      );
    }
  });

  it("GitHub's stand-in page sends the browser back with the state and a code, or with an error", async () => {
    const who = await session();
    const flow = await started(who);
    const url = new URL(flow.url);
    const back = await globalThis.fetch(url, { redirect: "manual" });
    expect(back.status).toBe(302);
    const location = new URL(back.headers.get("location") ?? "");
    expect(`${location.origin}${location.pathname}`).toBe(REDIRECT);
    expect(location.searchParams.get("state")).toBe(flow.state);
    expect(location.searchParams.get("code")).toBeTruthy();
    url.searchParams.set("deny", "1");
    const denied = new URL(
      (await globalThis.fetch(url, { redirect: "manual" })).headers.get("location") ?? "",
    );
    expect(denied.searchParams.get("error")).toBe("access_denied");
    expect(denied.searchParams.get("code")).toBeNull();
  });

  it("deleteGithubLink needs no permission, revokes, and force removes it while GitHub is down", async () => {
    const who = await session();
    const flow = await started(who);
    await ok<View>(
      COMPLETE,
      "post",
      await send("POST", COMPLETE, who, { code: CODE, state: flow.state }),
    );
    const gone = await ok<Deleted>(START, "delete", await send("DELETE", START, who));
    expect(gone).toEqual({ revokedAtGitHub: true });
    expect((await ok<Listing>(LIST, "get", await send("GET", LIST, who))).github.state).toBe(
      "unlinked",
    );
    // GitHub down: the link stays, unless forced
    const again = await started(who);
    await ok<View>(
      COMPLETE,
      "post",
      await send("POST", COMPLETE, who, { code: CODE, state: again.state }),
    );
    await rulesFor(who, { githubDown: true });
    await refused(START, "delete", await send("DELETE", START, who), 503, "provider_unavailable");
    expect((await ok<Listing>(LIST, "get", await send("GET", LIST, who))).github.state).toBe(
      "linked",
    );
    const forced = await ok<Deleted>(
      START,
      "delete",
      await send("DELETE", `${START}?force=true`, who),
    );
    expect(forced).toEqual({ revokedAtGitHub: false });
    // a person without the permission can still unlink what they linked
    const plain = await session("user");
    expect(await ok<Deleted>(START, "delete", await send("DELETE", START, plain))).toEqual({
      revokedAtGitHub: false,
    });
  });

  const rulesFor = async (who: Record<string, string>, body: unknown) =>
    expect((await post(`/__mock/links?session=${who.Cookie?.split("=")[1]}`, body)).status).toBe(
      204,
    );
});

describe("erasing a person's own account (ADR 0098), as the mock does it", () => {
  type Erased = components["schemas"]["AccountErased"];
  type Thread = components["schemas"]["Thread"];
  /** A session of its own: the cookie it carries, and the key of the person it is. */
  type Who = { Cookie: string; key: string };

  const ONE = "/api/accounts/{account}";
  const path = (account: string, confirm: string | null = account) =>
    `/api/accounts/${encodeURIComponent(account)}${confirm === null ? "" : `?confirm=${encodeURIComponent(confirm)}`}`;

  let sessions = 0;
  /** A session of its own that is `me` and a person of its own (`?user=`), with the deployment's rules for the account. */
  async function session(me = "eraser", rules: Record<string, unknown> = {}): Promise<Who> {
    const name = `account-${++sessions}`;
    const key = `${me}-${sessions}@example.com`;
    expect((await post(`/__mock/config?me=${me}&user=${key}&session=${name}`)).status).toBe(204);
    if (Object.keys(rules).length > 0) {
      expect((await post(`/__mock/account?session=${name}`, rules)).status).toBe(204);
    }
    return { Cookie: `mock-registry=${name}`, key };
  }
  const send = (method: string, p: string, who: Who) =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": "application/json", Cookie: who.Cookie },
    });
  const erase = (who: Who, account = who.key, confirm: string | null = account) =>
    send("DELETE", path(account, confirm), who);
  async function threadOf(who: Who, text: string, agent = "adam") {
    const threadId = newId();
    const res = await fetch(`${base}/agui/agents/${agent}`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Accept: "text/event-stream",
        Cookie: who.Cookie,
      },
      body: JSON.stringify({
        threadId,
        runId: "run-1",
        messages: [{ id: "m-1", role: "user", content: text }],
      }),
    });
    expect(res.status).toBe(200);
    if (agent === "adam") await frames(res);
    else await frames(res, (f) => f.event.type === "RUN_STARTED");
    return threadId;
  }
  const refused = async (res: Response, status: number, code?: string, keys: string[] = []) => {
    expect(res.status).toBe(status);
    const text = await res.clone().text();
    // the key of an account is in no answer
    for (const key of keys) expect(text).not.toContain(key);
    const body = (await expectDocumented(ONE, "delete", res)) as { code?: string };
    expect(body.code).toBe(code);
  };

  it("erases the caller's threads, says what it cannot erase, and the second call is a 404", async () => {
    const who = await session();
    const other = await session();
    const mine = await threadOf(who, "hello");
    const theirs = await threadOf(other, "hello");
    const res = await erase(who);
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    expect(await res.clone().text()).not.toContain(who.key);
    const answer = (await expectDocumented(ONE, "delete", res)) as Erased;
    expect(answer.status).toBe("erasing");
    expect(answer.threadsErased).toBe(1);
    expect(answer.filesPending).toBe(0);
    expect(answer.keptUntil).toBeUndefined();
    expect(answer.notErased).toEqual([
      "backups",
      "agent_store",
      "model_provider",
      "identity_provider",
    ]);
    // nothing is left of the caller's, and somebody else's is whole
    expect((await send("GET", `/api/threads/${mine}`, who)).status).toBe(404);
    expect((await send("GET", `/api/threads/${theirs}`, other)).status).toBe(200);
    await refused(await erase(who), 404, undefined, [who.key]);
  });

  it("keeps the counts of the usage for ninety days, and says until when", async () => {
    const who = await session();
    await threadOf(who, "hello");
    const name = who.Cookie.split("=")[1];
    expect(
      (
        await post(`/__mock/my-usage?session=${name}`, {
          "*": { month: "2026-10", tasks: 1, models: [], sandbox: [], total: { complete: true } },
        })
      ).status,
    ).toBe(204);
    const before = Date.now();
    const answer = (await expectDocumented(ONE, "delete", await erase(who))) as Erased;
    const until = Date.parse(answer.keptUntil ?? "");
    expect(until).toBeGreaterThanOrEqual(before + 90 * 86_400_000 - 1000);
    expect(until).toBeLessThanOrEqual(Date.now() + 90 * 86_400_000 + 1000);
  });

  it("says what the operator says of the identity provider, when it says anything", async () => {
    const who = await session("eraser", { identityNote: "Delete the account at the provider." });
    await threadOf(who, "hello");
    const answer = (await expectDocumented(ONE, "delete", await erase(who))) as Erased;
    expect(answer.identityNote).toBe("Delete the account at the provider.");
  });

  it("needs account.delete, whatever account it names, and no built-in role holds it", async () => {
    for (const me of ["user", "admin"]) {
      const who = await session(me);
      await refused(await erase(who), 403, "forbidden", [who.key]);
      await refused(await erase(who, "someone@else.test"), 403, "forbidden");
    }
    const who = await session("eraser");
    const profile = (await (await send("GET", "/api/me", who)).json()) as {
      permissions: { permission: string }[];
    };
    expect(profile.permissions).toContainEqual({ permission: "account.delete" });
  });

  it("is a 404 for another person's account, and for a deployment that erases none", async () => {
    const who = await session();
    const mine = await threadOf(who, "hello");
    await refused(await erase(who, "someone@else.test"), 404, undefined, ["someone@else.test"]);
    expect((await send("GET", `/api/threads/${mine}`, who)).status).toBe(200);
    const off = await session("eraser", { enabled: false });
    await refused(await erase(off), 404, undefined, [off.key]);
  });

  it("refuses a confirmation that is not the key, and touches nothing", async () => {
    const who = await session();
    const id = await threadOf(who, "hello");
    for (const confirm of [null, "", "eraser", "other@example.com"]) {
      await refused(await erase(who, who.key, confirm), 400, "confirmation_mismatch", [who.key]);
    }
    expect((await send("GET", `/api/threads/${id}`, who)).status).toBe(200);
  });

  it("refuses with 409 account_busy while a thread works, and erases once it has stopped", async () => {
    const who = await session();
    const idle = await threadOf(who, "hello");
    const working = await threadOf(who, "slow task", "reviewer");
    const waiting = async (states: Thread["state"][]) => {
      for (let i = 0; i < 300; i++) {
        const got = (await (await send("GET", `/api/threads/${working}`, who)).json()) as Thread;
        if (states.includes(got.state)) return got;
        await new Promise((r) => setTimeout(r, 10));
      }
      throw new Error(`never ${states.join("|")}`);
    };
    await waiting(["working"]);
    const res = await erase(who);
    expect(res.status).toBe(409);
    const busy = (await expectDocumented(ONE, "delete", res)) as { code?: string; detail?: string };
    expect(busy.code).toBe("account_busy");
    expect(busy.detail).toContain("1 of your threads");
    expect((await send("GET", `/api/threads/${idle}`, who)).status).toBe(200);
    expect((await send("POST", `/api/threads/${working}/cancel`, who)).status).toBe(200);
    await waiting(["cancelled"]);
    const answer = (await expectDocumented(ONE, "delete", await erase(who))) as Erased;
    expect(answer.threadsErased).toBe(2);
  });

  it("revokes the link at GitHub first: a provider that is down stops the erase with a 503", async () => {
    const who = await session("eraser");
    const name = who.Cookie.split("=")[1];
    const one = await threadOf(who, "hello");
    expect(
      (await post(`/__mock/links?session=${name}`, { link: {}, githubDown: true })).status,
    ).toBe(204);
    await refused(await erase(who), 503, "provider_unavailable");
    expect((await send("GET", `/api/threads/${one}`, who)).status).toBe(200);
    expect((await post(`/__mock/links?session=${name}`, { githubDown: false })).status).toBe(204);
    const answer = (await expectDocumented(ONE, "delete", await erase(who))) as Erased;
    expect(answer.threadsErased).toBe(1);
    const links = (await (await send("GET", "/api/me/links", who)).json()) as {
      github: { state: string };
    };
    expect(links.github.state).toBe("unlinked");
  });
});

describe("answering a team's hand-off (ADR 0074, amended 2026-12-12), as the mock does it", () => {
  type Decided = components["schemas"]["HandoffDecided"];
  /** A session of its own, so that what one test seeds is not in another's list. */
  type Who = { Cookie: string; key: string };

  const ONE = "/api/threads/{threadId}/handoffs/{proposal}";
  let sessions = 0;
  async function session(me = "user"): Promise<Who> {
    const name = `handoff-${++sessions}`;
    const key = `team-${sessions}@example.com`;
    expect((await post(`/__mock/config?me=${me}&user=${key}&session=${name}`)).status).toBe(204);
    return { Cookie: `mock-registry=${name}`, key };
  }
  const send = (method: string, p: string, who: Who, body?: unknown) =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": "application/json", Cookie: who.Cookie },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
  async function seed(who: Who, body: Record<string, unknown> = {}): Promise<string> {
    const res = await send("POST", "/__mock/team-thread", who, body);
    expect(res.status).toBe(201);
    return ((await res.json()) as { threadId: string }).threadId;
  }
  const answer = (who: Who, thread: string, n: number | string, body: unknown) =>
    send("POST", `/api/threads/${thread}/handoffs/${n}`, who, body);
  const problemOf = async (res: Response, status: number, code?: string) => {
    expect(res.status).toBe(status);
    const body = (await expectDocumented(ONE, "post", res)) as { code?: string };
    expect(body.code).toBe(code);
    return body;
  };
  /** The frames of the thread, up to the card that says the `n`th thing about the hand-off (or the end of the stream). */
  const stream = async (who: Who, thread: string, cardsWanted = 1) => {
    let seen = 0;
    return frames(
      await connect(base, thread, { mode: "run", headers: { Cookie: who.Cookie } }),
      (f) =>
        f.event.type === "ACTIVITY_SNAPSHOT" &&
        f.event.activityType === "vymalo.handoff" &&
        ++seen >= cardsWanted,
    );
  };
  const cards = (list: Frame[]) =>
    list
      .map((f) => f.event)
      .filter((e) => e.type === "ACTIVITY_SNAPSHOT" && e.activityType === "vymalo.handoff");

  it("shows a hand-off that waits as a card and an interrupt with reason handoff, and no schema", async () => {
    const who = await session();
    const thread = await seed(who, { note: "do <b>this</b>", autoAfter: 30 });
    const list = await validated(await stream(who, thread, 99), "hand-off");
    const [card] = cards(list);
    expect(card).toMatchObject({
      messageId: "handoff-1",
      replace: true,
      content: {
        proposal: 1,
        from: "lead",
        to: ["a", "b"],
        note: "do <b>this</b>",
        state: "pending",
        autoAfter: 30,
        expiresAfter: 1800,
      },
    });
    const end = list.at(-1)?.event as {
      type: string;
      outcome: { type: string; interrupts: Record<string, unknown>[] };
    };
    expect(end.type).toBe("RUN_FINISHED");
    expect(end.outcome.type).toBe("interrupt");
    const [interrupt] = end.outcome.interrupts;
    expect(interrupt).toMatchObject({ reason: "handoff", message: "@lead hands off to @a, @b" });
    expect(interrupt).not.toHaveProperty("responseSchema");
    expect(interrupt).not.toHaveProperty("metadata");
  });

  it("approves, and says the card again with how it ended", async () => {
    const who = await session();
    const thread = await seed(who);
    const res = await answer(who, thread, 1, { decision: "approve" });
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    const done = (await expectDocumented(ONE, "post", res)) as Decided;
    expect(done).toEqual({ proposal: 1, decision: "approve", to: ["a", "b"], capped: false });
    const list = await validated(await stream(who, thread, 2), "approved");
    const said = cards(list);
    expect(said).toHaveLength(2);
    expect(said[1]).toMatchObject({
      messageId: "handoff-1",
      content: { state: "approved", decision: { kind: "approve" } },
    });
  });

  it("edits, redirects and stops, each with what it says", async () => {
    const who = await session();
    const edit = await seed(who);
    const edited = (await expectDocumented(
      ONE,
      "post",
      await answer(who, edit, 1, { decision: "edit", note: "only the parser" }),
    )) as Decided;
    expect(edited).toEqual({ proposal: 1, decision: "edit", to: ["a", "b"], capped: false });
    expect(cards(await stream(who, edit, 2))[1]).toMatchObject({
      content: { state: "edited", note: "only the parser" },
    });
    const redirect = await seed(who);
    const redirected = (await expectDocumented(
      ONE,
      "post",
      await answer(who, redirect, 1, { decision: "redirect", to: ["b"] }),
    )) as Decided;
    expect(redirected).toEqual({ proposal: 1, decision: "redirect", to: ["b"], capped: false });
    expect(cards(await stream(who, redirect, 2))[1]).toMatchObject({
      content: { state: "redirected", to: ["b"] },
    });
    const stop = await seed(who);
    const stopped = (await expectDocumented(
      ONE,
      "post",
      await answer(who, stop, 1, { decision: "stop" }),
    )) as Decided;
    expect(stopped).toEqual({ proposal: 1, decision: "stop", to: [], capped: false });
    expect(cards(await stream(who, stop, 2))[1]).toMatchObject({ content: { state: "stopped" } });
    // the floor is the person's and the team did not finish: the thread rests as `idle`, not `done`
    const rested = (await (await send("GET", `/api/threads/${stop}`, who)).json()) as Thread;
    expect(rested.state).toBe("idle");
  });

  it("is the owner's alone: another person's thread is a 404 that tells nothing", async () => {
    const owner = await session();
    const stranger = await session();
    const thread = await seed(owner);
    const theirs = await problemOf(await answer(stranger, thread, 1, { decision: "approve" }), 404);
    const nowhere = await problemOf(
      await answer(stranger, newId(), 1, { decision: "approve" }),
      404,
    );
    expect(theirs).toEqual(nowhere);
    // nothing was decided
    expect((await answer(owner, thread, 1, { decision: "approve" })).status).toBe(200);
  });

  it("refuses with the codes of the orchestrator, and a repeat finds nothing waiting", async () => {
    const who = await session();
    const thread = await seed(who);
    await problemOf(await answer(who, thread, 2, { decision: "approve" }), 409, "stale_handoff");
    for (const to of [[], ["lead"], ["ghost"], ["a", "a"]]) {
      await problemOf(
        await answer(who, thread, 1, { decision: "redirect", to }),
        422,
        "bad_redirect",
      );
    }
    const ok = await answer(who, thread, 1, { decision: "approve" });
    expect(ok.status).toBe(200);
    await problemOf(await answer(who, thread, 1, { decision: "stop" }), 409, "no_pending_handoff");
    // a thread with no team
    const plain = newId();
    const run = await fetch(`${base}/agui/agents/adam`, {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        Accept: "text/event-stream",
        Cookie: who.Cookie,
      },
      body: JSON.stringify({
        threadId: plain,
        runId: "run-1",
        messages: [{ id: "m-1", role: "user", content: "hello" }],
      }),
    });
    await frames(run);
    await problemOf(await answer(who, plain, 1, { decision: "approve" }), 422, "not_team_thread");
  });

  it("refuses an answer a person cannot give with a 400 that quotes nothing", async () => {
    const who = await session();
    const thread = await seed(who);
    const secret = "SECRET-NOTE-WORDS";
    for (const body of [
      { decision: "auto" },
      { decision: "approve", note: secret },
      { decision: "stop", to: ["a"] },
      { decision: "edit" },
      { decision: "edit", note: "  " },
      { decision: "edit", note: "x".repeat(8 * 1024 + 1) },
      { decision: "redirect" },
      { note: secret },
    ]) {
      const res = await answer(who, thread, 1, body);
      expect(res.status).toBe(400);
      expect(await res.clone().text()).not.toContain(secret);
      await expectDocumented(ONE, "post", res);
    }
    // none of them decided it
    expect((await answer(who, thread, 1, { decision: "stop" })).status).toBe(200);
  });
});

describe("answering a team's checkpoint (ADR 0074, amended 2026-12-13), as the mock does it", () => {
  type Decided = components["schemas"]["CheckpointDecided"];
  /** A session of its own, so that what one test seeds is not in another's list. */
  type Who = { Cookie: string; key: string };

  const ONE = "/api/threads/{threadId}/checkpoints/{checkpoint}";
  let sessions = 0;
  async function session(me = "user"): Promise<Who> {
    const name = `checkpoint-${++sessions}`;
    const key = `checkpoint-${sessions}@example.com`;
    expect((await post(`/__mock/config?me=${me}&user=${key}&session=${name}`)).status).toBe(204);
    return { Cookie: `mock-registry=${name}`, key };
  }
  const send = (method: string, p: string, who: Who, body?: unknown) =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": "application/json", Cookie: who.Cookie },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
  async function seed(who: Who, reason = "review the plan"): Promise<string> {
    const res = await send("POST", "/__mock/team-thread", who, { checkpoint: reason });
    expect(res.status).toBe(201);
    return ((await res.json()) as { threadId: string }).threadId;
  }
  const answer = (who: Who, thread: string, n: number | string, body: unknown) =>
    send("POST", `/api/threads/${thread}/checkpoints/${n}`, who, body);
  const problemOf = async (res: Response, status: number, code?: string) => {
    expect(res.status).toBe(status);
    const body = (await expectDocumented(ONE, "post", res)) as { code?: string };
    expect(body.code).toBe(code);
    return body;
  };
  const stream = async (who: Who, thread: string, cardsWanted = 1) => {
    let seen = 0;
    return frames(
      await connect(base, thread, { mode: "run", headers: { Cookie: who.Cookie } }),
      (f) =>
        f.event.type === "ACTIVITY_SNAPSHOT" &&
        f.event.activityType === "vymalo.checkpoint" &&
        ++seen >= cardsWanted,
    );
  };
  const cards = (list: Frame[]) =>
    list
      .map((f) => f.event)
      .filter((e) => e.type === "ACTIVITY_SNAPSHOT" && e.activityType === "vymalo.checkpoint");

  it("shows a checkpoint that waits as a card and an interrupt with reason checkpoint, and no schema", async () => {
    const who = await session();
    const thread = await seed(who, "look at <b>this</b>");
    const list = await validated(await stream(who, thread, 99), "checkpoint");
    const [card] = cards(list);
    expect(card).toMatchObject({
      messageId: "checkpoint-1",
      replace: true,
      content: { checkpoint: 1, member: "lead", reason: "look at <b>this</b>", state: "pending" },
    });
    const end = list.at(-1)?.event as {
      type: string;
      outcome: { type: string; interrupts: Record<string, unknown>[] };
    };
    expect(end.type).toBe("RUN_FINISHED");
    expect(end.outcome.type).toBe("interrupt");
    const [interrupt] = end.outcome.interrupts;
    expect(interrupt).toMatchObject({
      reason: "checkpoint",
      message: "@lead asked for a checkpoint",
    });
    expect(interrupt).not.toHaveProperty("responseSchema");
    expect(interrupt).not.toHaveProperty("metadata");
  });

  it("continues, and says the card again with how it ended", async () => {
    const who = await session();
    const thread = await seed(who);
    const res = await answer(who, thread, 1, { decision: "continue" });
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    const done = (await expectDocumented(ONE, "post", res)) as Decided;
    expect(done).toEqual({ checkpoint: 1, decision: "continue" });
    const said = cards(await validated(await stream(who, thread, 2), "continued"));
    expect(said).toHaveLength(2);
    expect(said[1]).toMatchObject({
      messageId: "checkpoint-1",
      content: { state: "continued", decision: { kind: "continue" } },
    });
    const rested = (await (await send("GET", `/api/threads/${thread}`, who)).json()) as Thread;
    expect(rested.state).toBe("idle");
  });

  it("is the owner's alone: another person's thread is a 404 that tells nothing", async () => {
    const owner = await session();
    const stranger = await session();
    const thread = await seed(owner);
    const body = { decision: "continue" };
    const theirs = await problemOf(await answer(stranger, thread, 1, body), 404);
    const nowhere = await problemOf(await answer(stranger, newId(), 1, body), 404);
    expect(theirs).toEqual(nowhere);
    expect((await answer(owner, thread, 1, body)).status).toBe(200);
  });

  it("refuses with the codes of the orchestrator, and a repeat finds nothing waiting", async () => {
    const who = await session();
    const thread = await seed(who);
    const body = { decision: "continue" };
    await problemOf(await answer(who, thread, 2, body), 409, "stale_checkpoint");
    expect((await answer(who, thread, 1, body)).status).toBe(200);
    await problemOf(await answer(who, thread, 1, body), 409, "no_pending_checkpoint");
  });

  it("refuses an answer a person cannot give with a 400 that quotes nothing", async () => {
    const who = await session();
    const thread = await seed(who, "SECRET-REASON-WORDS");
    const secret = "SECRET-ANSWER-WORDS";
    for (const body of [{ decision: "stop" }, { decision: secret }, { note: secret }, {}]) {
      const res = await answer(who, thread, 1, body);
      expect(res.status).toBe(400);
      const text = await res.clone().text();
      expect(text).not.toContain(secret);
      expect(text).not.toContain("SECRET-REASON");
      await expectDocumented(ONE, "post", res);
    }
    const nan = await answer(who, thread, "x", { decision: "continue" });
    expect(nan.status).toBe(400);
    // none of them answered it
    expect((await answer(who, thread, 1, { decision: "continue" })).status).toBe(200);
  });
});

describe("a person's API keys (ADR 0083, ApiKeyCreate), as the mock does them", () => {
  type Listing = components["schemas"]["MyApiKeys"];
  type Created = components["schemas"]["CreatedApiKey"];

  const LIST = "/api/me/api-keys";
  const ONE = "/api/me/api-keys/{keyId}";

  let sessions = 0;
  /** A session of its own: who it is, and whether the deployment keeps keys. */
  async function session(me = "key-maker", rules: Record<string, unknown> = { enabled: true }) {
    const name = `api-keys-${++sessions}`;
    expect((await post(`/__mock/config?me=${me}&session=${name}`)).status).toBe(204);
    expect((await post(`/__mock/api-keys?session=${name}`, rules)).status).toBe(204);
    return { Cookie: `mock-registry=${name}` };
  }
  const send = (method: string, p: string, headers: Record<string, string>, body?: unknown) =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": "application/json", ...headers },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
  const make = (over: Record<string, unknown> = {}) => ({
    name: "CI",
    scopes: ["agent.read", "thread.read"],
    expiresInDays: 7,
    ...over,
  });
  async function ok<T>(template: string, method: string, res: Response): Promise<T> {
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    return (await expectDocumented(template, method, res)) as T;
  }
  const refused = async (
    template: string,
    method: string,
    res: Response,
    status: number,
    code?: string,
  ) => {
    expect(res.status).toBe(status);
    const body = (await expectDocumented(template, method, res)) as { code?: string };
    expect(body.code).toBe(code);
  };

  it("createApiKey answers the key once, listMyApiKeys never does, and revokeApiKey deletes", async () => {
    const who = await session();
    const made = await ok<Created>(LIST, "post", await send("POST", LIST, who, make()));
    expect(made.key).toMatch(/^ak_[A-Za-z0-9_-]{43}$/);
    expect(made.last4).toBe(made.key.slice(-4));
    expect(made.scopes).toEqual(["agent.read", "thread.read"]);
    const listing = await send("GET", LIST, who);
    expect(await listing.clone().text()).not.toContain(made.key);
    const listed = await ok<Listing>(LIST, "get", listing);
    expect(listed.keys).toHaveLength(1);
    expect(listed.keys[0]).toMatchObject({ id: made.id, name: "CI", last4: made.last4 });
    expect(Object.keys(listed.keys[0] ?? {})).not.toContain("key");
    await ok(ONE, "delete", await send("DELETE", `${LIST}/${made.id}`, who));
    expect((await ok<Listing>(LIST, "get", await send("GET", LIST, who))).keys).toEqual([]);
    await refused(ONE, "delete", await send("DELETE", `${LIST}/${made.id}`, who), 404);
    await refused(ONE, "delete", await send("DELETE", `${LIST}/not-an-id`, who), 404);
  });

  it("a session that pins the clock gets the same key, ends day and last four on every run", async () => {
    const draw = async () => {
      const who = await session("key-maker", { enabled: true, now: "2026-12-03T12:00:00.000Z" });
      const made = await ok<Created>(
        LIST,
        "post",
        await send("POST", LIST, who, make({ expiresInDays: 30 })),
      );
      return {
        last4: made.last4,
        createdAt: made.createdAt,
        expiresAt: made.expiresAt,
        id: made.id,
      };
    };
    const first = await draw();
    expect(first.createdAt).toBe("2026-12-03T12:00:00.000Z");
    expect(first.expiresAt).toBe("2027-01-02T12:00:00.000Z");
    expect(await draw()).toEqual(first);
    expect((await post("/__mock/api-keys?session=api-keys-bad", { now: "yesterday" })).status).toBe(
      400,
    );
  });

  it("a person without apikey.create is a 403, and a deployment with no keys a 404 api_keys_disabled", async () => {
    const plain = await session("user");
    await refused(LIST, "post", await send("POST", LIST, plain, make()), 403, "forbidden");
    const off = await session("key-maker", { enabled: false });
    await refused(LIST, "get", await send("GET", LIST, off), 404, "api_keys_disabled");
    await refused(LIST, "post", await send("POST", LIST, off, make()), 404, "api_keys_disabled");
    const nobody = await session("no-access");
    await refused(LIST, "get", await send("GET", LIST, nobody), 403, "no_access");
  });

  it("scopes are capped at what the person holds, and never apikey.create, account.delete or tools.user.add", async () => {
    const who = await session();
    for (const scope of [
      "admin",
      "nonsense",
      "apikey.create",
      "account.delete",
      "tools.user.add",
    ]) {
      await refused(
        LIST,
        "post",
        await send("POST", LIST, who, make({ scopes: ["agent.read", scope] })),
        422,
        "scope_not_grantable",
      );
    }
    for (const bad of [
      { scopes: [] },
      { name: " " },
      { expiresInDays: 0 },
      { expiresInDays: 91 },
      { scopes: ["has space"] },
    ]) {
      expect((await send("POST", LIST, who, make(bad))).status).toBe(400);
    }
    expect((await ok<Listing>(LIST, "get", await send("GET", LIST, who))).keys).toEqual([]);
  });

  it("roles is snapshot by default or follow, both listed as rolesMode, and follow is a 422 where no roles are read", async () => {
    const who = await session();
    const snapshot = await ok<Created>(LIST, "post", await send("POST", LIST, who, make()));
    expect(snapshot.rolesMode).toBe("snapshot");
    const follow = await ok<Created>(
      LIST,
      "post",
      await send("POST", LIST, who, make({ roles: "follow" })),
    );
    expect(follow.rolesMode).toBe("follow");
    const listed = await ok<Listing>(LIST, "get", await send("GET", LIST, who));
    expect(listed.keys.map((k) => k.rolesMode)).toEqual(["follow", "snapshot"]);
    for (const bad of ["Follow", "", 1, true]) {
      expect((await send("POST", LIST, who, make({ roles: bad }))).status).toBe(400);
    }
    const none = await session("key-maker", { enabled: true, followRoles: false });
    await refused(
      LIST,
      "post",
      await send("POST", LIST, none, make({ roles: "follow" })),
      422,
      "follow_roles_unavailable",
    );
    const plain = await ok<Created>(LIST, "post", await send("POST", LIST, none, make()));
    expect(plain.rolesMode).toBe("snapshot");
  });

  it("the listing names the limit of a followed maker's roles, and only where roles are read", async () => {
    const reads = await session();
    const listed = await ok<Listing>(LIST, "get", await send("GET", LIST, reads));
    expect(listed.followRolesMaxAgeHours).toBe(168);
    const none = await session("key-maker", { enabled: true, followRoles: false });
    const without = await ok<Listing>(LIST, "get", await send("GET", LIST, none));
    expect(without.followRolesMaxAgeHours ?? null).toBeNull();
  });

  it("the eleventh key that is still good is a 409 too_many_api_keys, and a store that is down a 503", async () => {
    const who = await session();
    for (let n = 0; n < 10; n++) {
      await ok<Created>(LIST, "post", await send("POST", LIST, who, make({ name: `k${n}` })));
    }
    await refused(LIST, "post", await send("POST", LIST, who, make()), 409, "too_many_api_keys");
    const down = await session("key-maker", { enabled: true, down: true });
    await refused(LIST, "get", await send("GET", LIST, down), 503, "api_keys_unavailable");
  });
});

describe("a person's push devices (ADR 0077), as the mock does them", () => {
  type Listing = components["schemas"]["MyDevices"];
  type Registered = components["schemas"]["RegisteredDevice"];

  const LIST = "/api/me/devices";
  const ONE = "/api/me/devices/{deviceId}";
  /** Made-up values that no answer may show. */
  const ENDPOINT = "sentinel-endpoint-test-only";
  const P256DH = "sentinel-p256dh-test-only";
  const AUTH = "sentinel-auth-test-only";
  const SECRETS = [ENDPOINT, P256DH, AUTH];

  let sessions = 0;
  /** A session of its own, as the web carries it: who it is, and whether the deployment sends push. */
  async function session(me = "user", rules: Record<string, unknown> = { enabled: true }) {
    const name = `devices-${++sessions}`;
    expect((await post(`/__mock/config?me=${me}&session=${name}`)).status).toBe(204);
    expect((await post(`/__mock/devices?session=${name}`, rules)).status).toBe(204);
    return { Cookie: `mock-registry=${name}` };
  }
  const send = (method: string, p: string, headers: Record<string, string>, body?: unknown) =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": "application/json", ...headers },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
  const subscription = (path: string, over: Record<string, unknown> = {}) => ({
    channel: "webpush",
    platform: "web",
    label: "Laptop",
    subscription: {
      endpoint: `https://push.example.test/${path}/${ENDPOINT}`,
      keys: { p256dh: P256DH, auth: AUTH },
    },
    ...over,
  });
  /** The answer is documented and never cached, and holds none of the address. */
  async function ok<T>(template: string, method: string, res: Response): Promise<T> {
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    const text = await res.clone().text();
    for (const secret of SECRETS) expect(text).not.toContain(secret);
    return (await expectDocumented(template, method, res)) as T;
  }
  const refused = async (
    template: string,
    method: string,
    res: Response,
    status: number,
    code?: string,
  ) => {
    expect(res.status).toBe(status);
    const text = await res.clone().text();
    for (const secret of SECRETS) expect(text).not.toContain(secret);
    const body = (await expectDocumented(template, method, res)) as { code?: string };
    expect(body.code).toBe(code);
  };

  it("registerDevice, listMyDevices and deleteDevice: an id, then the view without an address, then nothing", async () => {
    const who = await session();
    const made = await ok<Registered>(
      LIST,
      "post",
      await send("POST", LIST, who, subscription("a")),
    );
    expect(Object.keys(made)).toEqual(["id"]);
    const listed = await ok<Listing>(LIST, "get", await send("GET", LIST, who));
    expect(listed.devices).toHaveLength(1);
    expect(listed.devices[0]).toMatchObject({
      id: made.id,
      channel: "webpush",
      platform: "web",
      label: "Laptop",
    });
    await ok(ONE, "delete", await send("DELETE", `${LIST}/${made.id}`, who));
    expect((await ok<Listing>(LIST, "get", await send("GET", LIST, who))).devices).toEqual([]);
  });

  it("the same address again is the same device, and another session is another person", async () => {
    const who = await session();
    const first = await ok<Registered>(
      LIST,
      "post",
      await send("POST", LIST, who, subscription("a")),
    );
    const again = await ok<Registered>(
      LIST,
      "post",
      await send("POST", LIST, who, subscription("a", { label: "Renamed" })),
    );
    expect(again.id).toBe(first.id);
    const listed = await ok<Listing>(LIST, "get", await send("GET", LIST, who));
    expect(listed.devices).toHaveLength(1);
    expect(listed.devices[0]?.label).toBe("Renamed");
    const other = await session();
    expect((await ok<Listing>(LIST, "get", await send("GET", LIST, other))).devices).toEqual([]);
  });

  it("a device of another person, one that never was and an id that is not one are the same 404", async () => {
    const who = await session("user", { enabled: true, foreignDevice: true });
    expect((await ok<Listing>(LIST, "get", await send("GET", LIST, who))).devices).toEqual([]);
    for (const id of ["0198c2d4-0000-7000-8000-000000000001", "not-an-id"]) {
      await refused(ONE, "delete", await send("DELETE", `${LIST}/${id}`, who), 404);
    }
  });

  it("a deployment that sends no push says 404 notifications_disabled and getConfig says nothing", async () => {
    const who = await session("user", { enabled: false });
    await refused(LIST, "get", await send("GET", LIST, who), 404, "notifications_disabled");
    await refused(
      LIST,
      "post",
      await send("POST", LIST, who, subscription("a")),
      404,
      "notifications_disabled",
    );
    const config = (await (await send("GET", "/api/config", who)).json()) as Record<
      string,
      unknown
    >;
    expect(config.notifications).toBeUndefined();
  });

  it("getConfig gives the channels and the public key of the VAPID pair", async () => {
    const who = await session();
    const config = await ok<components["schemas"]["PublicConfig"]>(
      "/api/config",
      "get",
      await send("GET", "/api/config", who),
    );
    expect(config.notifications?.channels).toEqual(["webpush", "unifiedpush"]);
    expect(config.notifications?.vapidPublicKey).toMatch(/^[A-Za-z0-9_-]{40,}$/);
  });

  it("a person who may not read threads is refused", async () => {
    const who = await session("no-access");
    await refused(LIST, "get", await send("GET", LIST, who), 403, "no_access");
    await refused(LIST, "post", await send("POST", LIST, who, subscription("a")), 403, "no_access");
  });

  it("an endpoint that is not public https is a 422 and is not echoed", async () => {
    const who = await session();
    for (const endpoint of [
      "http://push.example.test/a",
      "https://127.0.0.1/a",
      "https://10.0.0.5/a",
      "https://169.254.169.254/a",
    ]) {
      const body = subscription("a");
      body.subscription.endpoint = endpoint;
      await refused(LIST, "post", await send("POST", LIST, who, body), 422, "invalid_endpoint");
    }
    expect((await ok<Listing>(LIST, "get", await send("GET", LIST, who))).devices).toEqual([]);
  });

  it("the settings are all and English until changed, then what was put", async () => {
    type Settings = components["schemas"]["NotificationSettings"];
    const SETTINGS = "/api/me/notification-settings";
    const who = await session();
    expect(await ok<Settings>(SETTINGS, "get", await send("GET", SETTINGS, who))).toEqual({
      level: "all",
      language: "en",
    });
    const put = await ok<Settings>(
      SETTINGS,
      "put",
      await send("PUT", SETTINGS, who, { level: "needs_you" }),
    );
    expect(put).toEqual({ level: "needs_you", language: "en" });
    expect(await ok<Settings>(SETTINGS, "get", await send("GET", SETTINGS, who))).toEqual(put);
    await refused(
      SETTINGS,
      "put",
      await send("PUT", SETTINGS, who, { level: "inherit" }),
      422,
      "invalid_level",
    );
    await refused(
      SETTINGS,
      "put",
      await send("PUT", SETTINGS, who, { level: "all", language: "fr" }),
      422,
      "invalid_language",
    );
    await refused(SETTINGS, "put", await send("PUT", SETTINGS, who, { level: 1 }), 400);
    expect(await ok<Settings>(SETTINGS, "get", await send("GET", SETTINGS, who))).toEqual(put);
    const off = await session("user", { enabled: false });
    await refused(SETTINGS, "get", await send("GET", SETTINGS, off), 404, "notifications_disabled");
    const none = await session("no-access");
    await refused(SETTINGS, "get", await send("GET", SETTINGS, none), 403, "no_access");
  });

  it("a thread's level is inherit until set, and a thread of another person is a 404", async () => {
    type Level = components["schemas"]["ThreadNotification"];
    const ONE_THREAD = "/api/threads/{threadId}/notifications";
    const who = await session();
    const { threadId: id } = await startThread("hello");
    const at = `/api/threads/${id}/notifications`;
    expect(await ok<Level>(ONE_THREAD, "get", await send("GET", at, who))).toEqual({
      level: "inherit",
    });
    for (const level of ["off", "needs_you", "all", "inherit"]) {
      const put = await ok<Level>(ONE_THREAD, "put", await send("PUT", at, who, { level }));
      expect(put).toEqual({ level });
      expect(await ok<Level>(ONE_THREAD, "get", await send("GET", at, who))).toEqual({ level });
    }
    await refused(
      ONE_THREAD,
      "put",
      await send("PUT", at, who, { level: "loud" }),
      422,
      "invalid_level",
    );
    await refused(
      ONE_THREAD,
      "get",
      await send("GET", "/api/threads/not-a-thread/notifications", who),
      404,
    );
  });

  it("a test push is accepted, goes only to the person's own device, and tells why it cannot go", async () => {
    const TEST = "/api/me/devices/{deviceId}/test";
    const who = await session();
    const made = await ok<Registered>(
      LIST,
      "post",
      await send("POST", LIST, who, subscription("a")),
    );
    await ok(TEST, "post", await send("POST", `${LIST}/${made.id}/test`, who));
    const listed = await ok<Listing>(LIST, "get", await send("GET", LIST, who));
    expect(listed.devices[0]?.lastPushAt).toBeDefined();
    for (const id of [made.id.replace(/.$/, "f"), "not-an-id"]) {
      await refused(TEST, "post", await send("POST", `${LIST}/${id}/test`, who), 404);
    }
    const foreign = await session("user", { enabled: true, foreignDevice: true });
    await refused(
      TEST,
      "post",
      await send("POST", `${LIST}/0198c2d4-0000-7000-8000-000000000001/test`, foreign),
      404,
    );
    for (const [service, status, code] of [
      ["refuses", 409, "push_refused"],
      ["busy", 503, "push_unavailable"],
      ["gone", 409, "device_gone"],
    ] as const) {
      const w = await session("user", { enabled: true, service });
      const device = await ok<Registered>(
        LIST,
        "post",
        await send("POST", LIST, w, subscription("a")),
      );
      const res = await send("POST", `${LIST}/${device.id}/test`, w);
      await refused(TEST, "post", res, status, code);
      const after = await ok<Listing>(LIST, "get", await send("GET", LIST, w));
      expect(after.devices).toHaveLength(service === "gone" ? 0 : 1);
    }
  });

  it("the sixth test push in a row is a 429", async () => {
    const TEST = "/api/me/devices/{deviceId}/test";
    const who = await session();
    const made = await ok<Registered>(
      LIST,
      "post",
      await send("POST", LIST, who, subscription("a")),
    );
    for (let n = 0; n < 5; n++) {
      await ok(TEST, "post", await send("POST", `${LIST}/${made.id}/test`, who));
    }
    await refused(
      TEST,
      "post",
      await send("POST", `${LIST}/${made.id}/test`, who),
      429,
      "rate_limited",
    );
  });

  it("a channel this build does not take is a 422, a bad body a 400, the eleventh device a 409 and a store that is down a 503", async () => {
    const who = await session();
    await refused(
      LIST,
      "post",
      await send("POST", LIST, who, subscription("a", { channel: "ntfy" })),
      422,
      "channel_unavailable",
    );
    await refused(
      LIST,
      "post",
      await send("POST", LIST, who, subscription("a", { channel: ENDPOINT })),
      400,
    );
    for (let n = 0; n < 10; n++) {
      await ok(LIST, "post", await send("POST", LIST, who, subscription(`d${n}`)));
    }
    await refused(
      LIST,
      "post",
      await send("POST", LIST, who, subscription("eleventh")),
      409,
      "too_many_devices",
    );
    const down = await session("user", { enabled: true, sealDown: true });
    await refused(
      LIST,
      "post",
      await send("POST", LIST, down, subscription("a")),
      503,
      "notifications_unavailable",
    );
    expect((await ok<Listing>(LIST, "get", await send("GET", LIST, down))).devices).toEqual([]);
  });
});

describe("a person's memory notes and grants (ADR 0091, slice M1), as the mock does them", () => {
  type Note = components["schemas"]["Memory"];
  type Listing = components["schemas"]["MemoryList"];
  // the generated model calls `default` `default_` and types the `agents` object as `Json`; the wire is the contract's
  type Settings = {
    default: { read: boolean; write: boolean };
    agents: Record<string, { read: boolean; write: boolean }>;
  };

  const NOTES = "/api/me/memories";
  const ONE = "/api/me/memories/{memoryId}";
  const SETTINGS = "/api/me/memory-settings";

  let sessions = 0;
  /** A session of its own; memory is OFF in it until `rules` turn it on, as in a deployment with no `memory` section. */
  async function session(rules: Record<string, unknown> = { enabled: true }) {
    const name = `memory-${++sessions}`;
    expect((await post(`/__mock/config?me=user&session=${name}`)).status).toBe(204);
    expect((await post(`/__mock/memory?session=${name}`, rules)).status).toBe(204);
    return { Cookie: `mock-registry=${name}` };
  }
  const send = (method: string, p: string, headers: Record<string, string>, body?: unknown) =>
    fetch(base + p, {
      method,
      headers: { "Content-Type": "application/json", ...headers },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
  async function ok<T>(template: string, method: string, res: Response): Promise<T> {
    expect(res.status).toBe(200);
    expect(res.headers.get("cache-control")).toBe("private, no-store");
    return (await expectDocumented(template, method, res)) as T;
  }
  const refused = async (
    template: string,
    method: string,
    res: Response,
    status: number,
    code?: string,
  ) => {
    expect(res.status).toBe(status);
    const body = (await expectDocumented(template, method, res)) as { code?: string };
    expect(body.code).toBe(code);
  };
  const write = async (who: Record<string, string>, text: string) =>
    ok<Note>(NOTES, "post", await send("POST", NOTES, who, { text }));

  it("is off until a deployment turns it on: every procedure is a 404 memory_disabled", async () => {
    const off = await session({});
    await refused(NOTES, "get", await send("GET", NOTES, off), 404, "memory_disabled");
    await refused(
      NOTES,
      "post",
      await send("POST", NOTES, off, { text: "x" }),
      404,
      "memory_disabled",
    );
    await refused(
      ONE,
      "patch",
      await send("PATCH", `${NOTES}/m-1`, off, { text: "x" }),
      404,
      "memory_disabled",
    );
    await refused(ONE, "delete", await send("DELETE", `${NOTES}/m-1`, off), 404, "memory_disabled");
    await refused(SETTINGS, "get", await send("GET", SETTINGS, off), 404, "memory_disabled");
    await refused(
      SETTINGS,
      "put",
      await send("PUT", SETTINGS, off, { agent: "coder", read: true, write: true }),
      404,
      "memory_disabled",
    );
  });

  it("writes, lists newest first, pages, edits in place and deletes idempotently", async () => {
    const who = await session();
    const first = await write(who, "  I deploy with Helm ");
    expect(first).toMatchObject({ text: "I deploy with Helm", writtenBy: "person" });
    const second = await write(who, "staging is kestrel");
    const listed = await ok<Listing>(NOTES, "get", await send("GET", NOTES, who));
    expect(listed.total).toBe(2);
    expect(listed.notes.map((n) => n.id)).toEqual([second.id, first.id]);
    expect(listed.nextOffset).toBeUndefined();
    const page = await ok<Listing>(NOTES, "get", await send("GET", `${NOTES}?limit=1`, who));
    expect(page.notes).toHaveLength(1);
    expect(page.nextOffset).toBe(1);
    const edited = await ok<Note>(
      ONE,
      "patch",
      await send("PATCH", `${NOTES}/${first.id}`, who, { text: "I deploy with Kustomize" }),
    );
    expect(edited).toMatchObject({ id: first.id, savedAt: first.savedAt, writtenBy: "person" });
    expect(edited.text).toBe("I deploy with Kustomize");
    await ok(ONE, "delete", await send("DELETE", `${NOTES}/${first.id}`, who));
    await ok(ONE, "delete", await send("DELETE", `${NOTES}/${first.id}`, who));
    await refused(
      ONE,
      "patch",
      await send("PATCH", `${NOTES}/${first.id}`, who, { text: "back" }),
      404,
    );
    expect((await ok<Listing>(NOTES, "get", await send("GET", NOTES, who))).total).toBe(1);
  });

  it("never finds another person's note: an edit is a 404 and a delete a success", async () => {
    const who = await session({ enabled: true, others: 2 });
    const mine = await write(who, "mine");
    const listed = await ok<Listing>(NOTES, "get", await send("GET", NOTES, who));
    expect(listed.notes).toEqual([mine]);
    await refused(
      ONE,
      "patch",
      await send("PATCH", `${NOTES}/m-other-1`, who, { text: "overwritten" }),
      404,
    );
    const never = await send("PATCH", `${NOTES}/m-never-was`, who, { text: "overwritten" });
    expect(never.status).toBe(404);
    await ok(ONE, "delete", await send("DELETE", `${NOTES}/m-other-1`, who));
  });

  it("refuses words that are empty or too long, and holds 200 notes, in fixed words", async () => {
    const who = await session();
    await refused(NOTES, "post", await send("POST", NOTES, who, { text: "  " }), 400, "invalid");
    const long = "z".repeat(1025);
    const res = await send("POST", NOTES, who, { text: long });
    expect(await res.clone().text()).not.toContain("zzz");
    await refused(NOTES, "post", res, 400, "too_long");
    await refused(NOTES, "post", await send("POST", NOTES, who, { text: 7 }), 400);
    for (let n = 0; n < 200; n++) await write(who, `note ${n}`);
    await refused(
      NOTES,
      "post",
      await send("POST", NOTES, who, { text: "one more" }),
      409,
      "too_many",
    );
    const down = await session({ enabled: true, down: true });
    await refused(NOTES, "get", await send("GET", NOTES, down), 503, "memory_unavailable");
  });

  it("is off for every agent until the person turns it on, one agent at a time", async () => {
    const who = await session();
    const fresh = await ok<Settings>(SETTINGS, "get", await send("GET", SETTINGS, who));
    expect(fresh).toEqual({ default: { read: false, write: false }, agents: {} });
    const set = await ok<Settings>(
      SETTINGS,
      "put",
      await send("PUT", SETTINGS, who, { agent: "coder", read: true, write: false }),
    );
    expect(set.agents).toEqual({ coder: { read: true, write: false } });
    expect(set.default).toEqual({ read: false, write: false });
    const off = await ok<Settings>(
      SETTINGS,
      "put",
      await send("PUT", SETTINGS, who, { agent: "coder", read: false, write: false }),
    );
    expect(off.agents.coder).toEqual({ read: false, write: false });
    for (const bad of [
      { agent: "coder", read: "yes", write: true },
      { agent: "coder", read: true },
      { agent: "", read: true, write: true },
      { agent: "a".repeat(129), read: true, write: true },
    ]) {
      await refused(SETTINGS, "put", await send("PUT", SETTINGS, who, bad), 400);
    }
  });

  /** A finished thread of its own with `agent`, made in the session `who`. */
  async function chat(who: Record<string, string>, props: Record<string, unknown> = {}) {
    const threadId = crypto.randomUUID();
    const res = await send("POST", "/agui/agents/adam", who, {
      threadId,
      runId: crypto.randomUUID(),
      state: {},
      messages: [{ id: crypto.randomUUID(), role: "user", content: "hello" }],
      tools: [],
      context: [],
      forwardedProps: props,
    });
    expect(res.status).toBe(200);
    await res.text();
    return threadId;
  }
  const threadNow = async (who: Record<string, string>, id: string) =>
    (await (await send("GET", `/api/threads/${id}`, who)).json()) as { memory?: boolean };
  const switches = async (who: Record<string, string>, id: string) => {
    const doc = (await (await send("GET", `/api/threads/${id}/export`, who)).json()) as {
      events: { kind: string; data: unknown }[];
    };
    return doc.events.filter((e) => e.kind === "memory_switched").map((e) => e.data);
  };
  const SWITCH = "/api/threads/{threadId}/memory";

  it("putThreadMemory: one memory_switched for a change, none for the same value, and a 404 with memory off", async () => {
    const who = await session();
    const id = await chat(who);
    expect((await threadNow(who, id)).memory).toBeUndefined();
    for (const [on, log] of [
      [true, [{ on: true }]],
      [true, [{ on: true }]],
      [false, [{ on: true }, { on: false }]],
    ] as const) {
      const res = await send("PUT", `/api/threads/${id}/memory`, who, { on });
      expect(await ok(SWITCH, "put", res)).toEqual({ on });
      expect((await threadNow(who, id)).memory ?? false).toBe(on);
      expect(await switches(who, id)).toEqual(log);
    }
    for (const bad of [{}, { on: "yes" }, { on: 1 }]) {
      await refused(SWITCH, "put", await send("PUT", `/api/threads/${id}/memory`, who, bad), 400);
    }
    const off = await session({});
    const other = await chat(off);
    const res = await send("PUT", `/api/threads/${other}/memory`, off, { on: true });
    await refused(SWITCH, "put", res, 404, "memory_disabled");
  });

  it("starts a new chat with the switch on for an agent the person allowed, and never a temporary one", async () => {
    const who = await session();
    const before = await chat(who);
    await send("PUT", SETTINGS, who, { agent: "adam", read: true, write: false });
    const after = await chat(who);
    expect((await threadNow(who, after)).memory).toBe(true);
    expect(await switches(who, after)).toEqual([{ on: true }]);
    // a chat that exists keeps its switch
    expect((await threadNow(who, before)).memory).toBeUndefined();
    const temporary = await chat(who, { "vymalo.temporary": true });
    expect((await threadNow(who, temporary)).memory).toBeUndefined();
    const res = await send("PUT", `/api/threads/${temporary}/memory`, who, { on: true });
    await refused(SWITCH, "put", res, 422);
    const off = await send("PUT", `/api/threads/${temporary}/memory`, who, { on: false });
    expect(await ok(SWITCH, "put", off)).toEqual({ on: false });
  });
});
