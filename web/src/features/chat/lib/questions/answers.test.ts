import { describe, expect, it } from "vitest";
import { answersOf, said, skippedOf, summaryOf } from "./answers";
import { firstDraft } from "./draft";
import type { Question, QuestionSet } from "./set";

const set: QuestionSet = {
  askId: "ask-1",
  title: "Before I book",
  questions: [
    {
      id: "venue",
      kind: "single",
      prompt: "Which venue?",
      required: true,
      options: [
        { id: "ilomba", label: "Ilomba Lodge", recommended: true },
        { id: "framotel", label: "Hotel Framotel" },
      ],
    },
    {
      id: "fun",
      kind: "multiple",
      prompt: "What should the team do?",
      required: false,
      options: [
        { id: "beach", label: "Beach clean-up" },
        { id: "falls", label: "Trip to the falls" },
      ],
    },
    { id: "budget", kind: "number", prompt: "Budget per person", required: true, unit: "XAF" },
    {
      id: "notes",
      kind: "text",
      prompt: "Anything else?",
      required: false,
      multiline: true,
      maxLength: 100,
    },
  ],
};

const [venue, fun, budget, notes] = set.questions as [Question, Question, Question, Question];
const drafts = () => ({
  venue: firstDraft(venue),
  fun: { ...firstDraft(fun), choices: ["falls"], other: "Football" },
  budget: { ...firstDraft(budget), text: " 45000 " },
  notes: firstDraft(notes),
});

describe("the answer sent for a set", () => {
  it("is {askId, answers}: one entry a question, in the set's order, a skipped one by its id", () => {
    expect(answersOf(set, drafts())).toEqual({
      askId: "ask-1",
      answers: [
        { id: "venue", choices: ["ilomba"] },
        { id: "fun", choices: ["falls"], other: "Football" },
        { id: "budget", value: "45000" },
        { id: "notes", skipped: true },
      ],
    });
  });

  it("is {askId, skipped: true} for Not now", () => {
    expect(skippedOf(set)).toEqual({ askId: "ask-1", skipped: true });
  });
});

describe("what an answer says", () => {
  it("is the labels of the options, Other, the value with its unit, or Skipped", () => {
    const d = drafts();
    expect(said(venue, d.venue)).toBe("Ilomba Lodge");
    expect(said(fun, d.fun)).toBe("Trip to the falls, Other: Football");
    expect(said(budget, d.budget)).toBe("45000 XAF");
    expect(said(notes, d.notes)).toBe("Skipped");
  });

  it("names a file by the name the thread knows it by", () => {
    const q: Question = {
      id: "f",
      kind: "file",
      prompt: "Guests",
      required: true,
      mediaTypes: ["text/csv"],
      maxFiles: 2,
    };
    expect(
      said(
        q,
        { ...firstDraft(q), files: ["file-t-aa", "file-t-bb"] },
        { "file-t-aa": "guests.csv" },
      ),
    ).toBe("guests.csv, file-t-bb");
  });

  it("is summed up in words, a line a question, for the message the person sees in the thread", () => {
    expect(summaryOf(set, drafts())).toBe(
      [
        "Which venue?: Ilomba Lodge",
        "What should the team do?: Trip to the falls, Other: Football",
        "Budget per person: 45000 XAF",
        "Anything else?: Skipped",
      ].join("\n"),
    );
  });
});
