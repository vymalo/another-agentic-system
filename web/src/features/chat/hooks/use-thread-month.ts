import { useCallback, useEffect, useState } from "react";
import { currentMonth } from "@/features/me/lib/month";
import { api, problemMessage } from "@/lib/api/client";
import type { ApiMyUsageBreakdown } from "@/lib/api/types";
import { CONVERSATION_LIMIT, type ThreadMonth, threadMonth } from "../lib/thread-month";

export type ThreadMonthState =
  | { status: "loading" }
  | { status: "ready"; month: string; usage: ThreadMonth }
  /** The orchestrator has no breakdown route (404, one from before it): a fact, not a failure. */
  | { status: "unavailable" }
  | { status: "error"; message: string };

const LOADING: ThreadMonthState = { status: "loading" };

type Read = { data?: ApiMyUsageBreakdown; error?: unknown; response: { status: number } };

const failure = (read: Read) =>
  read.error && typeof read.error === "object"
    ? problemMessage(read.error)
    : `The month's usage could not be read (error ${read.response.status}). Try again.`;

/**
 * What one conversation used in the current UTC month, and its share of the person's tokens (ADR 0065 amended
 * 2026-12-11): the month cut by conversation and the month cut by kind (its groups add up to the month), both the
 * caller's own, with no `owner`. Never cached; a read that is overtaken is dropped; an answer for another month or
 * cut is an error. `enabled` false reads nothing, so a person who does not own the thread never asks for, or is
 * shown, the month of the person whose it is.
 */
export function useThreadMonth(
  threadId: string,
  enabled: boolean,
): ThreadMonthState & { reload: () => void } {
  const [state, setState] = useState<{ asked: string; state: ThreadMonthState }>({
    asked: threadId,
    state: LOADING,
  });
  const [attempt, setAttempt] = useState(0);

  // biome-ignore lint/correctness/useExhaustiveDependencies: attempt re-runs the read on reload
  useEffect(() => {
    if (!enabled) return;
    let cancelled = false;
    const settle = (next: ThreadMonthState) => {
      if (!cancelled) setState({ asked: threadId, state: next });
    };
    const month = currentMonth();
    setState({ asked: threadId, state: LOADING });
    Promise.all([
      api.getMyUsageBreakdown({ month, by: "conversation", limit: CONVERSATION_LIMIT }),
      api.getMyUsageBreakdown({ month, by: "kind" }),
    ])
      .then(([conversations, kinds]) => {
        const bad = [conversations, kinds].find((r) => !r.data);
        if (bad) {
          settle(
            bad.response.status === 404
              ? { status: "unavailable" }
              : { status: "error", message: failure(bad) },
          );
          return;
        }
        const c = conversations.data;
        const k = kinds.data;
        if (
          !c ||
          !k ||
          c.month !== month ||
          k.month !== month ||
          c.by !== "conversation" ||
          k.by !== "kind" ||
          !Array.isArray(c.groups) ||
          !Array.isArray(k.groups)
        ) {
          settle({ status: "error", message: "The answer was for another cut. Try again." });
          return;
        }
        settle({ status: "ready", month, usage: threadMonth(threadId, c, k) });
      })
      .catch((e: unknown) => settle({ status: "error", message: problemMessage(e) }));
    return () => {
      cancelled = true;
    };
  }, [threadId, enabled, attempt]);

  const reload = useCallback(() => setAttempt((a) => a + 1), []);
  return { ...(enabled && state.asked === threadId ? state.state : LOADING), reload };
}
