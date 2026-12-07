import { describe, expect, it } from "vitest";
import {
  answerWords,
  checkAnswer,
  pendingSet,
  type QuestionSet,
  responseSchema,
  textAsk,
} from "./questions";
import type { components } from "./schema-types";
import { OFFSITE_SET } from "./scripts";

type Event = components["schemas"]["Event"];

const set = OFFSITE_SET as QuestionSet;
const good = {
  askId: "ask-offsite",
  answers: [
    { id: "venue", choices: ["framotel"] },
    { id: "activities", skipped: true },
    { id: "day", value: "2026-11-20" },
    { id: "budget", value: "45000" },
    { id: "notes", skipped: true },
    { id: "guests", skipped: true },
  ],
};
const without = (id: string) => ({ ...good, answers: good.answers.filter((a) => a.id !== id) });
const code = (answers: unknown) => checkAnswer(set, answers as never)?.code;

describe("the mock's checks of an answer to a set (questions/v1, section 7)", () => {
  it("passes a well formed answer, and Not now", () => {
    expect(checkAnswer(set, good)).toBeUndefined();
    expect(checkAnswer(set, { askId: "ask-offsite", skipped: true })).toBeUndefined();
  });

  it("refuses an answer to another set", () => {
    expect(code({ askId: "ask-other", skipped: true })).toBe("not_pending");
  });

  it("names the question and the rule it breaks", () => {
    expect(checkAnswer(set, without("venue"))).toMatchObject({
      code: "missing_required",
      question: "venue",
    });
    expect(code({ ...good, answers: [...good.answers, { id: "nope", value: "x" }] })).toBe(
      "unknown_question",
    );
    expect(code({ ...good, answers: [...good.answers, { id: "day", value: "2026-11-21" }] })).toBe(
      "unknown_question",
    );
    expect(
      code({
        ...good,
        answers: good.answers.map((a) => (a.id === "venue" ? { id: "venue", skipped: true } : a)),
      }),
    ).toBe("cannot_skip");
    expect(
      code({
        ...good,
        answers: good.answers.map((a) =>
          a.id === "venue" ? { id: "venue", choices: ["beach"] } : a,
        ),
      }),
    ).toBe("not_offered");
    expect(
      code({
        ...good,
        answers: good.answers.map((a) =>
          a.id === "venue" ? { id: "venue", choices: ["ilomba", "framotel"] } : a,
        ),
      }),
    ).toBe("too_many");
    expect(
      code({ ...good, answers: good.answers.map((a) => (a.id === "venue" ? { id: "venue" } : a)) }),
    ).toBe("too_few");
  });

  it("checks numbers and days against their bounds", () => {
    const with_ = (id: string, value: string) => ({
      ...good,
      answers: good.answers.map((a) => (a.id === id ? { id, value } : a)),
    });
    expect(code(with_("budget", "abc"))).toBe("not_a_number");
    expect(code(with_("budget", "1000"))).toBe("below_min");
    expect(code(with_("budget", "200000"))).toBe("above_max");
    expect(code(with_("day", "20/11/2026"))).toBe("not_a_date");
    expect(code(with_("day", "2026-11-01"))).toBe("below_min");
    expect(code(with_("day", "2026-12-01"))).toBe("above_max");
  });
});

describe("what the script's agent reads", () => {
  it("is each answered question with the labels chosen, and skipped ones left out", () => {
    expect(answerWords(set, good as never)).toBe(
      "venue=Hotel Framotel day=2026-11-20 budget=45000",
    );
    expect(answerWords(set, { askId: "ask-offsite", skipped: true })).toBe("skipped");
  });
});

describe("the set a wait carries", () => {
  const status = (seq: number, data: Event["data"]) =>
    ({ seq, kind: "agent_status", data }) as unknown as Event;

  it("is the script's own set", () => {
    expect(
      pendingSet([
        status(3, { status: "input_required", detail: "Before", questions: OFFSITE_SET }),
      ])?.askId,
    ).toBe("ask-offsite");
  });

  it("is one text question, asked as the interrupt's id, for a wait with none", () => {
    expect(pendingSet([status(3, { status: "input_required", detail: "Which branch?" })])).toEqual(
      textAsk("int-3", "Which branch?"),
    );
    expect(pendingSet([status(3, { status: "working" })])).toBeUndefined();
  });

  it("has a schema that is the answered shape or Not now, for any set", () => {
    const schema = responseSchema(set) as { title: string; oneOf: { title: string }[] };
    expect(schema.title).toBe("Answers");
    expect(schema.oneOf.map((o) => o.title)).toEqual(["Answered", "Not now"]);
  });
});
