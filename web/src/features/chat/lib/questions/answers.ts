import { type Draft, type Entry, entryOf, isEmpty } from "./draft";
import type { Question, QuestionSet } from "./set";

/** The drafts of a set, by question id. */
export type Drafts = Readonly<Record<string, Draft>>;

/** The payload of a resume that answers: `{askId, answers}`, one entry a question in the set's order. */
export type AnswerPayload = { askId: string; answers: Entry[] };

/** The payload of Not now: the person skips the whole set. */
export type SkipPayload = { askId: string; skipped: true };

export function answersOf(set: QuestionSet, drafts: Drafts): AnswerPayload {
  return {
    askId: set.askId,
    answers: set.questions.map((q) => entryOf(q, drafts[q.id] as Draft)),
  };
}

export const skippedOf = (set: QuestionSet): SkipPayload => ({ askId: set.askId, skipped: true });

/**
 * What a draft says, for the review and the thread: the labels of the options chosen, Other, the value with its unit, or
 * the files by name. `names` maps a file id to the name the thread knows it by.
 */
export function said(q: Question, d: Draft, names: Readonly<Record<string, string>> = {}): string {
  if (isEmpty(q, d)) return "Skipped";
  switch (q.kind) {
    case "single":
    case "multiple": {
      const labels = d.choices.map((id) => q.options.find((o) => o.id === id)?.label ?? id);
      const other = d.other?.trim();
      return [...labels, ...(other ? [`Other: ${other}`] : [])].join(", ");
    }
    case "number":
      return q.unit ? `${d.text.trim()} ${q.unit}` : d.text.trim();
    case "file":
      return d.files.map((id) => names[id] ?? id).join(", ");
    default:
      return d.text.trim();
  }
}

/** The answers in words, a line a question: the message the person's answer shows as in the thread. */
export function summaryOf(
  set: QuestionSet,
  drafts: Drafts,
  names?: Readonly<Record<string, string>>,
): string {
  return set.questions
    .map((q) => `${q.prompt}: ${said(q, drafts[q.id] as Draft, names)}`)
    .join("\n");
}
