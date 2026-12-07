"use client";

import type { ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { said } from "@/features/chat/lib/questions/answers";
import { draftOf, type StepperState } from "@/features/chat/lib/questions/stepper";

/**
 * The last step: what each question was answered, with a way back to change it. Sending is the button of the footer.
 * A refusal that names no question is said here; one that names a question is said on that question.
 */
export function QuestionReview({
  state,
  names,
  onChange,
}: {
  state: StepperState;
  names: Readonly<Record<string, string>>;
  onChange: (at: number) => void;
}): ReactNode {
  return (
    <div data-slot="question-review" className="flex min-w-0 flex-col gap-3">
      <h3 className="text-base font-semibold">Review your answers</h3>
      <ol className="flex flex-col divide-y rounded-lg border">
        {state.set.questions.map((q, i) => (
          <li key={q.id} className="flex min-w-0 items-start justify-between gap-3 px-3 py-2.5">
            <div className="flex min-w-0 flex-col gap-0.5">
              <span className="text-xs text-muted-foreground [overflow-wrap:anywhere]">
                {q.prompt}
              </span>
              <span className="text-sm [overflow-wrap:anywhere]">
                {said(q, draftOf(state, q), names)}
              </span>
            </div>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              aria-label={`Change your answer to ${q.prompt}`}
              onClick={() => onChange(i)}
            >
              Change
            </Button>
          </li>
        ))}
      </ol>
      {state.refusal && !state.refusal.question ? (
        <p role="alert" className="text-sm text-destructive">
          {state.refusal.detail}
        </p>
      ) : null}
    </div>
  );
}
