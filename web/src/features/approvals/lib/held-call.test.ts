import { describe, expect, it } from "vitest";
import { callAnswerFailure, parseHeldCall, stillHeld } from "./held-call";

const ask = (over: Record<string, unknown> = {}) => ({
  callId: "c1",
  tool: "send_mail",
  question: "Send it?",
  arguments: { to: "ann@example.com" },
  argumentsCut: false,
  at: "2026-12-24T10:00:00Z",
  ...over,
});
const waits = (id: string, reason = "input_required") => ({
  type: "interrupt",
  interrupts: [{ id, reason, message: "Send it?" }],
});

describe("a held call", () => {
  it("shows all of what runs, and is whole only when nothing was cut", () => {
    expect(parseHeldCall(ask())).toEqual({
      callId: "c1",
      tool: "send_mail",
      question: "Send it?",
      shown: '{\n  "to": "ann@example.com"\n}',
      whole: true,
    });
    for (const over of [
      { argumentsCut: true },
      { argumentsCut: undefined },
      { arguments: undefined },
      { arguments: { body: "x".repeat(70_000) } },
    ])
      expect(parseHeldCall(ask(over))?.whole).toBe(false);
  });

  it("is nothing without a call and a tool to name", () => {
    for (const bad of [null, "c1", ask({ callId: "" }), ask({ tool: 3 })])
      expect(parseHeldCall(bad)).toBeNull();
  });

  it("waits on while runs end on its interrupt, and no longer", () => {
    const first = stillHeld(parseHeldCall(ask()), waits("int-1"));
    expect(first?.interruptId).toBe("int-1");
    // a run of nothing but a new title says the same interrupt again
    expect(stillHeld(first, waits("int-1"))).toBe(first);
    expect(stillHeld(first, waits("int-9"))).toBeNull();
    expect(stillHeld(first, { type: "success" })).toBeNull();
    expect(stillHeld(first, undefined)).toBeNull();
    expect(stillHeld(parseHeldCall(ask()), waits("int-1", "handoff"))).toBeNull();
  });

  it("knows the refusals after which nothing waits", () => {
    expect(callAnswerFailure(409, "approval_answered").settled).toBe(true);
    expect(callAnswerFailure(409, "approval_not_waiting").settled).toBe(true);
    expect(callAnswerFailure(503, undefined).settled).toBe(false);
  });
});
