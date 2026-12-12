"use client";

import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { duration, n, plural } from "@/features/me/lib/format";
import { useThreadMonth } from "../hooks/use-thread-month";
import { CONVERSATION_LIMIT, shareLabel } from "../lib/thread-month";

/**
 * What this conversation used in the UTC month, from the person's usage ledger (ADR 0065 amended 2026-12-11): tokens in
 * and out, the sandbox's commands and time, and its share of the person's tokens that month. It sits in the ring's
 * details and reads when they open (the popover mounts it then). The month's figures are the person's own, so nothing
 * is read or drawn unless `owned`: a thread that is not the person's never shows the month of the person whose it is.
 */
export function ThreadMonth({ threadId, owned }: { threadId: string; owned: boolean }) {
  const read = useThreadMonth(threadId, owned);
  if (!owned) return null;
  return (
    <section
      aria-label="This conversation this month"
      className="mt-3 border-t border-border/60 pt-3"
    >
      <p className="text-xs font-medium text-muted-foreground">This conversation, this month</p>
      {read.status === "loading" ? <LoadingStatus>Loading this month</LoadingStatus> : null}
      {read.status === "unavailable" ? (
        <p className="mt-1 text-xs text-muted-foreground">
          This deployment does not report usage by month.
        </p>
      ) : null}
      {read.status === "error" ? (
        <div className="mt-1">
          <InlineStatus
            tone="error"
            role="alert"
            action={{ label: "Try again", onClick: read.reload }}
          >
            {read.message}
          </InlineStatus>
        </div>
      ) : null}
      {read.status === "ready" && read.usage.kind === "none" ? (
        <p className="mt-1 text-xs text-muted-foreground">Nothing of it is counted this month.</p>
      ) : null}
      {read.status === "ready" && read.usage.kind === "beyond" ? (
        <p className="mt-1 text-xs text-muted-foreground">
          It is not among the {n(CONVERSATION_LIMIT)} conversations that used most this month, so
          its share is small.
        </p>
      ) : null}
      {read.status === "ready" && read.usage.kind === "used" ? <Used usage={read.usage} /> : null}
    </section>
  );
}

function Used({
  usage,
}: {
  usage: Extract<import("../lib/thread-month").ThreadMonth, { kind: "used" }>;
}) {
  const share = shareLabel(usage.share);
  return (
    <>
      <p className="mt-1 text-sm font-medium" data-slot="share">
        {share ? `${share} of your tokens this month` : "No tokens were used this month"}
      </p>
      <dl className="mt-1 grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-xs tabular-nums">
        <dt className="text-muted-foreground">Tokens</dt>
        <dd>
          {n(usage.totalTokens)}
          <span className="text-muted-foreground">
            {" "}
            ({n(usage.inputTokens)} in, {n(usage.outputTokens)} out)
          </span>
        </dd>
        <dt className="text-muted-foreground">Sandbox</dt>
        <dd>
          {duration(usage.sandboxMilliseconds)}
          <span className="text-muted-foreground">
            {" "}
            · {plural(usage.sandboxCommands, "command")}
          </span>
          {usage.unmeasuredTasks > 0 ? (
            <span className="block text-muted-foreground">
              {plural(usage.unmeasuredTasks, "task")} not measured
            </span>
          ) : null}
        </dd>
        <dt className="text-muted-foreground">Tasks</dt>
        <dd>{n(usage.tasks)}</dd>
      </dl>
    </>
  );
}
