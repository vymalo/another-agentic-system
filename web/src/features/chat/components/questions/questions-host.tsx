"use client";

import { useAuiState } from "@assistant-ui/react";
import type { AgUiInterrupt } from "@assistant-ui/react-ag-ui";
import { type ReactNode, useCallback, useMemo, useState } from "react";
import { surfaceAsks } from "@/features/chat/lib/a2ui/surfaces";
import { isTextSet, readSet } from "@/features/chat/lib/questions/set";
import { type Ask, QuestionStepper } from "./question-stepper";

/**
 * The set the interrupts carry, or undefined when they carry none this build reads (then the box answers). The one `text`
 * question of a wait with no set is not drawn while a surface of the agent asks: that surface is the question, and the box
 * still answers in words.
 */
function askOf(interrupts: readonly AgUiInterrupt[], onSurface: boolean): Ask | undefined {
  const set = readSet(interrupts[0]?.metadata);
  if (!set || (onSurface && isTextSet(set))) return undefined;
  return { set, ids: interrupts.map((i) => i.id) };
}

/**
 * Draws the stepper while the thread waits on a set. The runtime takes the interrupts away the moment an answer is sent,
 * and a refused answer (422) leaves the set still waiting: so the set is held here until an answer is accepted
 * (`onSent`) or the thread stops waiting. One stepper a set (`key`): a new set starts afresh.
 */
export function QuestionsHost({
  interrupts,
  waiting,
}: {
  interrupts: readonly AgUiInterrupt[];
  waiting: boolean;
}): ReactNode {
  const onSurface = useAuiState((s) => surfaceAsks(s.thread.messages));
  const live = useMemo(() => askOf(interrupts, onSurface), [interrupts, onSurface]);
  const [held, setHeld] = useState<Ask | undefined>(live);
  // the set the thread waits on now is the one to hold (state derived while rendering, as React documents)
  if (live && live.set.askId !== held?.set.askId) setHeld(live);
  // a held stand-in question gives way as well, once the surface that asks has arrived
  if (onSurface && held && isTextSet(held.set)) setHeld(undefined);
  const release = useCallback(() => setHeld(undefined), []);
  const ask = live ?? (waiting ? held : undefined);
  return ask ? <QuestionStepper key={ask.set.askId} ask={ask} onSent={release} /> : null;
}
