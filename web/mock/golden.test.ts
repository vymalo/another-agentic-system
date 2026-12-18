import { readdirSync, readFileSync } from "node:fs";
import type { AddressInfo } from "node:net";
import path from "node:path";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import {
  connect,
  type Frame,
  frames,
  isTerminal,
  postRun,
  RELEASE_CHANNELS_URI,
} from "./agui-client";
import { type Frame as ProjectedFrame, Projector } from "./projection";
import { overRpc } from "./rpc-client";
import type { components } from "./schema-types";
import { createMockServer } from "./server";

/** The mock serves the API as RPC (ADR 0125): the calls below are the routes' words, sent as their procedures. */
const fetch = overRpc();

/**
 * The mock must tell the same story as the real orchestrator. Each scenario of golden.rs is
 * driven through the mock's AG-UI routes, and the connect stream a viewer reads must be the
 * golden of docs/api/examples/agui (`<name>.agui.json`, written by orch-agui-projection from the
 * golden event log). The ids a client chooses are the ones the golden has (`evt-1`, `run-5`); what
 * is legitimately different is normalised: the thread id, the user's and the agent's names (the
 * mock's `reviewer` plays the orchestrator test's `plain`), an agent message's id and the time of
 * an activity (`at`: the mock's clock is real, the golden's is fixed; both must have one).
 */

type Thread = components["schemas"]["Thread"];
type Event = components["schemas"]["Event"];

const DIR = path.resolve(import.meta.dirname, "../../docs/api/examples/agui");
const server = createMockServer({ stepMs: 2, keepaliveMs: 1000 });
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

async function thread(id: string): Promise<Thread> {
  return (await (await fetch(`${base}/api/threads/${id}`)).json()) as Thread;
}

async function waitForState(id: string, state: Thread["state"]) {
  for (let i = 0; i < 500; i++) {
    if ((await thread(id)).state === state) return;
    await new Promise((r) => setTimeout(r, 5));
  }
  throw new Error(`thread ${id} never reached ${state}`);
}

/** Waits until the thread's log has `n` events (a job that follows another's end has no state of its own to wait for). */
async function waitForSeq(id: string, n: number) {
  for (let i = 0; i < 1000; i++) {
    if ((await thread(id)).lastSeq >= n) return;
    await new Promise((r) => setTimeout(r, 5));
  }
  throw new Error(`thread ${id} never reached event ${n}`);
}

async function writeDescription(id: string, description: string): Promise<Thread> {
  const res = await fetch(`${base}/api/threads/${id}`, {
    method: "PATCH",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ description }),
  });
  expect(res.status).toBe(200);
  return (await res.json()) as Thread;
}

async function rename(id: string, title: string): Promise<Thread> {
  const res = await fetch(`${base}/api/threads/${id}`, {
    method: "PATCH",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ title }),
  });
  expect(res.status).toBe(200);
  return (await res.json()) as Thread;
}

let n = 0;
const newThreadId = () => `00000000-0000-4000-8000-${String(++n).padStart(12, "0")}`;

/**
 * The two catalogs of the `catalog` scenario, as the orchestrator's golden recorded them (the
 * `ui_catalog` events of catalog.events.json: version 1, then 2): the digests the stream names
 * are theirs, and the mock recomputes them, so the two canonical JSONs agree on these catalogs too.
 */
function goldenCatalogs(): Record<string, unknown>[] {
  const log = JSON.parse(
    readFileSync(path.join(DIR, "..", "catalog.events.json"), "utf8"),
  ) as Event[];
  return log.filter((e) => e.kind === "ui_catalog").map((e) => e.data as Record<string, unknown>);
}

/** The scenarios of golden.rs, driven through the mock's AG-UI run route. Returns the final state. */
const SCENARIOS: Record<string, (id: string) => Promise<{ agent: string; last: Thread["state"] }>> =
  {
    echo: async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "echo hi" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    ask: async (id) => {
      const first = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "ask about branches" }],
      });
      expect(first.status).toBe(200);
      await waitForState(id, "blocked");
      const answer = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-5",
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
      return { agent: "reviewer", last: "done" };
    },
    cancel: async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "slow work" }],
      });
      expect(res.status).toBe(200);
      await waitForState(id, "working");
      expect((await fetch(`${base}/api/threads/${id}/cancel`, { method: "POST" })).status).toBe(
        200,
      );
      return { agent: "reviewer", last: "cancelled" };
    },
    fail: async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "fail please" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "failed" };
    },
    talk: async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "talk to me" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // the model's suggestions after the job's end (ADR 0035, amended 2026-11-28): `thread_suggested`
    // is the log's eighth event, after the `done` that `waitForState` returns at
    suggestions: async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "suggest talk to me" }],
      });
      expect(res.status).toBe(200);
      await waitForSeq(id, 8);
      return { agent: "reviewer", last: "done" };
    },
    // a file the agent hands over (ADR 0032): the artifact holds the reference to the kept file
    file: async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "file make a chart" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // a surface, the question, and the owner's action on the surface (not a message, not a resume)
    a2ui: async (id) => {
      const first = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "ui pick one" }],
      });
      expect(first.status).toBe(200);
      await waitForState(id, "blocked");
      const action = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-2",
        messages: [],
        forwardedProps: {
          a2uiAction: {
            userAction: {
              name: "go",
              surfaceId: "s1",
              sourceComponentId: "go",
              context: { choice: "a" },
            },
          },
        },
      });
      expect(action.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // the verification gate (ADR 0018): red, sent back, green on attempt 2 of 3
    "verify-green": async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "verify-red-once fix the login" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // three attempts whose checks all fail: the run ends in RUN_ERROR checks_failed
    "verify-red": async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "verify-red fix the login" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "failed" };
    },
    // the verifier agent of the gate (ADR 0018, MVP slice 10): findings once, then a pass; the
    // verifier is a subagent of its own. Both goldens have the same first message, which the mock
    // cannot tell apart, so the red one is spelled `verify-reviewed-red` (normalise puts it back)
    "verify-verifier-green": async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "verify-reviewed fix the login" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // three attempts the verifier never passes: the run ends in RUN_ERROR checks_failed
    "verify-verifier-red": async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "verify-reviewed-red fix the login" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "failed" };
    },
    // CI on the pushed commit (ADR 0017): a red `ci/build`, the agent sent back, a green one
    ci: async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "verify-ci fix the login" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // a thread is a conversation (ADR 0020): a message on a finished thread starts its next job
    followup: async (id) => {
      const first = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "echo hi" }],
      });
      expect(first.status).toBe(200);
      await waitForState(id, "done");
      const second = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-6",
        messages: [{ id: "evt-6", role: "user", content: "echo now add tests" }],
      });
      expect(second.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // a stopped thread is not closed either
    "followup-after-cancel": async (id) => {
      const first = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "slow work" }],
      });
      expect(first.status).toBe(200);
      await waitForState(id, "working");
      expect((await fetch(`${base}/api/threads/${id}/cancel`, { method: "POST" })).status).toBe(
        200,
      );
      await waitForState(id, "cancelled");
      const second = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-5",
        messages: [{ id: "evt-5", role: "user", content: "echo never mind, do this" }],
      });
      expect(second.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // a message sent while the agent works (ADR 0036): the agent lists `steer/v1`, so its running
    // task reads the message at its next step and the job is still one job
    steer: async (id) => {
      const first = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "steerable refactor the parser" }],
      });
      expect(first.status).toBe(200);
      await waitForState(id, "working");
      const second = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-2",
        messages: [{ id: "msg-2", role: "user", content: "you were wrong since line 1" }],
        forwardedProps: { "vymalo.send": "steer" },
      });
      expect(second.status).toBe(200);
      await waitForSeq(id, 4);
      expect((await fetch(`${base}/__mock/release?thread=${id}`, { method: "POST" })).status).toBe(
        204,
      );
      await waitForSeq(id, 7);
      return { agent: "reviewer", last: "done" };
    },
    // `interrupt` cancels the task and starts the next job with the message; the abandoned job is
    // never `done` or `cancelled`
    "stop-and-send": async (id) => {
      const first = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "slow refactor the parser" }],
      });
      expect(first.status).toBe(200);
      await waitForState(id, "working");
      const second = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-2",
        messages: [{ id: "msg-2", role: "user", content: "echo do X instead" }],
        forwardedProps: { "vymalo.send": "interrupt" },
      });
      expect(second.status).toBe(200);
      await waitForSeq(id, 9);
      return { agent: "reviewer", last: "done" };
    },
    // the UI's catalog (ADR 0023): the first run carries version 1, the next job version 2, the
    // third job version 1 again (an older screen): recorded once each, current stays 2
    catalog: async (id) => {
      const [v1, v2] = goldenCatalogs();
      const run = async (n: number, text: string, catalog: unknown) => {
        const res = await postRun(base, "reviewer", {
          threadId: id,
          runId: `run-${n}`,
          messages: [{ id: `msg-${n}`, role: "user", content: text }],
          forwardedProps: { "vymalo.uiCatalog": catalog },
        });
        expect(res.status).toBe(200);
        await waitForState(id, "done");
      };
      await run(1, "echo hi", v1);
      await run(2, "echo again", v2);
      await run(3, "echo once more", v1);
      return { agent: "reviewer", last: "done" };
    },
    // nested steps (ADR 0025, MVP slice 5): a sub-agent step with a command under it
    steps: async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "steps run the tests" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // a step that is waiting when the agent asks: its subagent suspends with the invocation
    "steps-ask": async (id) => {
      const first = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "steps-ask clean the build" }],
      });
      expect(first.status).toBe(200);
      await waitForState(id, "blocked");
      const answer = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-7",
        messages: [],
        resume: [
          {
            interruptId: "int-5",
            status: "resolved",
            payload: { askId: "int-5", answers: [{ id: "answer", value: "yes" }] },
          },
        ],
      });
      expect(answer.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // working text and the answer (ADR 0031): the log marks the words before a tool call `working`
    // and the reply that ends the turn `answer`; the AG-UI START says it in `vymalo.purpose`
    working: async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "stream-words go" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // what the agent's model thought before it answered (ADR 0044): one `agent_reasoning`, then the reply
    reasoning: async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "reasoning go" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // the agent announces its answer with the `turn_output` tool (ADR 0031, the amendment): the
    // log marks the announcement `answer, turn_output` and the closing line `working`
    "turn-output": async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "turn-output go" }],
      });
      expect(res.status).toBe(200);
      return { agent: "reviewer", last: "done" };
    },
    // a person renames the thread while it works, cancels it, and renames it again (`patchThread`)
    title: async (id) => {
      const first = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "slow work" }],
      });
      expect(first.status).toBe(200);
      await waitForState(id, "working");
      await rename(id, "Fix the login");
      expect((await fetch(`${base}/api/threads/${id}/cancel`, { method: "POST" })).status).toBe(
        200,
      );
      await waitForState(id, "cancelled");
      await rename(id, "Fix the login page");
      return { agent: "reviewer", last: "cancelled" };
    },
    // the model describes the thread after its job ends, then a person clears the description
    description: async (id) => {
      const res = await postRun(base, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "describe talk to me" }],
      });
      expect(res.status).toBe(200);
      for (let i = 0; i < 500 && !(await thread(id)).description; i++) {
        await new Promise((r) => setTimeout(r, 5));
      }
      expect((await thread(id)).description).toBe("The person wants a plan for a test.");
      expect((await writeDescription(id, "")).description).toBeUndefined();
      return { agent: "reviewer", last: "done" };
    },
    release: async (id) => {
      const res = await postRun(base, "coder", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "echo ship it" }],
        forwardedProps: { [RELEASE_CHANNELS_URI]: { release: "staging" } },
      });
      expect(res.status).toBe(200);
      return { agent: "coder", last: "done" };
    },
  };

/**
 * Every activity's `at` becomes `<timestamp>`; one without it fails the comparison. So does a
 * step or ask's `startedAt` (a `vymalo.step` and a `vymalo.ask` have both).
 */
function untimed(list: Frame[]): Frame[] {
  return list.map((frame) => {
    // when a message or an invocation began (`vymalo.at` of the START's metadata): the log's time, a real
    // clock in the mock and a fixed one in the golden
    const meta = frame.event.metadata;
    const f =
      typeof meta === "object" && meta !== null && "vymalo.at" in meta
        ? { ...frame, event: { ...frame.event, metadata: { ...meta, "vymalo.at": "<timestamp>" } } }
        : frame;
    // when a model call was reported (`at` of a usage CUSTOM's value), as an activity's time
    const value = f.event.value;
    if (f.event.type === "CUSTOM" && typeof value === "object" && value !== null && "at" in value) {
      expect(typeof (value as Record<string, unknown>).at).toBe("string");
      return { ...f, event: { ...f.event, value: { ...value, at: "<timestamp>" } } };
    }
    const content = f.event.content;
    if (f.event.type !== "ACTIVITY_SNAPSHOT" || typeof content !== "object" || content === null) {
      return f;
    }
    const at = (content as Record<string, unknown>).at;
    if (at === undefined) return f;
    expect(typeof at).toBe("string");
    const timed: Record<string, unknown> = { ...content, at: "<timestamp>" };
    if (f.event.activityType === "vymalo.step" || f.event.activityType === "vymalo.ask") {
      expect(typeof timed.startedAt).toBe("string");
      timed.startedAt = "<timestamp>";
    }
    return { ...f, event: { ...f.event, content: timed } };
  });
}

/**
 * A replay says the title the thread has when the viewer connects, in every snapshot before a
 * rename (docs/api/agui/thread/titles.md); the golden's projection starts from the first message's
 * words, which is what the thread was created with. Until the first rename's own frame the
 * golden's title is put back.
 */
function atCreation(list: Frame[], name: string): Frame[] {
  if (name !== "title") return list;
  const log = JSON.parse(
    readFileSync(path.join(DIR, "..", `${name}.events.json`), "utf8"),
  ) as Event[];
  const rename = log.find((e) => e.kind === "thread_titled");
  const created = log.find((e) => e.kind === "user_message");
  if (!rename || !created) throw new Error("the golden has no rename or no message");
  // the first rename's own frame is the snapshot with its seq as the resume point
  const cut = list.findIndex((f) => f.id === rename.seq);
  expect(cut).toBeGreaterThan(0);
  return list.map((f, i) => {
    if (i >= cut || f.event.type !== "STATE_SNAPSHOT") return f;
    const snapshot = f.event.snapshot as { thread: Record<string, unknown> };
    const thread = { ...snapshot.thread, title: String(created.data.text) };
    return { ...f, event: { ...f.event, snapshot: { ...snapshot, thread } } };
  });
}

/** Names and ids that legitimately differ between the mock and the golden. */
function normalise(list: Frame[], threadId: string): Frame[] {
  const text = JSON.stringify(list)
    .replaceAll(threadId, "<thread-id>")
    .replaceAll("dev@example.com", "alice@example.com")
    .replaceAll('"reviewer"', '"plain"')
    // the golden's stand-in for the default agent is named `coder` (its scripted agent in orch-e2e); the mock's is Adam,
    // which a run on `coder` reaches through its alias and creates the thread under (ADR 0049)
    .replaceAll('"adam"', '"coder"')
    // the verifier agent of the mock is `verifier`, the golden's is named `reviewer`
    .replaceAll('"name":"verifier"', '"name":"reviewer"')
    .replaceAll("verify-reviewed-red fix", "verify-reviewed fix")
    // the mock picks the script of `stream` by its first word, which the golden's message lacks
    .replaceAll("stream write fibonacci", "write fibonacci")
    // likewise `describe`, the script that has the model describe the thread
    .replaceAll("describe talk to me", "talk to me")
    // and `suggest`, the script that has the model suggest what to say next
    .replaceAll("suggest talk to me", "talk to me");
  const out = JSON.parse(text) as Frame[];
  // the mock names agent messages m-<n>; the golden msg-<seq of the END frame>, and think-<seq> for the
  // reasoning (ADR 0044), which ends with a REASONING_END
  const seqOf = new Map<string, string>();
  for (const f of out) {
    const id = f.event.messageId;
    if (typeof id !== "string" || !id.startsWith("m-")) continue;
    if (f.event.type === "TEXT_MESSAGE_END") seqOf.set(id, `msg-${f.id ?? 0}`);
    if (f.event.type === "REASONING_END") seqOf.set(id, `think-${f.id ?? 0}`);
  }
  return JSON.parse(
    JSON.stringify(out).replace(/"m-\d+"/g, (m) => `"${seqOf.get(JSON.parse(m) as string)}"`),
  ) as Frame[];
}

/**
 * The scenarios that fork a thread (ADR 0029). The mock has no route to fork one at a point the
 * golden's log names, so these are not driven through its server: its projection reads the golden
 * event log, which holds the copy of the parent's events, the `thread_forked` event and the fork's
 * own life, and must produce the golden stream. (The description scenario is driven: the mock's
 * `describe` script has the model describe the thread, and `patchThread` clears it.)
 */
const FORKS = ["fork", "fork-blocked"];

/**
 * The scenarios of the MCP servers attached to a thread (ADR 0024): `tools-attach`, and `tools-relay`,
 * a relayed call as one step with the server's icon. The mock server has no route to attach one yet
 * (the composer's picker brings it), so it is not driven through its server: its projection reads the
 * golden event log and must produce the golden stream.
 */
const TOOLS = ["tools-attach", "tools-relay"];

/**
 * The scenario of the agents a message mentions (ADR 0026): `mentions` reaches the log only through
 * `forwardedProps["vymalo.mentions"]` of a run, which the mock server does not read yet (the
 * composer brings it), so it is not driven through its server either: its projection reads the golden
 * event log and must produce the golden stream, `vymalo.mentions` on the user message included.
 */
const MENTIONS = ["mentions"];

/**
 * The scenario of an agent asking another (ADR 0026, `ask_agent`): `ask-agent`, an asked agent as a
 * subagent nested under the one that asked, with its `vymalo.ask` activity. It comes from the thread
 * tools' MCP endpoint, which the mock server does not have, so its projection reads the golden event
 * log and must produce the golden stream.
 */
const ASKS = ["ask-agent"];

/**
 * The scenario of token usage (ADR 0056): `usage`, call reports of the agent and of a sub-agent step
 * and the task's totals, as `vymalo.usage`, `vymalo.usage_total` and `RUN_FINISHED.usage`. Its task
 * and call ids are the orchestrator test's, which the mock's `usage` script does not copy, so its
 * projection reads the golden event log and must produce the golden stream.
 */
const USAGE = ["usage"];

/**
 * The scenario of a plan sent again (UI catalog version 8): `a2ui-again`, one surface made, made again
 * whole, edited, deleted and made once more. The mock's scripts do not send it, so its projection
 * reads the golden event log and must produce the golden stream.
 */
const AGAIN = ["a2ui-again"];

/**
 * Child sessions (ADR 0072, #332): a helper session as a subagent and a card in the parent, a child
 * thread's own card, and what a person asks of one (start, close). The mock server serves them
 * (`mock/sessions.ts`), but the goldens are hand-written logs no real agent produced, so their
 * projection reads the golden event log and must produce the golden stream.
 */
const SESSIONS = [
  "sessions",
  "sessions-child",
  "sessions-failed",
  "sessions-person",
  "sessions-person-child",
  "sessions-start-failed",
];

/** The events golden with its placeholders made real, as the Rust golden test makes them. */
function forkLog(name: string): Event[] {
  const raw = JSON.parse(
    readFileSync(path.join(DIR, "..", `${name}.events.json`), "utf8"),
  ) as Event[];
  return raw.map((e) => ({
    ...e,
    at: new Date((1_800_000_000 + e.seq) * 1000).toISOString(),
    data: e.kind === "agent_message" ? { ...e.data, messageId: `msg-${e.seq}` } : e.data,
  }));
}

describe("the mock's projection against the AG-UI goldens of a fork, a description, attached servers, mentions and usage", () => {
  // the description's log too: the projection alone, from the events the orchestrator wrote
  for (const name of [
    ...FORKS,
    ...TOOLS,
    ...MENTIONS,
    ...ASKS,
    ...USAGE,
    ...AGAIN,
    ...SESSIONS,
    "description",
    // the model's suggestions after the job's end (ADR 0035, amended 2026-11-28): a card of its
    // own, `suggestions-1`, in a producer-initiated run that closes at once
    "suggestions",
  ]) {
    it(`reads the golden log and tells the golden stream: ${name}`, () => {
      const log = forkLog(name);
      // the thread's title is the first message's first line, as the golden test of the real
      // projection takes it (the fork's own `thread_forked` then says the parent's)
      const first = log.find((e) => e.kind === "user_message");
      const projector = new Projector({
        threadId: "<thread-id>",
        title: String(first?.data.text ?? "").split("\n")[0] ?? "",
        target: { agentId: "plain" },
        // the one golden that is a child thread's own log: the helper it is a session of
        ...(name === "sessions-person-child" ? { child: { agent: "helper", keepOpen: true } } : {}),
      });
      const told: ProjectedFrame[] = log.flatMap((e) => projector.apply(e));
      // the child threads the goldens of sessions name, which the Rust test turns into placeholders
      const golden = JSON.parse(
        readFileSync(path.join(DIR, `${name}.agui.json`), "utf8")
          .replaceAll("<second-child-thread-id>", "00000000-0000-7000-8000-000000000004")
          .replaceAll("<child-thread-id>", "00000000-0000-7000-8000-000000000003"),
      ) as Frame[];
      expect(untimed(told as Frame[])).toEqual(untimed(golden));
      expect(projector.runOpen).toBe(false);
    });
  }
});

describe("the mock server against the AG-UI goldens", () => {
  it("has a scenario for every golden event log", () => {
    const files = readdirSync(path.join(DIR, ".."))
      .filter((f) => f.endsWith(".events.json"))
      .map((f) => f.replace(/\.events\.json$/, ""))
      .filter(
        (f) =>
          !FORKS.includes(f) &&
          !TOOLS.includes(f) &&
          !MENTIONS.includes(f) &&
          !ASKS.includes(f) &&
          !USAGE.includes(f) &&
          !AGAIN.includes(f) &&
          !SESSIONS.includes(f),
      );
    expect(files.sort()).toEqual(Object.keys(SCENARIOS).sort());
  });

  for (const [name, run] of Object.entries(SCENARIOS)) {
    it(`a viewer reads the golden stream: ${name}`, async () => {
      const golden = JSON.parse(
        readFileSync(path.join(DIR, `${name}.agui.json`), "utf8"),
      ) as Frame[];
      const id = newThreadId();
      const { last } = await run(id);
      await waitForState(id, last);
      const viewer = await frames(await connect(base, id, { mode: "run" }));
      expect(untimed(atCreation(normalise(viewer, id), name))).toEqual(untimed(golden));
    });
  }

  // Live text (ADR 0027): the pieces of a reply are heard only by a viewer that is connected
  // while it is written (they are not in the log), so this one connects at once and reads on.
  // The golden is docs/api/examples/agui/stream.agui.json, written from `stream.feed.json`.
  it("a viewer connected while the reply is written reads the golden stream: stream", async () => {
    const slow = createMockServer({ stepMs: 80, keepaliveMs: 1000 });
    await new Promise<void>((r) => slow.listen(0, "127.0.0.1", r));
    // nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
    const url = `http://127.0.0.1:${(slow.address() as AddressInfo).port}`;
    try {
      const id = newThreadId();
      const res = await postRun(url, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "stream write fibonacci in rust" }],
      });
      expect(res.status).toBe(200);
      const viewer = await frames(await connect(url, id), isTerminal);
      const golden = JSON.parse(
        readFileSync(path.join(DIR, "stream.agui.json"), "utf8"),
      ) as Frame[];
      expect(untimed(normalise(viewer, id))).toEqual(untimed(golden));
      // and a viewer that connects after the reply reads it plainly: the log has it once, whole
      const later = await frames(await connect(url, id, { mode: "run" }));
      const said = later.filter(
        (f) => f.event.type === "TEXT_MESSAGE_CONTENT" && f.event.messageId !== "evt-1",
      );
      expect(said.map((f) => f.event.delta)).toEqual(["Fibonacci in Rust."]);
      expect(JSON.stringify(later)).not.toContain("vymalo.live");
    } finally {
      slow.closeAllConnections();
      await new Promise<void>((r) => slow.close(() => r()));
    }
  });

  // Live reasoning (ADR 0044): what the model thinks is heard only by a viewer that is connected while it is written;
  // the golden is docs/api/examples/agui/reasoning-live.agui.json, written from `reasoning-live.feed.json`.
  it("a viewer connected while the model thinks reads the golden stream: reasoning-live", async () => {
    const slow = createMockServer({ stepMs: 80, keepaliveMs: 1000 });
    await new Promise<void>((r) => slow.listen(0, "127.0.0.1", r));
    // nosemgrep: opt.opengrep-rules.typescript.react.security.react-insecure-request -- loopback test server, never leaves the runner
    const url = `http://127.0.0.1:${(slow.address() as AddressInfo).port}`;
    try {
      const id = newThreadId();
      const res = await postRun(url, "reviewer", {
        threadId: id,
        runId: "run-1",
        messages: [{ id: "evt-1", role: "user", content: "reasoning go" }],
      });
      expect(res.status).toBe(200);
      const viewer = await frames(await connect(url, id), isTerminal);
      const golden = JSON.parse(
        readFileSync(path.join(DIR, "reasoning-live.agui.json"), "utf8"),
      ) as Frame[];
      expect(untimed(normalise(viewer, id))).toEqual(untimed(golden));
      // and a viewer that connects after it reads the reasoning plainly: the log has it once, whole
      const later = await frames(await connect(url, id, { mode: "run" }));
      const said = later.filter((f) => f.event.type === "REASONING_MESSAGE_CONTENT");
      expect(said.map((f) => f.event.delta)).toEqual([
        "The user wants a reply streamed as it is written, so I should answer in pieces.",
      ]);
      expect(JSON.stringify(later)).not.toContain("vymalo.live");
    } finally {
      slow.closeAllConnections();
      await new Promise<void>((r) => slow.close(() => r()));
    }
  });

  it("a viewer that reconnects with Last-Event-ID is sent the preamble and the rest", async () => {
    const id = newThreadId();
    await postRun(base, "reviewer", {
      threadId: id,
      runId: "run-1",
      messages: [{ id: "evt-1", role: "user", content: "echo hi" }],
    });
    await waitForState(id, "done");
    const all = await frames(await connect(base, id, { mode: "run" }));
    // held the first two log events; the rest is the run's second half, under the same run
    const held = all.filter((f) => f.id !== undefined && f.id <= 2);
    const rest = await frames(await connect(base, id, { mode: "run", lastEventId: 2 }));
    expect(rest.slice(0, 3).map((f) => f.event.type)).toEqual([
      "RUN_STARTED",
      "SUBAGENT_STARTED",
      "STATE_SNAPSHOT",
    ]);
    expect(rest[0]?.event.runId).toBe("run-1");
    expect(rest.slice(0, 3).every((f) => f.id === undefined)).toBe(true);
    // what the client held (up to the frame with id 2) plus what came after the preamble is the stream
    const tail = rest.slice(3);
    const heldFrames = all.slice(0, all.findIndex((f) => f.id === 2) + 1);
    expect(held.length).toBe(2);
    expect([...heldFrames, ...tail]).toEqual(all);
  });
});
