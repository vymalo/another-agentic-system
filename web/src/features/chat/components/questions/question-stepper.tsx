"use client";

import { type ReactNode, useCallback, useMemo, useReducer } from "react";
import { Button } from "@/components/ui/button";
import { useThreadView } from "@/features/chat/components/thread-view";
import { useSendAnswers } from "@/features/chat/hooks/use-send-answers";
import { useThreadFilesList } from "@/features/chat/hooks/use-thread-files";
import { answersOf, skippedOf, summaryOf } from "@/features/chat/lib/questions/answers";
import { problemWith } from "@/features/chat/lib/questions/draft";
import { fileIdOf } from "@/features/chat/lib/questions/files";
import { isTextSet, type QuestionSet } from "@/features/chat/lib/questions/set";
import { draftOf, firstProblem, initial, step } from "@/features/chat/lib/questions/stepper";
import { QuestionProgress } from "./question-progress";
import { QuestionReview } from "./question-review";
import { QuestionStep } from "./question-step";

/** The set the thread waits on, and the interrupts that carry it. */
export type Ask = { set: QuestionSet; ids: readonly string[] };

/**
 * The questions an agent asks, one at a time (`questions/v1`, docs/api/questions-v1.md): a progress mark, Back, Skip (for
 * a question that is not required) and Next, a review of the answers with Submit, and Not now for the whole set. Everything
 * drawn comes from the set; nothing here knows a question. The state is the reducer of `lib/questions/stepper.ts`.
 *
 * One question needs no review: its Next submits.
 */
export function QuestionStepper({ ask, onSent }: { ask: Ask; onSent: () => void }): ReactNode {
  const { set } = ask;
  const [state, dispatch] = useReducer(step, set, initial);
  const send = useSendAnswers(ask.ids, dispatch, onSent);
  const { threadId } = useThreadView();
  const kept = useThreadFilesList();
  const names = useMemo(
    () =>
      threadId
        ? Object.fromEntries(kept.map((f) => [fileIdOf(threadId, f.sha256), f.filename ?? f.name]))
        : {},
    [kept, threadId],
  );
  const total = set.questions.length;
  const { at, sending } = state;
  const question = set.questions[at];
  const lonely = total === 1;
  // the intro of a wait with no set is the agent's own words, which the conversation already shows above
  const intro = isTextSet(set) ? undefined : set.intro;
  const submit = useCallback(
    () => send(answersOf(set, state.drafts), summaryOf(set, state.drafts, names)),
    [send, set, state.drafts, names],
  );
  const next = () => {
    if (lonely && question && !problemWith(question, draftOf(state, question))) {
      void submit();
    } else dispatch({ type: "next" });
  };

  const problem = question ? problemWith(question, draftOf(state, question)) : undefined;
  const error =
    question && state.refusal?.question === question.id
      ? state.refusal.detail
      : state.tried
        ? problem?.detail
        : undefined;
  const review = at === total;
  const blocked = review && firstProblem(state) !== undefined;

  return (
    <section
      data-slot="question-stepper"
      aria-label="Questions from the agent"
      aria-busy={sending || undefined}
      className="flex min-w-0 flex-col gap-4 rounded-2xl border bg-card p-4"
    >
      {at === 0 && (set.title || intro) ? (
        <header className="flex min-w-0 flex-col gap-1">
          {set.title ? (
            <p className="text-sm font-semibold [overflow-wrap:anywhere]">{set.title}</p>
          ) : null}
          {intro ? (
            <p className="text-sm whitespace-pre-wrap text-muted-foreground [overflow-wrap:anywhere]">
              {intro}
            </p>
          ) : null}
        </header>
      ) : null}
      {lonely ? null : <QuestionProgress at={at} total={total} />}
      {/* noValidate: the answer is checked here, in words, not by the browser's own bubble over a date's min and max */}
      <form
        noValidate
        className="flex min-w-0 flex-col gap-4"
        onSubmit={(e) => {
          e.preventDefault();
          if (review) void submit();
          else next();
        }}
      >
        {question ? (
          <QuestionStep
            key={question.id}
            question={question}
            draft={draftOf(state, question)}
            error={error}
            focus={state.reached > 0 && !sending}
            onChange={(patch) => dispatch({ type: "edit", id: question.id, patch })}
          />
        ) : (
          <QuestionReview
            state={state}
            names={names}
            onChange={(to) => dispatch({ type: "goto", at: to })}
          />
        )}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <Button
            type="button"
            variant="ghost"
            disabled={sending}
            onClick={() => void send(skippedOf(set), "Not now")}
          >
            Not now
          </Button>
          <div className="flex flex-wrap items-center justify-end gap-2">
            {at > 0 ? (
              <Button
                type="button"
                variant="outline"
                disabled={sending}
                onClick={() => dispatch({ type: "back" })}
              >
                Back
              </Button>
            ) : null}
            {question && !question.required ? (
              <Button
                type="button"
                variant="ghost"
                disabled={sending}
                onClick={() => dispatch({ type: "skip" })}
              >
                Skip
              </Button>
            ) : null}
            <Button type="submit" disabled={sending || blocked}>
              {review
                ? "Submit answers"
                : lonely
                  ? "Submit answer"
                  : at === total - 1
                    ? "Review"
                    : "Next"}
            </Button>
          </div>
        </div>
      </form>
    </section>
  );
}
