import { describe, expect, it } from "vitest";
import type { QuestionSet } from "./set";
import { firstProblem, initial, type StepperState, step } from "./stepper";

const set: QuestionSet = {
  askId: "ask-1",
  questions: [
    {
      id: "venue",
      kind: "single",
      prompt: "Venue?",
      required: true,
      options: [
        { id: "a", label: "A" },
        { id: "b", label: "B" },
      ],
    },
    { id: "fun", kind: "text", prompt: "Fun?", required: false, multiline: false, maxLength: 20 },
    { id: "day", kind: "date", prompt: "Day?", required: true },
  ],
};

const run = (state: StepperState, ...actions: Parameters<typeof step>[1][]) =>
  actions.reduce(step, state);

describe("the stepper", () => {
  it("starts on the first question, with an empty draft for each", () => {
    const s = initial(set);
    expect(s.at).toBe(0);
    expect(Object.keys(s.drafts)).toEqual(["venue", "fun", "day"]);
    expect(s.tried).toBe(false);
  });

  it("does not move past a required question that has no answer, and says why once Next is tried", () => {
    const s = run(initial(set), { type: "next" });
    expect(s.at).toBe(0);
    expect(s.tried).toBe(true);
  });

  it("moves on once the question is answered, and Back returns with the answer kept", () => {
    let s = run(
      initial(set),
      { type: "edit", id: "venue", patch: { choices: ["b"] } },
      { type: "next" },
    );
    expect(s).toMatchObject({ at: 1, tried: false });
    s = run(s, { type: "back" });
    expect(s.at).toBe(0);
    expect(s.drafts.venue?.choices).toEqual(["b"]);
    expect(run(initial(set), { type: "back" }).at).toBe(0);
  });

  it("lets an optional question be skipped, or left empty, and moves on", () => {
    const at1 = run(
      initial(set),
      { type: "edit", id: "venue", patch: { choices: ["a"] } },
      { type: "next" },
    );
    expect(run(at1, { type: "skip" })).toMatchObject({ at: 2 });
    expect(run(at1, { type: "skip" }).drafts.fun?.skipped).toBe(true);
    expect(run(at1, { type: "next" }).at).toBe(2);
  });

  it("does not skip a required question", () => {
    expect(run(initial(set), { type: "skip" }).at).toBe(0);
  });

  it("writing in a skipped question takes the skip back", () => {
    const s = run(
      initial(set),
      { type: "edit", id: "fun", patch: { skipped: true } },
      { type: "edit", id: "fun", patch: { text: "hi" } },
    );
    expect(s.drafts.fun).toMatchObject({ skipped: false, text: "hi" });
  });

  it("reaches the review after the last question, and any question can be gone back to from it", () => {
    let s = run(
      initial(set),
      { type: "edit", id: "venue", patch: { choices: ["a"] } },
      { type: "next" },
      { type: "next" },
      { type: "edit", id: "day", patch: { text: "2026-11-20" } },
      { type: "next" },
    );
    expect(s.at).toBe(3);
    expect(firstProblem(s)).toBeUndefined();
    s = run(s, { type: "goto", at: 0 });
    expect(s.at).toBe(0);
  });

  it("cannot go to a step it has not reached", () => {
    expect(run(initial(set), { type: "goto", at: 2 }).at).toBe(0);
  });

  it("goes to the question a refusal names, and shows the detail there until the question is edited", () => {
    let s = run(
      initial(set),
      { type: "edit", id: "venue", patch: { choices: ["a"] } },
      { type: "next" },
      { type: "next" },
      { type: "edit", id: "day", patch: { text: "2026-11-20" } },
      { type: "next" },
      { type: "sending", on: true },
      { type: "refused", question: "day", detail: "Above the most, 2026-11-27" },
    );
    expect(s).toMatchObject({
      at: 2,
      sending: false,
      refusal: { question: "day", detail: "Above the most, 2026-11-27" },
    });
    s = run(s, { type: "edit", id: "day", patch: { text: "2026-11-21" } });
    expect(s.refusal).toBeUndefined();
  });

  it("stays on the review for a refusal that names no question", () => {
    const s = run(
      { ...initial(set), at: 3 },
      { type: "refused", detail: "This set is not the one waiting." },
    );
    expect(s).toMatchObject({ at: 3, refusal: { detail: "This set is not the one waiting." } });
    expect(s.refusal?.question).toBeUndefined();
  });

  it("names the first question that cannot be sent", () => {
    expect(firstProblem(initial(set))?.question.id).toBe("venue");
  });
});
