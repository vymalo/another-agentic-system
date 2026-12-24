"use client";

import { ShieldQuestionIcon } from "lucide-react";
import { useId } from "react";
import { InlineStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import type { CallAnswer } from "../hooks/use-answer-call";
import type { HeldCall } from "../lib/held-call";

/**
 * The card of a tool call the agent holds for the person's yes (approvals/v1): what it asks, the tool and **all of what it runs with**
 * as plain text, and Allow or Cancel for that call alone. Where the arguments were cut, what is shown is not what runs: Allow is off
 * and the card says why.
 */
export function HeldCallCard({ call, answer }: { call: HeldCall; answer: CallAnswer }) {
  const heading = useId();
  const why = useId();
  return (
    <article
      data-slot="held-call"
      aria-labelledby={heading}
      className="flex w-full min-w-0 flex-col gap-2 rounded-xl border bg-card p-3.5"
    >
      <div className="flex min-w-0 items-start gap-2.5">
        <span
          aria-hidden="true"
          className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-brand/10 text-brand"
        >
          <ShieldQuestionIcon className="size-4" />
        </span>
        <div className="min-w-0 flex-1">
          <p id={heading} className="text-sm font-medium [overflow-wrap:anywhere]">
            The agent wants to use {call.tool}
          </p>
          {call.question ? (
            <p className="mt-1 text-[0.8125rem] whitespace-pre-wrap text-foreground/85 [overflow-wrap:anywhere]">
              {call.question}
            </p>
          ) : null}
        </div>
      </div>
      {call.shown !== undefined ? (
        <section
          aria-label="What it runs with"
          // biome-ignore lint/a11y/noNoninteractiveTabindex: a box that scrolls must be reachable by the keyboard
          tabIndex={0}
          className="max-h-60 overflow-auto rounded-md bg-muted p-2.5 focus-visible:outline-2 focus-visible:outline-ring"
        >
          <pre
            data-slot="held-call-arguments"
            className="font-mono text-xs whitespace-pre-wrap [overflow-wrap:anywhere]"
          >
            {call.shown}
          </pre>
        </section>
      ) : null}
      {call.whole ? null : (
        <p id={why} className="text-xs text-muted-foreground">
          Not all of what it runs with can be shown, so it cannot be allowed here. Cancel it and ask
          for something shorter.
        </p>
      )}
      <fieldset className="m-0 flex min-w-0 flex-wrap gap-2 border-0 p-0">
        <legend className="sr-only">Answer the call to {call.tool}</legend>
        <Button
          type="button"
          size="sm"
          disabled={answer.pending || !call.whole}
          aria-describedby={call.whole ? undefined : why}
          onClick={() => void answer.send(call.callId, "allow")}
        >
          Allow
        </Button>
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={answer.pending}
          onClick={() => void answer.send(call.callId, "refuse")}
        >
          Cancel
        </Button>
      </fieldset>
      {answer.problem ? (
        <InlineStatus tone="error" role="alert">
          {answer.problem}
        </InlineStatus>
      ) : null}
    </article>
  );
}
