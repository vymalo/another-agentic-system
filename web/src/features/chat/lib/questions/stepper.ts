import type { Drafts } from "./answers";
import { type Draft, firstDraft, problemWith } from "./draft";
import type { Question, QuestionSet } from "./set";

/**
 * The state of the stepper for one set: where the person is, what they wrote, what stops them, and what the orchestrator
 * refused. A reducer, so that a step is one action and the component holds no state of its own beyond this.
 * `at === set.questions.length` is the review.
 */
export type StepperState = {
  set: QuestionSet;
  at: number;
  /** The furthest step reached: Back and the review's Change go anywhere up to it, and no further. */
  reached: number;
  drafts: Drafts;
  /** Next was pressed on this step while its answer is not good: the problem is shown. */
  tried: boolean;
  /** The orchestrator refused the answer (422): the sentence it gave, and the question it named, if any. */
  refusal?: { question?: string; detail: string };
  sending: boolean;
};

export type StepperAction =
  | { type: "edit"; id: string; patch: Partial<Draft> }
  | { type: "next" }
  | { type: "back" }
  | { type: "skip" }
  | { type: "goto"; at: number }
  | { type: "sending"; on: boolean }
  | { type: "refused"; question?: string; detail: string };

export function initial(set: QuestionSet): StepperState {
  return {
    set,
    at: 0,
    reached: 0,
    drafts: Object.fromEntries(set.questions.map((q) => [q.id, firstDraft(q)])),
    tried: false,
    sending: false,
  };
}

/** The draft of a question; every question of the set has one from the start. */
export const draftOf = (s: StepperState, q: Question): Draft => s.drafts[q.id] as Draft;

/** The first question whose answer cannot be sent, with what is wrong; undefined when the set can be sent. */
export function firstProblem(s: StepperState) {
  for (const [index, question] of s.set.questions.entries()) {
    const problem = problemWith(question, draftOf(s, question));
    if (problem) return { index, question, problem };
  }
  return undefined;
}

const moveTo = (s: StepperState, at: number): StepperState => ({
  ...s,
  at,
  reached: Math.max(s.reached, at),
  tried: false,
});

export function step(s: StepperState, action: StepperAction): StepperState {
  const last = s.set.questions.length;
  const current = s.set.questions[s.at];
  switch (action.type) {
    case "edit": {
      const draft = { ...s.drafts[action.id], skipped: false, ...action.patch } as Draft;
      const { refusal: _, ...rest } = s;
      return { ...rest, drafts: { ...s.drafts, [action.id]: draft }, tried: false };
    }
    case "next": {
      if (!current) return s;
      if (problemWith(current, draftOf(s, current))) return { ...s, tried: true };
      return moveTo(s, s.at + 1);
    }
    case "skip": {
      if (!current || current.required) return s;
      const skipped = { ...draftOf(s, current), skipped: true };
      return moveTo({ ...s, drafts: { ...s.drafts, [current.id]: skipped } }, s.at + 1);
    }
    case "back":
      return s.at === 0 ? s : moveTo(s, s.at - 1);
    case "goto":
      return action.at >= 0 && action.at <= Math.min(s.reached, last) ? moveTo(s, action.at) : s;
    case "sending":
      return { ...s, sending: action.on };
    case "refused": {
      const index = s.set.questions.findIndex((q) => q.id === action.question);
      return {
        ...s,
        sending: false,
        at: index >= 0 ? index : last,
        refusal: {
          ...(index >= 0 ? { question: action.question as string } : {}),
          detail: action.detail,
        },
      };
    }
  }
}
