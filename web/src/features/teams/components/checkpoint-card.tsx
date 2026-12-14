"use client";

import { PauseCircleIcon } from "lucide-react";
import { useId, useState } from "react";
import { InlineStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { useThreadView } from "@/features/chat/components/thread-view";
import { cn } from "@/lib/utils";
import { useAnswer } from "../hooks/use-answer";
import { checkpointOutcome, parseCheckpoint } from "../lib/cards";

const PREVIEW = 600;

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/**
 * The card of a team's checkpoint (`vymalo.checkpoint`, ADR 0074 decision 11, docs/api/team-checkpoints-v1.md): a member, or
 * the preset's "pause after" rule, stopped the team for the person. The member's reason is **plain text**. While it waits
 * there is one answer, Continue (`decideCheckpoint`), which starts no turn: the floor is the person's. Once answered or
 * replaced the card says how it ended. A reader of a shared thread sees it inert.
 */
export function CheckpointCardView({ data }: { data: unknown }) {
  const { checkpoints, threadId, mayAnswer } = useThreadView();
  const said = parseCheckpoint(data);
  const marks = isRecord(data) ? data : {};
  const heading = useId();
  const answer = useAnswer(threadId);
  const [full, setFull] = useState(false);
  if (!said || marks.home === false) return null;
  const id = typeof marks.card === "string" ? marks.card : undefined;
  const card = (id ? checkpoints?.get(id) : undefined) ?? said;
  const waiting = card.state === "pending";
  const cut = !full && card.reason.length > PREVIEW;
  const act = waiting && mayAnswer === true && !!threadId;
  return (
    <article
      data-slot="checkpoint-card"
      data-state={card.state}
      aria-labelledby={heading}
      className="flex w-full max-w-xl min-w-0 flex-col gap-2 rounded-xl border bg-card p-3.5"
    >
      <div className="flex min-w-0 items-start gap-2.5">
        <span
          aria-hidden="true"
          className={cn(
            "flex size-8 shrink-0 items-center justify-center rounded-lg bg-muted text-muted-foreground",
            waiting && "bg-warning/10 text-warning",
          )}
        >
          <PauseCircleIcon className="size-4" />
        </span>
        <div className="min-w-0 flex-1">
          <p id={heading} className="text-sm font-medium [overflow-wrap:anywhere]">
            <span className="sr-only">Checkpoint {card.checkpoint}: </span>@{card.member} asked for
            a checkpoint
          </p>
          {card.reason ? (
            <p
              data-slot="checkpoint-reason"
              className="mt-1 text-[0.8125rem] whitespace-pre-wrap text-foreground/85 [overflow-wrap:anywhere]"
            >
              {cut ? `${card.reason.slice(0, PREVIEW)}…` : card.reason}
            </p>
          ) : null}
          {card.reason.length > PREVIEW ? (
            <button
              type="button"
              aria-expanded={full}
              onClick={() => setFull((f) => !f)}
              className="mt-1 text-xs text-muted-foreground underline underline-offset-4 hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
            >
              {full ? "Show less" : "Show all"}
            </button>
          ) : null}
        </div>
      </div>
      {waiting ? (
        <>
          {act ? (
            <div>
              <Button
                type="button"
                size="sm"
                disabled={answer.pending}
                onClick={() => void answer.checkpoint(card.checkpoint)}
              >
                Continue
              </Button>
            </div>
          ) : (
            <p data-slot="checkpoint-inert" className="text-xs text-muted-foreground">
              Waiting for the owner of this thread.
            </p>
          )}
          {answer.problem ? (
            <InlineStatus tone="error" role="alert">
              {answer.problem}
            </InlineStatus>
          ) : null}
        </>
      ) : (
        <p data-slot="checkpoint-outcome" role="status" className="text-xs text-muted-foreground">
          {checkpointOutcome(card)}
        </p>
      )}
    </article>
  );
}
