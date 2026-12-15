import { describe, expect, it } from "vitest";
import { decide, fold, parseAnswer } from "./handoffs";
import { Projector } from "./projection";
import type { components } from "./schema-types";

type Event = components["schemas"]["Event"];

/*
 * The mock's hand-off, on the same cases as the real one: `TeamLedger::decide` (orch-core, `team.rs`), `App::decide_handoff`
 * (orch-app, `tests/handoffs.rs`) and the projection's `tests/team_handoff.rs` (orch-agui-projection). The frames the projector
 * says are the ones that test holds, case for case.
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

const proposed = (n: number, note?: string) =>
  event(n, "handoff_proposed", agent, {
    from: "lead",
    to: ["coder-a", "coder-b"],
    proposal: 1,
    ...(note ? { note } : {}),
    autoAfter: 30,
    expiresAfter: 1800,
  });
const formed = event(0, "team_formed", system, {
  lead: "lead",
  members: ["lead", "coder-a", "coder-b", "reviewer"].map((name) => ({ name })),
});
const waiting = (): Event[] => [
  event(1, "user_message", user, { text: "build it", messageId: "m-1", runId: "r-1" }),
  { ...formed, seq: 2 },
  proposed(3, "take the parser and the cli, then report <b>done</b>"),
  event(4, "thread_state", system, { state: "blocked" }),
];

const info = { threadId: THREAD, title: "t", target: { agentId: "plain" } };
const frames = (log: Event[]) => {
  const projector = new Projector(info);
  return log.flatMap((e) => projector.apply(e)).map((f) => f.event);
};
const cards = (list: Record<string, unknown>[]) =>
  list.filter((e) => e.type === "ACTIVITY_SNAPSHOT" && e.activityType === "vymalo.handoff");

describe("the frames of a hand-off", () => {
  it("is a pending card and an interrupt with reason handoff, with no schema and the core's words", () => {
    const list = frames(waiting());
    expect(cards(list)).toEqual([
      expect.objectContaining({
        messageId: "handoff-1",
        replace: true,
        content: {
          proposal: 1,
          from: "lead",
          to: ["coder-a", "coder-b"],
          note: "take the parser and the cli, then report <b>done</b>",
          state: "pending",
          autoAfter: 30,
          expiresAfter: 1800,
          at: at(3),
        },
      }),
    ]);
    const end = list.at(-1) as { type: string; outcome: { interrupts: Record<string, unknown>[] } };
    expect(end.type).toBe("RUN_FINISHED");
    expect(end.outcome.interrupts).toEqual([
      { id: "int-3", reason: "handoff", message: "@lead hands off to @coder-a, @coder-b" },
    ]);
  });

  it("says the same card again for an answer, and leaves the run open for what it started", () => {
    const log = [
      ...waiting(),
      event(5, "handoff_decided", user, { decision: { kind: "approve" } }),
    ];
    const list = frames(log);
    const said = cards(list);
    expect(said).toHaveLength(2);
    expect(said[1]).toMatchObject({
      messageId: "handoff-1",
      content: { state: "approved", decision: { kind: "approve" }, at: at(5) },
    });
    expect(list.at(-1)?.type).not.toBe("RUN_FINISHED");
    const done = frames([...log, event(6, "thread_state", system, { state: "done" })]);
    expect(done.at(-1)).toMatchObject({ type: "RUN_FINISHED", outcome: { type: "success" } });
  });

  it("names how each answer ended", () => {
    const cases: [Event["actor"], Record<string, unknown>, string][] = [
      [user, { kind: "edit", note: "only the parser" }, "edited"],
      [user, { kind: "redirect", to: ["reviewer"] }, "redirected"],
      [user, { kind: "stop" }, "stopped"],
      [system, { kind: "auto" }, "auto"],
      [system, { kind: "expired" }, "expired"],
    ];
    for (const [by, decision, word] of cases) {
      const log = [
        ...waiting(),
        event(5, "handoff_decided", by, { decision }),
        event(6, "thread_state", system, { state: "done" }),
      ];
      const last = (cards(frames(log))[1] as { content: Record<string, unknown> }).content;
      expect(last.state).toBe(word);
      if (decision.kind === "edit") expect(last.note).toBe(decision.note);
      if (decision.kind === "redirect") expect(last.to).toEqual(["reviewer"]);
      if (!["edit", "redirect"].includes(String(decision.kind))) {
        expect(last.to).toEqual(["coder-a", "coder-b"]);
      }
    }
  });

  it("ends the hand-off a person's message ended, and says nothing for an answer that comes after", () => {
    const log = [
      ...waiting(),
      event(5, "user_message", user, { text: "never mind", messageId: "m-2", runId: "r-2" }),
    ];
    const said = cards(frames(log));
    expect(said).toHaveLength(2);
    expect(said[1]).toMatchObject({ content: { state: "superseded" } });
    const late = [...log, event(6, "handoff_decided", user, { decision: { kind: "approve" } })];
    expect(cards(frames(late))).toHaveLength(2);
  });

  it("numbers a proposal written before numbers by the log, and the rest of a team's log says nothing", () => {
    const old = event(3, "handoff_proposed", agent, { from: "lead", to: ["coder-a"] });
    const log = [
      event(1, "user_message", user, { text: "x", messageId: "m-1", runId: "r-1" }),
      event(2, "turn_started", system, { member: "lead" }),
      old,
      event(4, "thread_state", system, { state: "blocked" }),
    ];
    const said = cards(frames(log));
    expect(said[0]).toMatchObject({ messageId: "handoff-1" });
    expect((said[0] as { content: Record<string, unknown> }).content).not.toHaveProperty("note");
    // a team's quiet kinds open no run
    expect(new Projector(info).apply(event(1, "team_formed", system, {}))).toEqual([]);
  });
});

describe("the answer to a hand-off", () => {
  const answer = (log: Event[], n: number, body: unknown) => decide(log, n, parseAnswer(body));
  const refusalOf = (taken: ReturnType<typeof decide>) =>
    "refusal" in taken ? { status: taken.refusal.status, ...(taken.refusal.body as object) } : null;

  it("folds the ledger as the core does", () => {
    const l = fold(waiting());
    expect(l.formed).toBe(true);
    expect(l.pending).toEqual({ n: 1, from: "lead", to: ["coder-a", "coder-b"] });
    expect(l.count).toBe(2);
    // a person's message ends it and starts the count again
    const spoke = fold([...waiting(), event(5, "user_message", user, { text: "x" })]);
    expect(spoke.pending).toBeNull();
    expect(spoke.count).toBe(0);
  });

  it("takes each answer a person may give, as the person's own event", () => {
    const approve = answer(waiting(), 1, { decision: "approve" });
    expect(approve).toEqual({
      answer: { proposal: 1, decision: "approve", to: ["coder-a", "coder-b"], capped: false },
      events: [{ kind: "handoff_decided", by: "person", data: { decision: { kind: "approve" } } }],
    });
    expect(answer(waiting(), 1, { decision: "stop" })).toMatchObject({
      answer: { decision: "stop", to: [] },
    });
    expect(answer(waiting(), 1, { decision: "edit", note: "only the parser" })).toMatchObject({
      answer: { decision: "edit", to: ["coder-a", "coder-b"] },
    });
    expect(answer(waiting(), 1, { decision: "redirect", to: ["reviewer"] })).toMatchObject({
      answer: { decision: "redirect", to: ["reviewer"], capped: false },
    });
  });

  it("logs the cap a redirect ran into, as the core does", () => {
    const log = [
      ...waiting(),
      event(5, "handoff_decided", user, { decision: { kind: "approve" } }),
      event(6, "handoff_proposed", agent, {
        from: "lead",
        to: ["coder-a", "coder-b"],
        proposal: 2,
      }),
      event(7, "handoff_decided", user, { decision: { kind: "approve" } }),
      // 4 of 6 are spent: one more to one member makes 5
      event(8, "handoff_proposed", agent, { from: "lead", to: ["coder-a"], proposal: 3 }),
    ];
    const taken = answer(log, 3, { decision: "redirect", to: ["coder-a", "coder-b", "reviewer"] });
    expect(taken).toMatchObject({ answer: { capped: true, to: [] } });
    expect("events" in taken && taken.events.map((e) => e.kind)).toEqual([
      "handoff_decided",
      "team_capped",
    ]);
    // to two members it makes 6 of 6, which is within the cap
    expect(answer(log, 3, { decision: "redirect", to: ["coder-a", "coder-b"] })).toMatchObject({
      answer: { capped: false, to: ["coder-a", "coder-b"] },
    });
  });

  it("refuses with the codes of the orchestrator, in its order", () => {
    expect(refusalOf(answer([], 1, { decision: "approve" }))).toMatchObject({
      status: 422,
      code: "not_team_thread",
    });
    const team = [{ ...formed, seq: 1 }];
    expect(refusalOf(answer(team, 1, { decision: "approve" }))).toMatchObject({
      status: 409,
      code: "no_pending_handoff",
    });
    expect(refusalOf(answer(waiting(), 2, { decision: "approve" }))).toMatchObject({
      status: 409,
      code: "stale_handoff",
    });
    for (const to of [[], ["lead"], ["ghost"], ["coder-a", "coder-a"]]) {
      expect(refusalOf(answer(waiting(), 1, { decision: "redirect", to }))).toMatchObject({
        status: 422,
        code: "bad_redirect",
      });
    }
    // an answer decided by somebody first, a message of the person, a member removed
    const decided = [
      ...waiting(),
      event(5, "handoff_decided", system, { decision: { kind: "expired" } }),
    ];
    expect(refusalOf(answer(decided, 1, { decision: "approve" }))).toMatchObject({
      code: "no_pending_handoff",
    });
  });

  it("refuses a body a person cannot send with a 400 that quotes none of it", () => {
    const secret = "SECRET-NOTE-WORDS";
    for (const body of [
      { decision: "auto" },
      { decision: "expired" },
      { decision: "approve", note: secret },
      { decision: "stop", to: ["a"] },
      { decision: "edit" },
      { decision: "redirect" },
      { note: secret },
      "text",
      null,
    ]) {
      const refused = refusalOf(answer(waiting(), 1, body));
      expect(refused, JSON.stringify(body)).toMatchObject({ status: 400 });
      expect(JSON.stringify(refused)).not.toContain(secret);
    }
    for (const note of ["  ", "x".repeat(8 * 1024 + 1)]) {
      expect(refusalOf(answer(waiting(), 1, { decision: "edit", note }))).toMatchObject({
        status: 400,
      });
    }
    // 8 KiB whole is taken
    expect(answer(waiting(), 1, { decision: "edit", note: "x".repeat(8 * 1024) })).toHaveProperty(
      "answer",
    );
  });
});

describe("the members of a team thread (vymalo.team)", () => {
  const members = [
    { name: "lead", agent: "planner", role: "plans <b>the work</b>" },
    { name: "coder", agent: "coder", role: "writes it" },
  ];
  const team = (log: Event[]) =>
    frames(log).filter((e) => e.type === "ACTIVITY_SNAPSHOT" && e.activityType === "vymalo.team");
  const starts = (log: Event[], type: string) =>
    frames(log)
      .filter((e) => e.type === type && (type !== "TEXT_MESSAGE_START" || e.role === "assistant"))
      .map((e) => (e.metadata as Record<string, unknown>)["vymalo.member"]);
  const opening = event(1, "user_message", user, { text: "x", messageId: "m-1", runId: "r-1" });
  const said = (n: number, who: string) =>
    event(
      n,
      "agent_message",
      { type: "agent", name: who },
      {
        text: "hi",
        messageId: `a-${n}`,
        final: true,
      },
    );

  it("says the members as one replacing card, and again when the list changes", () => {
    const log = [
      opening,
      event(2, "team_formed", system, { lead: "lead", members }),
      event(3, "team_member_removed", user, { name: "coder" }),
    ];
    expect(team(log)).toEqual([
      expect.objectContaining({
        messageId: "team",
        replace: true,
        content: { lead: "lead", members, at: at(2) },
      }),
      expect.objectContaining({
        messageId: "team",
        content: { lead: "lead", members: [members[0]], at: at(3) },
      }),
    ]);
  });

  it("labels the turn and its message by the member, and leaves a thread that is no team's alone", () => {
    const log = [
      opening,
      event(2, "team_formed", system, { lead: "lead", members }),
      said(3, "planner"),
    ];
    expect(starts(log, "SUBAGENT_STARTED")).toEqual(["lead"]);
    expect(starts(log, "TEXT_MESSAGE_START")).toEqual(["lead"]);
    expect(starts([opening, said(2, "planner")], "TEXT_MESSAGE_START")).toEqual([undefined]);
  });

  it("tells two members of one agent apart by the turn that runs", () => {
    const same = [
      { name: "lead", agent: "coder", role: "" },
      { name: "reviewer", agent: "coder", role: "" },
    ];
    const log = (turn: boolean) => [
      opening,
      event(2, "team_formed", system, { lead: "lead", members: same }),
      ...(turn ? [event(3, "turn_started", system, { member: "reviewer" })] : []),
      said(4, "coder"),
    ];
    expect(starts(log(true), "TEXT_MESSAGE_START")).toEqual(["reviewer"]);
    expect(starts(log(false), "TEXT_MESSAGE_START")).toEqual([undefined]);
  });
});
