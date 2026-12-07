import Decimal from "decimal.js";
import type { Question } from "./set";

/**
 * What the person has written for one question, before it is an answer (docs/api/questions-v1/2-answers-and-helpers.md,
 * sections 6 and 7). One shape for every kind, so that the stepper holds a plain record of them: a kind reads the members
 * it uses. Pure: the same checks, in the same words, the orchestrator runs again before it writes anything.
 */
export type Draft = {
  /** Option ids chosen (`single`, `multiple`). */
  choices: string[];
  /** The Other text: `null` while Other is not chosen, a string (possibly empty) once it is. */
  other: string | null;
  /** What was typed (`text`, `number`, `date`). */
  text: string;
  /** File ids chosen (`file`). */
  files: string[];
  /** The person skipped the question (it is not required). */
  skipped: boolean;
};

/** One entry of `answers[]`. */
export type Entry = {
  id: string;
  choices?: string[];
  other?: string;
  value?: string;
  files?: string[];
  skipped?: true;
};

/** What is wrong with a draft: a code of the contract's closed list, and a sentence for the person. */
export type Problem = { code: string; detail: string };

/** The draft a question starts with: the recommended option of a `single` question is chosen at first. */
export function firstDraft(q: Question): Draft {
  const recommended = q.kind === "single" ? q.options.find((o) => o.recommended) : undefined;
  return {
    choices: recommended ? [recommended.id] : [],
    other: null,
    text: "",
    files: [],
    skipped: false,
  };
}

const typed = (q: Question) => q.kind === "text" || q.kind === "number" || q.kind === "date";

/** Whether the draft holds no answer. */
export function isEmpty(q: Question, d: Draft): boolean {
  if (d.skipped) return true;
  if (typed(q)) return d.text.trim() === "";
  if (q.kind === "file") return d.files.length === 0;
  return d.choices.length === 0 && d.other === null;
}

/** The entry a draft is: its value, or a skip for an optional question that holds none. */
export function entryOf(q: Question, d: Draft): Entry {
  if (isEmpty(q, d)) return { id: q.id, skipped: true };
  if (typed(q)) return { id: q.id, value: d.text.trim() };
  if (q.kind === "file") return { id: q.id, files: d.files };
  const other = d.other?.trim();
  return {
    id: q.id,
    ...(d.choices.length > 0 ? { choices: d.choices } : {}),
    ...(other ? { other } : {}),
  };
}

const DECIMAL = /^-?\d+(\.\d+)?$/;

function numberProblem(
  q: Extract<Question, { kind: "number" }>,
  text: string,
): Problem | undefined {
  if (text.length > 30 || !DECIMAL.test(text)) {
    return { code: "not_a_number", detail: "Write a number, such as 12.5." };
  }
  const n = new Decimal(text);
  if (q.min !== undefined && n.lt(q.min)) {
    return { code: "below_min", detail: `The least is ${q.min}.` };
  }
  if (q.max !== undefined && n.gt(q.max)) {
    return { code: "above_max", detail: `The most is ${q.max}.` };
  }
  if (
    q.step !== undefined &&
    !n
      .minus(q.min ?? 0)
      .mod(q.step)
      .isZero()
  ) {
    return { code: "off_step", detail: `Use steps of ${q.step}${q.min ? ` from ${q.min}` : ""}.` };
  }
  return undefined;
}

const DAY = /^(\d{4})-(\d{2})-(\d{2})$/;

/** A real calendar day: `2026-02-30` is not one. */
function isDay(text: string): boolean {
  const m = DAY.exec(text);
  if (!m) return false;
  const [y, mo, d] = [Number(m[1]), Number(m[2]), Number(m[3])];
  const at = new Date(Date.UTC(y, mo - 1, d));
  return at.getUTCFullYear() === y && at.getUTCMonth() === mo - 1 && at.getUTCDate() === d;
}

function dateProblem(q: Extract<Question, { kind: "date" }>, text: string): Problem | undefined {
  if (!isDay(text)) return { code: "not_a_date", detail: "Pick a day." };
  if (q.min !== undefined && text < q.min) {
    return { code: "below_min", detail: `The earliest day is ${q.min}.` };
  }
  if (q.max !== undefined && text > q.max) {
    return { code: "above_max", detail: `The latest day is ${q.max}.` };
  }
  return undefined;
}

function choiceProblem(
  q: Extract<Question, { kind: "single" | "multiple" }>,
  d: Draft,
): Problem | undefined {
  const other = d.other?.trim();
  if (d.other !== null && !other) {
    return { code: "too_few", detail: "Write your own answer, or untick Other." };
  }
  const count = d.choices.length + (other ? 1 : 0);
  const min = q.kind === "single" ? 1 : (q.min ?? (q.required ? 1 : 0));
  const max = q.kind === "single" ? 1 : (q.max ?? q.options.length + 1);
  if (count < min) {
    return {
      code: "too_few",
      detail: q.kind === "single" ? "Choose one." : `Choose at least ${min}.`,
    };
  }
  if (count > max) {
    return {
      code: "too_many",
      detail: q.kind === "single" ? "Choose only one." : `Choose at most ${max}.`,
    };
  }
  return undefined;
}

/**
 * What stops the draft being sent, or undefined. A question that is not required and holds no answer is fine: it is
 * skipped.
 */
export function problemWith(q: Question, d: Draft): Problem | undefined {
  if (isEmpty(q, d)) {
    if (q.required) {
      return q.kind === "single" || q.kind === "multiple"
        ? { code: "too_few", detail: q.kind === "single" ? "Choose one." : "Choose at least one." }
        : { code: "missing_required", detail: "This question needs an answer." };
    }
    return undefined;
  }
  switch (q.kind) {
    case "single":
    case "multiple":
      return choiceProblem(q, d);
    case "text":
      return d.text.trim().length > q.maxLength
        ? { code: "text_too_long", detail: `Use at most ${q.maxLength} characters.` }
        : undefined;
    case "number":
      return numberProblem(q, d.text.trim());
    case "date":
      return dateProblem(q, d.text.trim());
    case "file":
      return d.files.length > q.maxFiles
        ? { code: "too_many_files", detail: `Attach at most ${q.maxFiles}.` }
        : undefined;
  }
}
