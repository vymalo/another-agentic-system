import { describe, expect, it } from "vitest";
import { QUESTIONS_KEY, readSet } from "./set";

const text = { id: "notes", kind: "text", prompt: "Anything else?" };

describe("the question set of an interrupt", () => {
  it("is read from the metadata's `vymalo.questions`", () => {
    const set = readSet({
      [QUESTIONS_KEY]: {
        v: 1,
        askId: "ask-1",
        title: "Before I book",
        intro: "Two questions.",
        questions: [
          {
            id: "venue",
            kind: "single",
            prompt: "Which venue?",
            options: [
              { id: "a", label: "A", recommended: true },
              { id: "b", label: "B", description: "Town" },
            ],
          },
          {
            id: "n",
            kind: "number",
            prompt: "How many?",
            min: "1",
            max: "9",
            step: "2",
            unit: "kg",
          },
        ],
      },
    });
    expect(set?.askId).toBe("ask-1");
    expect(set?.title).toBe("Before I book");
    expect(set?.questions.map((q) => q.kind)).toEqual(["single", "number"]);
    expect(set?.questions[0]).toMatchObject({ required: true });
    expect(set?.questions[1]).toMatchObject({ min: "1", step: "2", unit: "kg" });
  });

  it("reads every kind the contract defines, and `required` is true unless the set says false", () => {
    const set = readSet({
      [QUESTIONS_KEY]: {
        v: 1,
        askId: "a",
        questions: [
          {
            id: "q1",
            kind: "multiple",
            prompt: "p",
            required: false,
            max: 2,
            options: [
              { id: "x", label: "X" },
              { id: "y", label: "Y" },
            ],
          },
          { id: "q2", kind: "date", prompt: "p", min: "2026-01-01" },
          { id: "q3", kind: "file", prompt: "p", mediaTypes: ["image/*"], maxFiles: 3 },
          { ...text, multiline: true, maxLength: 50 },
        ],
      },
    });
    expect(set?.questions.map((q) => [q.kind, q.required])).toEqual([
      ["multiple", false],
      ["date", true],
      ["file", true],
      ["text", true],
    ]);
  });

  it("fails closed: a set that is not of this contract is not read at all", () => {
    const wrap = (set: unknown) => readSet({ [QUESTIONS_KEY]: set });
    expect(readSet(undefined)).toBeUndefined();
    expect(readSet({})).toBeUndefined();
    expect(wrap(null)).toBeUndefined();
    expect(wrap({ v: 2, askId: "a", questions: [text] })).toBeUndefined();
    expect(wrap({ v: 1, askId: "a", questions: [] })).toBeUndefined();
    expect(wrap({ v: 1, askId: "a", questions: [{ ...text, kind: "rank" }] })).toBeUndefined();
    expect(
      wrap({
        v: 1,
        askId: "a",
        questions: [{ id: "q", kind: "single", prompt: "p", options: [{ id: "x", label: "X" }] }],
      }),
    ).toBeUndefined();
    expect(wrap({ v: 1, askId: "a", questions: [text, text] })).toBeUndefined();
    expect(wrap({ v: 1, questions: [text] })).toBeUndefined();
    expect(
      wrap({
        v: 1,
        askId: "a",
        questions: Array.from({ length: 9 }, (_, i) => ({ ...text, id: `q${i}` })),
      }),
    ).toBeUndefined();
  });
});
