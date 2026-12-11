import { useCallback, useEffect, useState } from "react";
import { api, problemMessage } from "@/lib/api/client";
import type { ApiMyUsageBreakdown } from "@/lib/api/types";

export type UsageCut = "day" | "kind" | "conversation" | "agent";

export type MyUsageBreakdownState =
  | { status: "loading" }
  | { status: "ready"; breakdown: ApiMyUsageBreakdown }
  /** `unavailable`: the orchestrator has no such route (404, one from before the breakdown): a fact, not a failure. */
  | { status: "unavailable" }
  | { status: "error"; message: string };

const LOADING: MyUsageBreakdownState = { status: "loading" };

function failure(error: unknown, status: number): string {
  if (error && typeof error === "object") return problemMessage(error);
  return `The breakdown could not be read (error ${status}). Try again.`;
}

/**
 * One cut of the caller's month (`GET /api/me/usage/breakdown?month=&by=`, ADR 0065 amended 2026-12-11). Like
 * `useMyUsage`: never cached, the state is held with the month and the cut it answers (so the render after either
 * changes is `loading`, never the last cut's rows), a read that is overtaken is dropped, and an answer that names
 * another month or cut than the one asked is an error. A 401 is not handled here: the page's own read of the
 * month shows the signed-out state, and a session that has lapsed is taken by the app's own session handling.
 */
export function useMyUsageBreakdown(
  month: string,
  by: UsageCut,
): MyUsageBreakdownState & { reload: () => void } {
  const key = `${month}/${by}`;
  const [held, setHeld] = useState<{ asked: string; state: MyUsageBreakdownState }>({
    asked: key,
    state: LOADING,
  });
  const [attempt, setAttempt] = useState(0);

  // biome-ignore lint/correctness/useExhaustiveDependencies: attempt re-runs the read on reload
  useEffect(() => {
    let cancelled = false;
    const settle = (state: MyUsageBreakdownState) => {
      if (!cancelled) setHeld({ asked: key, state });
    };
    setHeld({ asked: key, state: LOADING });
    api
      .getMyUsageBreakdown({ month, by })
      .then(({ data, error, response }) => {
        if (data) {
          settle(
            data.month === month && data.by === by && Array.isArray(data.groups)
              ? { status: "ready", breakdown: data }
              : { status: "error", message: "The answer was for another cut. Try again." },
          );
        } else if (response.status === 404) settle({ status: "unavailable" });
        else settle({ status: "error", message: failure(error, response.status) });
      })
      .catch((e: unknown) => settle({ status: "error", message: problemMessage(e) }));
    return () => {
      cancelled = true;
    };
  }, [key, month, by, attempt]);

  const reload = useCallback(() => setAttempt((a) => a + 1), []);
  return { ...(held.asked === key ? held.state : LOADING), reload };
}
