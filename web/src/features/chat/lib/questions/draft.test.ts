import { describe, expect, it } from "vitest";
import { entryOf, firstDraft, problemWith } from "./draft";
import type { Question } from "./set";

const options = [
  { id: "a", label: "A", recommended: true },
  { id: "b", label: "B" },
  { id: "c", label: "C" },
];
const base = { id: "q", prompt: "Which?", required: true };
const single: Question = { ...base, kind: "single", options };
const multiple: Question = { ...base, kind: "multiple", options, max: 2 };
const text: Question = { ...base, kind: "text", multiline: false, maxLength: 5 };
const number: Question = { ...base, kind: "number", min: "20000", max: "150000", step: "5000" };
const date: Question = { ...base, kind: "date", min: "2026-11-16", max: "2026-11-27" };
const file: Question = { ...base, kind: "file", mediaTypes: ["text/csv"], maxFiles: 2 };
const draft = (q: Question, patch: Partial<ReturnType<typeof firstDraft>>) => ({
  ...firstDraft(q),
  ...patch,
});

describe("the first draft of a question", () => {
  it("chooses the recommended option of a single question, and nothing else", () => {
    expect(firstDraft(single).choices).toEqual(["a"]);
    expect(firstDraft(multiple).choices).toEqual([]);
    expect(firstDraft(text)).toMatchObject({ text: "", other: null, skipped: false });
  });
});

describe("the entry of an answer", () => {
  it("is the choices of a single or multiple question, and Other beside them", () => {
    expect(entryOf(single, draft(single, { choices: ["b"] }))).toEqual({ id: "q", choices: ["b"] });
    expect(entryOf(single, draft(single, { choices: [], other: "Mine" }))).toEqual({
      id: "q",
      other: "Mine",
    });
    expect(entryOf(multiple, draft(multiple, { choices: ["a", "c"], other: "Mine" }))).toEqual({
      id: "q",
      choices: ["a", "c"],
      other: "Mine",
    });
  });

  it("is the value of a text, number or date question, trimmed", () => {
    expect(entryOf(text, draft(text, { text: "  hi " }))).toEqual({ id: "q", value: "hi" });
    expect(entryOf(number, draft(number, { text: "45000" }))).toEqual({ id: "q", value: "45000" });
    expect(entryOf(date, draft(date, { text: "2026-11-20" }))).toEqual({
      id: "q",
      value: "2026-11-20",
    });
  });

  it("is the file ids of a file question", () => {
    expect(entryOf(file, draft(file, { files: ["file-t-1"] }))).toEqual({
      id: "q",
      files: ["file-t-1"],
    });
  });

  it("is a skip for an optional question that was skipped or left empty", () => {
    const optional: Question = { ...text, required: false };
    expect(entryOf(optional, draft(optional, { skipped: true, text: "ignored" }))).toEqual({
      id: "q",
      skipped: true,
    });
    expect(entryOf(optional, draft(optional, {}))).toEqual({ id: "q", skipped: true });
  });
});

describe("what is wrong with a draft", () => {
  it("is nothing for a good answer", () => {
    expect(problemWith(single, firstDraft(single))).toBeUndefined();
    expect(problemWith(number, draft(number, { text: "45000" }))).toBeUndefined();
    expect(problemWith(date, draft(date, { text: "2026-11-20" }))).toBeUndefined();
  });

  it("is missing_required for a required question with no answer", () => {
    expect(problemWith(text, firstDraft(text))?.code).toBe("missing_required");
    expect(problemWith(multiple, firstDraft(multiple))?.code).toBe("too_few");
    expect(
      problemWith(
        { ...single, options: options.map((o) => ({ ...o, recommended: false })) },
        draft(single, { choices: [] }),
      )?.code,
    ).toBe("too_few");
    expect(problemWith(file, firstDraft(file))?.code).toBe("missing_required");
  });

  it("is nothing for an optional question left empty or skipped", () => {
    expect(problemWith({ ...number, required: false }, firstDraft(number))).toBeUndefined();
    expect(problemWith({ ...multiple, required: false }, firstDraft(multiple))).toBeUndefined();
  });

  it("is too_many above max, counting Other as a choice", () => {
    expect(problemWith(multiple, draft(multiple, { choices: ["a", "b", "c"] }))?.code).toBe(
      "too_many",
    );
    expect(problemWith(multiple, draft(multiple, { choices: ["a", "b"], other: "x" }))?.code).toBe(
      "too_many",
    );
  });

  it("is too_few for an Other that was chosen and left empty", () => {
    expect(problemWith(multiple, draft(multiple, { choices: ["a"], other: " " }))?.code).toBe(
      "too_few",
    );
  });

  it("is text_too_long past the question's own limit", () => {
    expect(problemWith(text, draft(text, { text: "123456" }))?.code).toBe("text_too_long");
  });

  it("names the rule a number breaks: not a number, below min, above max, off step", () => {
    const code = (t: string) => problemWith(number, draft(number, { text: t }))?.code;
    expect(code("abc")).toBe("not_a_number");
    expect(code("12.")).toBe("not_a_number");
    expect(code("10000")).toBe("below_min");
    expect(code("155000")).toBe("above_max");
    expect(code("22500")).toBe("off_step");
    expect(code("22500.0")).toBe("off_step");
    expect(code("25000.00")).toBeUndefined();
  });

  it("counts a step from 0 when there is no min, and takes decimals exactly", () => {
    const q: Question = { ...base, kind: "number", step: "0.1" };
    expect(problemWith(q, draft(q, { text: "0.3" }))).toBeUndefined();
    expect(problemWith(q, draft(q, { text: "0.35" }))?.code).toBe("off_step");
  });

  it("names the rule a date breaks: not a date, below min, above max", () => {
    const code = (t: string) => problemWith(date, draft(date, { text: t }))?.code;
    expect(code("2026-02-30")).toBe("not_a_date");
    expect(code("20/11/2026")).toBe("not_a_date");
    expect(code("2026-11-15")).toBe("below_min");
    expect(code("2026-11-28")).toBe("above_max");
  });

  it("is too_many_files past maxFiles", () => {
    expect(problemWith(file, draft(file, { files: ["1", "2", "3"] }))?.code).toBe("too_many_files");
  });

  it("says it in a sentence for the person", () => {
    expect(problemWith(number, draft(number, { text: "155000" }))?.detail).toBe(
      "The most is 150000.",
    );
    expect(problemWith(number, draft(number, { text: "10000" }))?.detail).toBe(
      "The least is 20000.",
    );
  });
});
