import type { Draft } from "@/features/chat/lib/questions/draft";
import type { Question } from "@/features/chat/lib/questions/set";

/** What a field of the stepper takes: the question, what is written, and how to change it. */
export type FieldProps<K extends Question["kind"] = Question["kind"]> = {
  question: Extract<Question, { kind: K }>;
  draft: Draft;
  onChange: (patch: Partial<Draft>) => void;
  /** The answer is not good and the person has been told: the field says so to a screen reader. */
  invalid: boolean;
  /** The id of the line that says what is wrong. */
  describedBy: string | undefined;
};
