"use client";

import { ArrowRightLeftIcon } from "lucide-react";
import { type FormEvent, useId, useState } from "react";
import { InlineStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { useThreadView } from "@/features/chat/components/thread-view";
import { cn } from "@/lib/utils";
import { type HandoffAnswer, useAnswer } from "../hooks/use-answer";
import { type HandoffCard, handoffOutcome, parseHandoff } from "../lib/cards";
import { Countdown } from "./countdown";

/** A note longer than this is cut to this many characters, with "Show all". */
const PREVIEW = 600;
/** The orchestrator's own bound on a note the person edits (ADR 0074, amendment A3): 8 KiB. */
const MAX_NOTE_BYTES = 8 * 1024;
const MEMBER = /^[A-Za-z0-9_-]{1,32}$/;

const bytes = (text: string) => new TextEncoder().encode(text).length;

/**
 * The card of a team's hand-off (`vymalo.handoff`, ADR 0074, docs/api/teams-v1.md "Answering a hand-off"): which member hands
 * the floor to whom, **the member's note as plain text** (never markup, a link or something to run), and while it waits the
 * person's four answers, each by `decideHandoff`, with the time the preset's timers have left. Once answered, or decided by a
 * timer, the card says how it ended and holds no button. A reader of a shared thread sees it inert.
 *
 * Said again at each change, the card is drawn in the run that first said it and reads its state from the thread.
 */
export function HandoffCardView({ data }: { data: unknown }) {
  const { handoffs, threadId, mayAnswer } = useThreadView();
  const said = parseHandoff(data);
  const marks = isRecord(data) ? data : {};
  if (!said || marks.home === false) return null;
  const id = typeof marks.card === "string" ? marks.card : undefined;
  const card = (id ? handoffs?.get(id) : undefined) ?? said;
  return <Body card={card} threadId={threadId} mayAnswer={mayAnswer === true} />;
}

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

type Mode = "idle" | "edit" | "redirect";

function Body({
  card,
  threadId,
  mayAnswer,
}: {
  card: HandoffCard;
  threadId: string | null | undefined;
  mayAnswer: boolean;
}) {
  const waiting = card.state === "pending";
  const title = `Hand-off ${card.proposal}`;
  const heading = useId();
  const answer = useAnswer(threadId);
  const [mode, setMode] = useState<Mode>("idle");
  const [full, setFull] = useState(false);
  const note = card.note ?? "";
  const cut = !full && note.length > PREVIEW;
  const to = card.to.map((n) => `@${n}`).join(", ");

  const send = async (body: HandoffAnswer) => {
    if (await answer.handoff(card.proposal, body)) setMode("idle");
  };
  const act = waiting && mayAnswer && !!threadId;

  return (
    <article
      data-slot="handoff-card"
      data-state={card.state}
      aria-labelledby={heading}
      className="flex w-full max-w-xl min-w-0 flex-col gap-2 rounded-xl border bg-card p-3.5"
    >
      <div className="flex min-w-0 items-start gap-2.5">
        <span
          aria-hidden="true"
          className={cn(
            "flex size-8 shrink-0 items-center justify-center rounded-lg bg-muted text-muted-foreground",
            waiting && "bg-brand/10 text-brand",
          )}
        >
          <ArrowRightLeftIcon className="size-4" />
        </span>
        <div className="min-w-0 flex-1">
          <p id={heading} className="text-sm font-medium [overflow-wrap:anywhere]">
            <span className="sr-only">{title}: </span>@{card.from} hands off to {to}
          </p>
          {note ? (
            <p
              data-slot="handoff-note"
              className="mt-1 text-[0.8125rem] whitespace-pre-wrap text-foreground/85 [overflow-wrap:anywhere]"
            >
              {cut ? `${note.slice(0, PREVIEW)}…` : note}
            </p>
          ) : null}
          {note.length > PREVIEW ? (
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
          {card.autoAfter !== undefined || card.expiresAfter !== undefined ? (
            <p
              data-slot="handoff-timers"
              className="flex flex-wrap gap-x-3 gap-y-0.5 text-xs text-muted-foreground"
            >
              <Countdown
                startedAt={card.proposedAt ?? card.at}
                afterSeconds={card.autoAfter}
                lead="Goes on by itself"
                done="Goes on by itself any moment"
              />
              <Countdown
                startedAt={card.proposedAt ?? card.at}
                afterSeconds={card.expiresAfter}
                lead="Expires"
                done="Expires any moment"
              />
            </p>
          ) : null}
          {act ? (
            mode === "edit" ? (
              <EditForm
                initial={note}
                pending={answer.pending}
                onCancel={() => setMode("idle")}
                onSend={(text) => send({ decision: "edit", note: text })}
              />
            ) : mode === "redirect" ? (
              <RedirectForm
                pending={answer.pending}
                onCancel={() => setMode("idle")}
                onSend={(names) => send({ decision: "redirect", to: names })}
              />
            ) : (
              <fieldset className="m-0 flex min-w-0 flex-wrap gap-2 border-0 p-0">
                <legend className="sr-only">Answer {title}</legend>
                <Button
                  type="button"
                  size="sm"
                  disabled={answer.pending}
                  onClick={() => void send({ decision: "approve" })}
                >
                  Approve
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={answer.pending}
                  onClick={() => setMode("edit")}
                >
                  Edit
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={answer.pending}
                  onClick={() => setMode("redirect")}
                >
                  Redirect
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="destructive"
                  disabled={answer.pending}
                  onClick={() => void send({ decision: "stop" })}
                >
                  Stop
                </Button>
              </fieldset>
            )
          ) : (
            <p data-slot="handoff-inert" className="text-xs text-muted-foreground">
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
        <p data-slot="handoff-outcome" role="status" className="text-xs text-muted-foreground">
          {handoffOutcome(card)}
        </p>
      )}
    </article>
  );
}

function EditForm({
  initial,
  pending,
  onCancel,
  onSend,
}: {
  initial: string;
  pending: boolean;
  onCancel: () => void;
  onSend: (note: string) => void;
}) {
  const field = useId();
  const [text, setText] = useState(initial);
  const size = bytes(text);
  const over = size > MAX_NOTE_BYTES;
  const blank = text.trim() === "";
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!over && !blank && !pending) onSend(text);
  };
  return (
    <form onSubmit={submit} className="flex flex-col gap-2">
      <label htmlFor={field} className="text-xs font-medium">
        The note the members are given
      </label>
      <textarea
        id={field}
        value={text}
        onChange={(e) => setText(e.target.value)}
        rows={4}
        aria-invalid={over || undefined}
        aria-describedby={`${field}-hint`}
        className="min-h-20 w-full rounded-md border border-input bg-transparent px-2.5 py-1.5 text-base outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 md:text-sm dark:bg-input/30"
      />
      <p
        id={`${field}-hint`}
        className={cn("text-xs text-muted-foreground", over && "text-destructive")}
      >
        {over
          ? `The note is ${size} bytes: 8 KiB at most. Put the rest in a file.`
          : "Plain text, 8 KiB at most."}
      </p>
      <div className="flex gap-2">
        <Button type="submit" size="sm" disabled={pending || over || blank}>
          Send edited note
        </Button>
        <Button type="button" size="sm" variant="ghost" disabled={pending} onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}

function RedirectForm({
  pending,
  onCancel,
  onSend,
}: {
  pending: boolean;
  onCancel: () => void;
  onSend: (names: string[]) => void;
}) {
  const field = useId();
  const [text, setText] = useState("");
  const names = text
    .split(",")
    .map((n) => n.trim().replace(/^@/, ""))
    .filter((n) => n !== "");
  const valid =
    names.length > 0 && new Set(names).size === names.length && names.every((n) => MEMBER.test(n));
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (valid && !pending) onSend(names);
  };
  return (
    <form onSubmit={submit} className="flex flex-col gap-2">
      <label htmlFor={field} className="text-xs font-medium">
        Send it to these members instead
      </label>
      <Input
        id={field}
        value={text}
        onChange={(e) => setText(e.target.value)}
        placeholder="reviewer, writer"
        autoComplete="off"
        aria-describedby={`${field}-hint`}
      />
      <p id={`${field}-hint`} className="text-xs text-muted-foreground">
        Member names of the team, separated by commas, each once and not the member that handed off.
      </p>
      <div className="flex gap-2">
        <Button type="submit" size="sm" disabled={pending || !valid}>
          Redirect
        </Button>
        <Button type="button" size="sm" variant="ghost" disabled={pending} onClick={onCancel}>
          Cancel
        </Button>
      </div>
    </form>
  );
}
