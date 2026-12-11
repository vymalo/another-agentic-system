import type { ApiMyUsageBreakdown } from "@/lib/api/types";

/**
 * What one conversation used in the UTC month and its share of the person's tokens (ADR 0065 amended 2026-12-11,
 * epic #338 slice 3). Built from two reads of the caller's own breakdown route: the month cut by conversation (the
 * conversation's group) and the month cut by kind (at most eight groups, never cut short: the month's whole tokens).
 * Pure: the page's hook reads, this reckons.
 */
export type Group = ApiMyUsageBreakdown["groups"][number];

/** The most conversations one read asks for (the route's ceiling): a conversation beyond them is not in the answer. */
export const CONVERSATION_LIMIT = 200;

export type ThreadMonth =
  /** The conversation has rows in the month. `share` is undefined when the month holds no tokens at all. */
  | {
      kind: "used";
      tasks: number;
      inputTokens: number;
      outputTokens: number;
      totalTokens: number;
      sandboxCommands: number;
      sandboxMilliseconds: number;
      unmeasuredTasks: number;
      share: number | undefined;
    }
  /** Nothing of it is counted in the month (it ran in an earlier month, or has not run). */
  | { kind: "none" }
  /** The conversation is not among the busiest the route lists, and the route says there are more. */
  | { kind: "beyond" };

/** The share of the month's tokens a part is, in 0 to 1; undefined for a month of no tokens (never a division by zero). */
export function shareOf(part: number, month: number): number | undefined {
  if (!Number.isFinite(part) || !Number.isFinite(month) || month <= 0) return undefined;
  return Math.min(1, Math.max(0, part / month));
}

/** `12 %`; `less than 1 %` for a share above zero that rounds to none; undefined for no share. */
export function shareLabel(share: number | undefined): string | undefined {
  if (share === undefined) return undefined;
  const whole = Math.round(share * 100);
  return share > 0 && whole === 0 ? "less than 1 %" : `${whole} %`;
}

export function threadMonth(
  threadId: string,
  conversations: ApiMyUsageBreakdown,
  kinds: ApiMyUsageBreakdown,
): ThreadMonth {
  const mine = conversations.groups.find((g) => g.conversation?.id === threadId);
  if (!mine) return conversations.more ? { kind: "beyond" } : { kind: "none" };
  const month = kinds.groups.reduce((sum, g) => sum + g.totalTokens, 0);
  return {
    kind: "used",
    tasks: mine.tasks,
    inputTokens: mine.inputTokens,
    outputTokens: mine.outputTokens,
    totalTokens: mine.totalTokens,
    sandboxCommands: mine.sandboxCommands,
    sandboxMilliseconds: mine.sandboxMilliseconds,
    unmeasuredTasks: mine.unmeasuredTasks,
    share: shareOf(mine.totalTokens, month),
  };
}
