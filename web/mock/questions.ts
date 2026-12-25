/**
 * The mock's side of `questions/v1` (docs/api/questions-v1.md): the set a wait carries, the schema of its answer, and the
 * checks the orchestrator runs on a resume before it writes anything (a refusal is 422 `{code, question?, detail}`).
 *
 * A script gives a set in its `input_required` status (`data.questions`); a wait with none gets the one `text` question the
 * orchestrator makes. The checks are a port of `adam-questions` in outline (the codes of section 7, for the kinds the web
 * draws): the web checks the same rules before it sends, so the mock refuses on a test's own word as well
 * (`POST /__mock/refuse-next-answer`), which is the one way a test sees a refusal the web did not foresee.
 */

import type { components } from "./schema-types";

type Event = components["schemas"]["Event"];

export type Option = {
  id: string;
  label: string;
  description?: string;
  recommended?: boolean;
  code?: string;
};
export type Question = {
  id: string;
  kind: string;
  prompt: string;
  description?: string;
  required?: boolean;
  options?: Option[];
  min?: string | number;
  max?: string | number;
  step?: string;
  maxLength?: number;
  maxFiles?: number;
};
export type QuestionSet = {
  v: 1;
  askId: string;
  title?: string;
  intro?: string;
  questions: Question[];
};
type Entry = {
  id: string;
  choices?: string[];
  other?: string;
  value?: string;
  files?: string[];
  skipped?: boolean;
};
export type Answers = { askId?: unknown; skipped?: unknown; answers?: Entry[] };
export type Refusal = { code: string; question?: string; detail: string };

/**
 * The metadata an interrupt carries its set in. A set with a `code` on an option is there twice: with the code in the
 * question's description, for every client, and as it was asked, for one that reads `code`. The orchestrator's
 * `without_code` in outline (it also keeps the description within its limit).
 */
export function setMetadata(set: QuestionSet): Record<string, QuestionSet> {
  const coded = (q: Question) => (q.options ?? []).filter((o) => o.code !== undefined);
  if (!set.questions.some((q) => coded(q).length > 0)) return { "vymalo.questions": set };
  const questions = set.questions.map((q) => {
    if (coded(q).length === 0) return q;
    const blocks = coded(q).map((o) => `${o.label}:\n\n\`\`\`\n${o.code}\n\`\`\``);
    return {
      ...q,
      description: [q.description, ...blocks].filter(Boolean).join("\n\n"),
      options: q.options?.map(({ code: _, ...option }) => option),
    };
  });
  return {
    "vymalo.questions": { ...set, questions } as QuestionSet,
    "vymalo.questionsWithCode": set,
  };
}

/**
 * The question set a wait without one gets (questions/v1): one multiline `text` question.
 * Mirrors the orchestrator's projection.
 */
export function textAsk(askId: string, message: string | undefined) {
  return {
    v: 1,
    askId,
    ...(message !== undefined ? { intro: message } : {}),
    questions: [{ id: "answer", kind: "text", multiline: true, prompt: "Your answer" }],
  };
}

/**
 * The response schema of `textAsk` (adam-questions `response_schema()`, ported for the one
 * `text` question): the answered shape or the skip. Pinned by the AG-UI goldens.
 */
export function textAskSchema(askId: string) {
  const text = { type: "string", minLength: 1, maxLength: 2000 };
  return {
    $schema: "https://json-schema.org/draft/2020-12/schema",
    title: "Answers",
    oneOf: [
      {
        title: "Answered",
        type: "object",
        additionalProperties: false,
        required: ["askId", "answers"],
        properties: {
          askId: { const: askId },
          answers: {
            type: "array",
            minItems: 1,
            maxItems: 1,
            items: {
              oneOf: [
                {
                  title: "Your answer",
                  oneOf: [
                    {
                      type: "object",
                      additionalProperties: false,
                      required: ["id"],
                      anyOf: [{ required: ["value"] }],
                      properties: { id: { const: "answer" }, value: text, description: text },
                    },
                  ],
                },
              ],
            },
          },
        },
      },
      {
        title: "Not now",
        type: "object",
        additionalProperties: false,
        required: ["askId", "skipped"],
        properties: { askId: { const: askId }, skipped: { const: true } },
      },
    ],
  };
}

/** The set a script's `input_required` status carries, or the one `text` question of a wait with none. */
export function pendingSet(log: readonly Event[]): QuestionSet | undefined {
  const asked = log.findLast(
    (e) => e.kind === "agent_status" && e.data.status === "input_required",
  );
  if (!asked) return undefined;
  const given = asked.data.questions;
  if (typeof given === "object" && given !== null) return given as QuestionSet;
  const detail = typeof asked.data.detail === "string" ? asked.data.detail : undefined;
  return textAsk(`int-${asked.seq}`, detail) as QuestionSet;
}

/** The schema of an answer to `set`: the answered shape or Not now (the golden pins the text set's, `textAskSchema`). */
export function responseSchema(set: QuestionSet) {
  if (
    set.questions.length === 1 &&
    set.questions[0]?.id === "answer" &&
    set.questions[0].kind === "text"
  ) {
    return textAskSchema(set.askId);
  }
  const entry = (q: Question) => {
    const ids = (q.options ?? []).map((o) => o.id);
    const members: Record<string, unknown> = { id: { const: q.id } };
    if (q.kind === "single" || q.kind === "multiple") {
      members.choices = { type: "array", items: { enum: ids }, uniqueItems: true };
      members.other = { type: "string", minLength: 1, maxLength: 2000 };
    } else if (q.kind === "file") {
      members.files = {
        type: "array",
        items: { type: "string" },
        minItems: 1,
        maxItems: q.maxFiles ?? 1,
      };
    } else {
      members.value = { type: "string", minLength: 1, maxLength: 2000 };
    }
    if (q.required === false) members.skipped = { const: true };
    return {
      title: q.prompt,
      type: "object",
      additionalProperties: false,
      required: ["id"],
      properties: members,
    };
  };
  return {
    $schema: "https://json-schema.org/draft/2020-12/schema",
    title: "Answers",
    oneOf: [
      {
        title: "Answered",
        type: "object",
        additionalProperties: false,
        required: ["askId", "answers"],
        properties: {
          askId: { const: set.askId },
          answers: {
            type: "array",
            minItems: 1,
            maxItems: set.questions.length,
            items: { oneOf: set.questions.map(entry) },
          },
        },
      },
      {
        title: "Not now",
        type: "object",
        additionalProperties: false,
        required: ["askId", "skipped"],
        properties: { askId: { const: set.askId }, skipped: { const: true } },
      },
    ],
  };
}

const DECIMAL = /^-?\d+(\.\d+)?$/;
const DAY = /^\d{4}-\d{2}-\d{2}$/;
const refuse = (code: string, question: string | undefined, detail: string): Refusal => ({
  code,
  ...(question ? { question } : {}),
  detail,
});

function checkEntry(q: Question, a: Entry): Refusal | undefined {
  const choices = a.choices ?? [];
  switch (q.kind) {
    case "single":
    case "multiple": {
      const offered = new Set((q.options ?? []).map((o) => o.id));
      if (choices.some((c) => !offered.has(c)))
        return refuse("not_offered", q.id, "That is not one of the options.");
      const count = choices.length + (a.other ? 1 : 0);
      if (count < (q.kind === "single" ? 1 : Number(q.min ?? (q.required === false ? 0 : 1)))) {
        return refuse("too_few", q.id, "Choose an option, or write your own.");
      }
      if (count > (q.kind === "single" ? 1 : Number(q.max ?? (q.options?.length ?? 0) + 1))) {
        return refuse("too_many", q.id, "Too many choices.");
      }
      return undefined;
    }
    case "text":
      return (a.value ?? "").length > (q.maxLength ?? 2000)
        ? refuse("text_too_long", q.id, "That is too long.")
        : undefined;
    case "number": {
      if (!DECIMAL.test(a.value ?? "")) return refuse("not_a_number", q.id, "Write a number.");
      const n = Number(a.value);
      if (q.min !== undefined && n < Number(q.min))
        return refuse("below_min", q.id, `Below the least, ${q.min}.`);
      if (q.max !== undefined && n > Number(q.max))
        return refuse("above_max", q.id, `Above the most, ${q.max}.`);
      return undefined;
    }
    case "date": {
      if (!DAY.test(a.value ?? "")) return refuse("not_a_date", q.id, "Pick a day.");
      if (q.min !== undefined && (a.value ?? "") < String(q.min))
        return refuse("below_min", q.id, `Before ${q.min}.`);
      if (q.max !== undefined && (a.value ?? "") > String(q.max))
        return refuse("above_max", q.id, `After ${q.max}.`);
      return undefined;
    }
    default:
      return (a.files ?? []).length > (q.maxFiles ?? 1)
        ? refuse("too_many_files", q.id, "Too many files.")
        : undefined;
  }
}

/** What the orchestrator refuses an answer for, or `undefined` when it is well formed. */
export function checkAnswer(set: QuestionSet, answers: Answers): Refusal | undefined {
  if (answers.askId !== set.askId)
    return refuse("not_pending", undefined, "This set is not the one waiting.");
  if (answers.skipped === true) return undefined;
  const entries = answers.answers ?? [];
  const seen = new Set<string>();
  for (const a of entries) {
    if (seen.has(a.id) || !set.questions.some((q) => q.id === a.id)) {
      return refuse("unknown_question", a.id, "There is no such question.");
    }
    seen.add(a.id);
  }
  for (const q of set.questions) {
    const a = entries.find((e) => e.id === q.id);
    if (!a) {
      if (q.required !== false)
        return refuse("missing_required", q.id, "This question needs an answer.");
      continue;
    }
    if (a.skipped === true) {
      if (q.required !== false)
        return refuse("cannot_skip", q.id, "This question cannot be skipped.");
      continue;
    }
    const bad = checkEntry(q, a);
    if (bad) return bad;
  }
  return undefined;
}

/** The words the script's agent reads: `prompt: answer` for each answered question, or `skipped`. */
export function answerWords(set: QuestionSet, answers: Answers): string {
  if (answers.skipped === true) return "skipped";
  return (answers.answers ?? [])
    .filter((a) => a.skipped !== true)
    .map((a) => {
      const q = set.questions.find((x) => x.id === a.id);
      const label = (id: string) => q?.options?.find((o) => o.id === id)?.label ?? id;
      const said = [
        ...(a.choices ?? []).map(label),
        ...(a.other ? [a.other] : []),
        ...(a.value ? [a.value] : []),
        ...(a.files ?? []),
      ];
      return `${a.id}=${said.join("+")}`;
    })
    .join(" ");
}
