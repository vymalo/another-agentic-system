import { describe, expect, it } from "vitest";
import { decide, fold, parseAnswer } from "./checkpoints";
import { Projector } from "./projection";
import type { components } from "./schema-types";

type Event = components["schemas"]["Event"];

/*
 * The mock's checkpoint, on the same cases as the real one: `TeamLedger::decide_checkpoint` (orch-core, `tests/team_checkpoint.rs`),
 * `App::decide_checkpoint` (orch-app, `tests/checkpoints.rs`) and the projection's `tests/team_checkpoint.rs`
 * (orch-agui-projection). The frames the projector says are the ones that test holds, case for case.
 */

const THREAD = "00000000-0000-7000-8000-000000000001";
const user = { type: "user" as const, name: "alice@example.com" };
const system = { type: "system" as const, name: "orchestrator" };
const agent = { type: "agent" as const, name: "coder" };

const at = (n: number) => `2026-01-01T00:00:${String(n).padStart(2, "0")}Z`;
const event = (
  n: number,
  kind: Event["kind"],
  actor: Event["actor"],
  data: Record<string, unknown>,
): Event => ({
  seq: n,
  threadId: THREAD,
  at: at(n),
  kind,
  actor,
  data: data as Event["data"],
});

const asked = (n: number, checkpoint: number, reason = "review the plan <b>first</b>") =>
  event(n, "team_checkpoint", agent, { member: "coder-a", reason, checkpoint });
const answered = (n: number) =>
  event(n, "team_checkpoint", user, { member: "coder-a", decision: { kind: "continue" } });
const formed = event(0, "team_formed", system, {
  lead: "lead",
  members: ["lead", "coder-a", "coder-b"].map((name) => ({ name })),
});
const waiting = (): Event[] => [
  event(1, "user_message", user, { text: "build it", messageId: "m-1", runId: "r-1" }),
  { ...formed, seq: 2 },
  asked(3, 1),
  event(4, "thread_state", system, { state: "blocked" }),
];

const info = { threadId: THREAD, title: "t", target: { agentId: "plain" } };
const frames = (log: Event[]) => {
  const projector = new Projector(info);
  return log.flatMap((e) => projector.apply(e)).map((f) => f.event);
};
const cards = (list: Record<string, unknown>[]) =>
  list.filter((e) => e.type === "ACTIVITY_SNAPSHOT" && e.activityType === "vymalo.checkpoint");

describe("the frames of a checkpoint", () => {
  it("is a pending card and an interrupt with reason checkpoint, with no schema and the core's words", () => {
    const list = frames(waiting());
    expect(cards(list)).toEqual([
      expect.objectContaining({
        messageId: "checkpoint-1",
        replace: true,
        content: {
          checkpoint: 1,
          member: "coder-a",
          reason: "review the plan <b>first</b>",
          state: "pending",
          at: at(3),
        },
      }),
    ]);
    const end = list.at(-1) as { type: string; outcome: { interrupts: Record<string, unknown>[] } };
    expect(end.type).toBe("RUN_FINISHED");
    expect(end.outcome.interrupts).toEqual([
      { id: "int-3", reason: "checkpoint", message: "@coder-a asked for a checkpoint" },
    ]);
  });

  it("says the same card again for an answer, and ends the run when the thread is done", () => {
    const log = [...waiting(), answered(5)];
    const list = frames(log);
    const said = cards(list);
    expect(said).toHaveLength(2);
    expect(said[1]).toMatchObject({
      messageId: "checkpoint-1",
      content: { state: "continued", decision: { kind: "continue" }, at: at(5) },
    });
    expect(list.at(-1)?.type).not.toBe("RUN_FINISHED");
    const done = frames([...log, event(6, "thread_state", system, { state: "done" })]);
    expect(done.at(-1)).toMatchObject({ type: "RUN_FINISHED", outcome: { type: "success" } });
  });

  it("is superseded by a message of the person, a later checkpoint and a hand-off", () => {
    const states = (log: Event[]) =>
      cards(frames(log)).map((c) => (c as { content: { state: string } }).content.state);
    expect(
      states([
        ...waiting(),
        event(5, "user_message", user, { text: "never mind", messageId: "m-2", runId: "r-2" }),
      ]),
    ).toEqual(["pending", "superseded"]);
    expect(states([...waiting(), asked(5, 2, "again")])).toEqual([
      "pending",
      "superseded",
      "pending",
    ]);
    expect(
      states([
        ...waiting(),
        event(5, "handoff_proposed", agent, { from: "lead", to: ["coder-b"], proposal: 1 }),
      ]),
    ).toEqual(["pending", "superseded"]);
  });

  it("numbers a checkpoint written before numbers by the log", () => {
    const old = event(3, "team_checkpoint", agent, { member: "coder-a" });
    const list = frames([waiting()[0] as Event, old, waiting()[3] as Event]);
    expect(cards(list)[0]).toMatchObject({ messageId: "checkpoint-1", content: { reason: "" } });
  });
});

describe("the answer to a checkpoint", () => {
  const taken = (log: Event[], n: number, body: unknown = { decision: "continue" }) =>
    decide(log, n, parseAnswer(body));

  it("is the checkpoint's number and what was written, by the person", () => {
    expect(taken(waiting(), 1)).toEqual({
      answer: { checkpoint: 1, decision: "continue" },
      events: [
        {
          kind: "team_checkpoint",
          by: "person",
          data: { member: "coder-a", decision: { kind: "continue" } },
        },
      ],
    });
  });

  it("refuses with the codes of the orchestrator", () => {
    const refusal = (r: ReturnType<typeof taken>) =>
      "refusal" in r
        ? { status: r.refusal.status, code: (r.refusal.body as { code?: string }).code }
        : r;
    expect(refusal(taken(waiting(), 2))).toEqual({ status: 409, code: "stale_checkpoint" });
    expect(refusal(taken([...waiting(), answered(5)], 1))).toEqual({
      status: 409,
      code: "no_pending_checkpoint",
    });
    expect(refusal(taken([event(1, "user_message", user, { text: "hi" })], 1))).toEqual({
      status: 422,
      code: "not_team_thread",
    });
    expect(
      refusal(
        taken(
          [
            ...waiting(),
            event(5, "user_message", user, { text: "hi", messageId: "m-2", runId: "r-2" }),
          ],
          1,
        ),
      ),
    ).toEqual({ status: 409, code: "no_pending_checkpoint" });
  });

  it("reads one answer, and quotes nothing of what else was sent", () => {
    for (const body of [
      {},
      { decision: "stop" },
      { decision: "approve" },
      { note: "SECRET" },
      null,
    ]) {
      const parsed = parseAnswer(body);
      expect("refusal" in parsed).toBe(true);
      expect(JSON.stringify(parsed)).not.toContain("SECRET");
    }
    expect(fold(waiting()).pending).toEqual({ n: 1, member: "coder-a" });
  });
});
