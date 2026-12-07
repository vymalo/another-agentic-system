"use client";

import { type ReactNode, useEffect, useId, useRef } from "react";
import type { Draft } from "@/features/chat/lib/questions/draft";
import type { Question } from "@/features/chat/lib/questions/set";
import { Field } from "./field";

/**
 * One question of the set: its prompt, why the agent asks, the field of its kind, and what is wrong with the answer when
 * the person has been told. The prompt takes the focus when the person moves here, so that a screen reader says the new
 * question; the answer is not touched.
 */
export function QuestionStep({
  question,
  draft,
  error,
  focus,
  onChange,
}: {
  question: Question;
  draft: Draft;
  error: string | undefined;
  focus: boolean;
  onChange: (patch: Partial<Draft>) => void;
}): ReactNode {
  const heading = useRef<HTMLHeadingElement>(null);
  const errorId = `${useId()}-e`;
  useEffect(() => {
    if (focus) heading.current?.focus();
  }, [focus]);
  return (
    <fieldset
      aria-describedby={error ? errorId : undefined}
      data-slot="question-step"
      className="m-0 flex min-w-0 flex-col gap-3 border-0 p-0"
    >
      <legend className="p-0">
        <h3
          ref={heading}
          tabIndex={-1}
          className="text-base font-semibold outline-none [overflow-wrap:anywhere]"
        >
          {question.prompt}
          {question.required ? null : (
            <span className="ms-2 text-sm font-normal text-muted-foreground">Optional</span>
          )}
        </h3>
      </legend>
      {question.description ? (
        <p className="text-sm whitespace-pre-wrap text-muted-foreground [overflow-wrap:anywhere]">
          {question.description}
        </p>
      ) : null}
      <Field
        question={question}
        draft={draft}
        onChange={onChange}
        invalid={error !== undefined}
        describedBy={error ? errorId : undefined}
      />
      {error ? (
        <p id={errorId} role="alert" className="text-sm text-destructive">
          {error}
        </p>
      ) : null}
    </fieldset>
  );
}
