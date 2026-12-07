"use client";

import type { AgUiInterrupt } from "@assistant-ui/react-ag-ui";
import { type ReactNode, useCallback, useMemo, useState } from "react";
import { readSet } from "@/features/chat/lib/questions/set";
import { type Ask, QuestionStepper } from "./question-stepper";

/** The set the interrupts carry, or undefined when they carry none this build reads (then the box answers). */
function askOf(interrupts: readonly AgUiInterrupt[]): Ask | undefined {
  const set = readSet(interrupts[0]?.metadata);
  return set ? { set, ids: interrupts.map((i) => i.id) } : undefined;
}

/**
 * Draws the stepper while the thread waits on a set. The runtime takes the interrupts away the moment an answer is sent,
 * and a refused answer (422) leaves the set still waiting: so the set is held here until an answer is accepted
 * (`onSent`) or the thread stops waiting. One stepper a set (`key`): a new set starts afresh.
 */
export function QuestionsHost({
  interrupts,
  waiting,
  quiet = false,
}: {
  interrupts: readonly AgUiInterrupt[];
  waiting: boolean;
  /** The wait is asked by an interface of the agent's own: no stepper beside it. */
  quiet?: boolean;
}): ReactNode {
  const live = useMemo(() => askOf(interrupts), [interrupts]);
  const [held, setHeld] = useState<Ask | undefined>(live);
  // the set the thread waits on now is the one to hold (state derived while rendering, as React documents)
  if (live && live.set.askId !== held?.set.askId) setHeld(live);
  const release = useCallback(() => setHeld(undefined), []);
  const ask = quiet ? undefined : (live ?? (waiting ? held : undefined));
  return ask ? <QuestionStepper key={ask.set.askId} ask={ask} onSent={release} /> : null;
}
