import { describe, expect, it } from "vitest";
import {
  answerFailure,
  checkpointOutcome,
  clock,
  handoffOutcome,
  newestHandoff,
  parseCheckpoint,
  parseHandoff,
  parseTeam,
  secondsLeft,
} from "./cards";

const handoff = (over: Record<string, unknown> = {}) => ({
  proposal: 1,
  from: "lead",
  to: ["coder-a", "coder-b"],
  note: "take the parser, then report <b>done</b>",
  state: "pending",
  autoAfter: 30,
  expiresAfter: 1800,
  at: "2026-12-14T10:00:00Z",
  ...over,
});

describe("vymalo.handoff", () => {
  it("reads the card as the orchestrator says it, the note as the member's own text", () => {
    expect(parseHandoff(handoff())).toEqual({
      proposal: 1,
      from: "lead",
      to: ["coder-a", "coder-b"],
      note: "take the parser, then report <b>done</b>",
      state: "pending",
      autoAfter: 30,
      expiresAfter: 1800,
      at: "2026-12-14T10:00:00Z",
    });
  });

  it("reads the actor, and drops a member it does not know", () => {
    const card = parseHandoff(handoff({ actor: { type: "agent", name: "adam" }, extra: 1 }));
    expect(card?.actor).toEqual({ type: "agent", name: "adam" });
    expect(card).not.toHaveProperty("extra");
  });

  it.each([
    ["a state it does not know", { state: "weird" }],
    ["no number", { proposal: 0 }],
    ["a fractional number", { proposal: 1.5 }],
    ["no member", { from: "" }],
    ["no receivers", { to: [] }],
    ["a receiver that is not text", { to: ["a", 3] }],
    ["more than eight receivers", { to: Array.from({ length: 9 }, (_, i) => `m${i}`) }],
    ["a name of any length", { from: "x".repeat(65) }],
  ])("is nothing for %s", (_, over) => {
    expect(parseHandoff(handoff(over))).toBeNull();
  });

  it("is nothing for what is not an object", () => {
    expect(parseHandoff(null)).toBeNull();
    expect(parseHandoff([])).toBeNull();
    expect(parseHandoff("handoff")).toBeNull();
  });

  it("ignores a timer or a time that is not one", () => {
    const card = parseHandoff(handoff({ autoAfter: -1, expiresAfter: "soon", at: "yesterday" }));
    expect(card).not.toHaveProperty("autoAfter");
    expect(card).not.toHaveProperty("expiresAfter");
    expect(card).not.toHaveProperty("at");
  });

  it("keeps the instant the hand-off was proposed through the cards that follow", () => {
    const first = newestHandoff(undefined, parseHandoff(handoff()) as never);
    expect(first.proposedAt).toBe("2026-12-14T10:00:00Z");
    const later = newestHandoff(
      first,
      parseHandoff(handoff({ state: "approved", at: "2026-12-14T10:05:00Z" })) as never,
    );
    expect(later).toMatchObject({
      state: "approved",
      at: "2026-12-14T10:05:00Z",
      proposedAt: "2026-12-14T10:00:00Z",
    });
  });
});

describe("vymalo.checkpoint", () => {
  const checkpoint = (over: Record<string, unknown> = {}) => ({
    checkpoint: 2,
    member: "reviewer",
    reason: "the schema changed; look before I go on",
    state: "pending",
    at: "2026-12-14T10:00:00Z",
    ...over,
  });

  it("reads the card", () => {
    expect(parseCheckpoint(checkpoint())).toEqual(checkpoint());
  });

  it("takes a card with no reason as one with an empty reason", () => {
    expect(parseCheckpoint(checkpoint({ reason: undefined }))?.reason).toBe("");
  });

  it.each([
    ["a state it does not know", { state: "done" }],
    ["no number", { checkpoint: "2" }],
    ["no member", { member: undefined }],
  ])("is nothing for %s", (_, over) => {
    expect(parseCheckpoint(checkpoint(over))).toBeNull();
  });
});

describe("the words of an ending", () => {
  const card = (state: string, to = ["a", "b"]) => parseHandoff(handoff({ state, to })) as never;
  it("says how a hand-off ended and never repeats the note", () => {
    expect(handoffOutcome(card("approved"))).toBe("You approved the hand-off to @a, @b");
    expect(handoffOutcome(card("redirected", ["c"]))).toBe("You sent the hand-off to @c instead");
    expect(handoffOutcome(card("stopped"))).toMatch(/stopped/);
    expect(handoffOutcome(card("expired"))).toMatch(/expired/);
    expect(handoffOutcome(card("superseded"))).toMatch(/message ended/);
    expect(handoffOutcome(card("auto"))).toMatch(/by itself/);
    expect(handoffOutcome(card("edited"))).not.toMatch(/<b>/);
  });

  it("says how a checkpoint ended", () => {
    const c = (state: string) => parseCheckpoint({ checkpoint: 1, member: "m", state }) as never;
    expect(checkpointOutcome(c("continued"))).toMatch(/continued/);
    expect(checkpointOutcome(c("superseded"))).toMatch(/ended/);
  });
});

describe("the countdown", () => {
  const start = "2026-12-14T10:00:00Z";
  const at = (s: number) => Date.parse(start) + s * 1000;
  it("counts down from the card's own instant", () => {
    expect(secondsLeft(start, 1800, at(0))).toBe(1800);
    expect(secondsLeft(start, 1800, at(10.4))).toBe(1790);
    expect(secondsLeft(start, 30, at(29.2))).toBe(1);
  });
  it("never goes below zero and says nothing without a timer or a start", () => {
    expect(secondsLeft(start, 30, at(500))).toBe(0);
    expect(secondsLeft(start, undefined, at(0))).toBeUndefined();
    expect(secondsLeft(undefined, 30, at(0))).toBeUndefined();
    expect(secondsLeft("not a time", 30, at(0))).toBeUndefined();
  });
  it("puts a time in words that fit a line", () => {
    expect(clock(45)).toBe("45 s");
    expect(clock(61)).toBe("1 min 1 s");
    expect(clock(1800)).toBe("30 min");
    expect(clock(3 * 3600 + 120)).toBe("3 h 2 min");
    expect(clock(7200)).toBe("2 h");
    expect(clock(-5)).toBe("0 s");
  });
});

describe("the words of a refusal", () => {
  it("says a hand-off that is no longer waiting is settled, whoever won", () => {
    for (const code of [
      "no_pending_handoff",
      "stale_handoff",
      "no_pending_checkpoint",
      "stale_checkpoint",
    ]) {
      expect(answerFailure(409, code).settled).toBe(true);
    }
  });
  it("keeps the card open for a redirect the orchestrator refused", () => {
    expect(answerFailure(422, "bad_redirect")).toMatchObject({ settled: false });
  });
  it("is words for a sign-out, a thread that is not theirs, and anything else", () => {
    expect(answerFailure(401, undefined).message).toMatch(/signed out/);
    expect(answerFailure(404, undefined).message).toMatch(/not yours/);
    expect(answerFailure(500, undefined, "boom").message).toBe("boom");
    expect(answerFailure(500, undefined).message).toMatch(/not sent/);
  });
});

describe("parseTeam", () => {
  it("reads the members, the lead and the time", () => {
    expect(
      parseTeam({
        lead: "lead",
        members: [{ name: "lead", agent: "a", role: "plans" }],
        at: "2026-12-19T10:00:00Z",
      }),
    ).toEqual({
      lead: "lead",
      members: [{ name: "lead", agent: "a", role: "plans" }],
      at: "2026-12-19T10:00:00Z",
    });
  });

  it("drops a role that is too long and takes a missing one as empty", () => {
    const card = parseTeam({
      members: [
        { name: "a", agent: "x", role: "r".repeat(281) },
        { name: "b", agent: "x" },
      ],
    });
    expect(card?.members.map((m) => m.role)).toEqual(["", ""]);
  });

  it.each([
    null,
    "x",
    {},
    { members: "a" },
    { members: [null] },
    { members: [{ name: "a" }] },
    { members: [{ agent: "x" }] },
  ])("is nothing for a bad shape %j", (bad) => {
    expect(parseTeam(bad)).toBeNull();
  });
});
