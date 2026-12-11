"use client";

import Link from "next/link";
import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { type UsageCut, useMyUsageBreakdown } from "@/features/me/hooks/use-my-usage-breakdown";
import { duration, n, plural } from "@/features/me/lib/format";
import type { ApiMyUsageBreakdown } from "@/lib/api/types";

type Group = ApiMyUsageBreakdown["groups"][number];

/*
 * ADR 0065 (amended 2026-12-11): the month cut by conversation, agent, kind of work or day, as
 * `GET /api/me/usage/breakdown` answers. Tokens and sandbox time, as a table: no chart, since a list of numbers is the
 * form every person and every screen reader reads the same way. The groups of a cut add up to the month above it.
 */

const CUTS: { cut: UsageCut; label: string; first: string }[] = [
  { cut: "conversation", label: "Conversation", first: "Conversation" },
  { cut: "agent", label: "Agent", first: "Agent" },
  { cut: "kind", label: "Kind of work", first: "Kind of work" },
  { cut: "day", label: "Day", first: "Day (UTC)" },
];

/** The closed set of kinds (`docs/api/usage-v1/5-the-sandbox.md`); a word the page does not know is drawn as written. */
const KINDS: Record<string, string> = {
  agent: "The agent’s own work",
  sub_agent: "Sub-agent",
  asked_agent: "Asked agent",
  title: "Thread title",
  description: "Thread description",
  embedding: "Embedding",
  memory_refinement: "Memory refinement",
  speech: "Speech",
};

/** The tasks of erased threads are one group that names nothing: said plainly, never as a blank. */
const ERASED = "Deleted conversations";
const NO_TITLE = "Untitled conversation";

function Label({ cut, group }: { cut: UsageCut; group: Group }) {
  if (cut === "conversation") {
    const c = group.conversation;
    if (!c) {
      return (
        <>
          <span className="block font-medium">{ERASED}</span>
          <span className="block text-xs text-muted-foreground">Their titles are gone too.</span>
        </>
      );
    }
    return (
      <Link
        href={`/threads/${encodeURIComponent(c.id)}`}
        className="block font-medium break-words underline-offset-4 hover:underline focus-visible:underline"
      >
        {c.title || NO_TITLE}
      </Link>
    );
  }
  if (cut === "kind") {
    const kind = group.kind;
    return (
      <span className="block font-medium break-words">
        {kind ? (KINDS[kind] ?? kind) : "Not named"}
      </span>
    );
  }
  const word = cut === "day" ? group.day : group.agent;
  return (
    <span className={`block font-medium break-all ${cut === "day" ? "tabular-nums" : ""}`}>
      {word || "Not named"}
    </span>
  );
}

function Table({ breakdown, cut }: { breakdown: ApiMyUsageBreakdown; cut: UsageCut }) {
  const spec = CUTS.find((c) => c.cut === cut);
  return (
    <>
      <table className="w-full text-sm">
        <caption className="sr-only">Usage by {spec?.label.toLowerCase()}</caption>
        <thead>
          <tr className="border-b">
            <th
              scope="col"
              className="py-2 pe-3 text-start text-xs font-medium text-muted-foreground"
            >
              {spec?.first}
            </th>
            <th
              scope="col"
              className="py-2 pe-3 text-start text-xs font-medium text-muted-foreground"
            >
              Tokens
            </th>
            <th scope="col" className="py-2 text-end text-xs font-medium text-muted-foreground">
              Sandbox
            </th>
          </tr>
        </thead>
        <tbody>
          {breakdown.groups.map((g, i) => (
            <tr
              // biome-ignore lint/suspicious/noArrayIndexKey: the erased group has no member to name it; the answer's order is the identity
              key={`${g.day ?? g.kind ?? g.conversation?.id ?? g.agent ?? "none"}/${i}`}
              className="border-b border-border/60"
            >
              <th scope="row" className="min-w-0 py-2 pe-3 text-start align-top font-normal">
                <Label cut={cut} group={g} />
                <span className="block text-xs text-muted-foreground">
                  {plural(g.tasks, "task")}
                </span>
              </th>
              <td className="py-2 pe-3 align-top tabular-nums">
                <span className="block font-medium">{n(g.totalTokens)}</span>
                <span className="block text-xs text-muted-foreground">
                  {n(g.inputTokens)} in, {n(g.outputTokens)} out
                </span>
              </td>
              <td className="py-2 text-end align-top tabular-nums">
                <span className="block">{duration(g.sandboxMilliseconds)}</span>
                <span className="block text-xs text-muted-foreground">
                  {plural(g.sandboxCommands, "command")}
                </span>
                {g.unmeasuredTasks > 0 ? (
                  <span className="block text-xs text-muted-foreground">
                    {plural(g.unmeasuredTasks, "task")} not measured
                  </span>
                ) : null}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {breakdown.more ? (
        <p className="text-xs text-muted-foreground" data-slot="more">
          Only the first {n(breakdown.groups.length)} are listed; the rest are not shown.
        </p>
      ) : null}
    </>
  );
}

/** The month's breakdown: a choice of cut (a group of buttons, one pressed) and the table of that cut. */
export function UsageBreakdown({
  month,
  cut,
  onCut,
}: {
  month: string;
  cut: UsageCut;
  onCut: (cut: UsageCut) => void;
}) {
  const read = useMyUsageBreakdown(month, cut);
  return (
    <section aria-labelledby="usage-breakdown" className="flex flex-col gap-3">
      <h2 id="usage-breakdown" className="text-sm font-medium">
        Breakdown
      </h2>
      <fieldset className="flex min-w-0 flex-wrap gap-2 border-0 p-0">
        <legend className="sr-only">Break down by</legend>
        {CUTS.map((c) => (
          <Button
            key={c.cut}
            type="button"
            size="sm"
            variant={c.cut === cut ? "default" : "outline"}
            aria-pressed={c.cut === cut}
            onClick={() => onCut(c.cut)}
          >
            {c.label}
          </Button>
        ))}
      </fieldset>
      {read.status === "loading" ? <LoadingStatus>Loading breakdown</LoadingStatus> : null}
      {read.status === "ready" && read.breakdown.groups.length === 0 ? (
        <p className="text-sm text-muted-foreground">Nothing was used this month.</p>
      ) : null}
      {read.status === "ready" && read.breakdown.groups.length > 0 ? (
        <Table breakdown={read.breakdown} cut={cut} />
      ) : null}
      {read.status === "unavailable" ? (
        <InlineStatus role="status">This deployment does not report a breakdown.</InlineStatus>
      ) : null}
      {read.status === "error" ? (
        <InlineStatus
          tone="error"
          role="alert"
          action={{ label: "Try again", onClick: read.reload }}
        >
          {read.message}
        </InlineStatus>
      ) : null}
    </section>
  );
}
