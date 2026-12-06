import { useCallback, useEffect, useRef, useState } from "react";
import { api, problemMessage } from "@/lib/api/client";
import type { ApiCreateSchedule, ApiSchedule } from "@/lib/api/types";
import { type Failure, failureOf } from "../lib/schedules";

/*
 * The person's own schedules (`listSchedules` and its siblings, docs/api/schedules-v1.md). The list is read when the page
 * opens, when the agent filter changes, and when the window regains focus (a firing makes a thread and moves `nextDue`
 * where nothing here could see it). A write answers with the schedule as it is now. A read that is overtaken by a newer
 * one is dropped, so a slow answer never replaces a fresher list.
 */

export type SchedulesState =
  | { status: "loading" }
  | {
      status: "ready";
      /** Ordered by id, as the API gives them. */
      items: ApiSchedule[];
      /** The most one person holds, and how many they hold now (over every agent, whatever the filter). */
      limit: number;
      held: number;
      /** Why the last read failed, beside the list it left on screen; null after a good read. */
      readError: string | null;
    }
  /** 404: this orchestrator has no schedules. A fact, not a failure. */
  | { status: "off" }
  /** 403: the person's roles grant nothing at all. */
  | { status: "no-access" }
  /** 401 that the app's own session handling did not take. */
  | { status: "signed-out" }
  | { status: "error"; message: string };

export type WriteResult<T = ApiSchedule> = { ok: true; value: T } | { ok: false; failure: Failure };

export type SchedulesView = {
  state: SchedulesState;
  reload: () => void;
  add: (body: ApiCreateSchedule) => Promise<WriteResult>;
  /** A schedule that is already gone is deleted. */
  remove: (id: string) => Promise<WriteResult<null>>;
};

type Problem = { status: number; code?: string; detail?: string; at?: string };

const problemOf = (error: unknown, status: number): Problem => {
  const e = (error ?? {}) as { code?: unknown; detail?: unknown; at?: unknown };
  return {
    status,
    ...(typeof e.code === "string" ? { code: e.code } : {}),
    ...(typeof e.detail === "string" ? { detail: e.detail } : {}),
    ...(typeof e.at === "string" ? { at: e.at } : {}),
  };
};

/** `agent` is the filter: "" is every agent. */
export function useSchedules(agent: string): SchedulesView {
  const [state, setState] = useState<SchedulesState>({ status: "loading" });
  const asked = useRef(0);
  const settled = useRef(0);
  const alive = useRef(true);
  const shown = useRef(false);
  const limit = useRef(50);
  const lastRead = useRef(0);

  const load = useCallback(() => {
    const mine = ++asked.current;
    lastRead.current = Date.now();
    const apply = (next: SchedulesState) => {
      if (!alive.current || mine < settled.current) return;
      settled.current = mine;
      setState(next);
    };
    const later = (readError: string) => {
      if (!alive.current || mine < settled.current) return;
      settled.current = mine;
      setState((s) => (s.status === "ready" ? { ...s, readError } : s));
    };
    api
      .listSchedules(agent === "" ? {} : { agent })
      .then(({ data, error, response }) => {
        if (data) {
          shown.current = true;
          limit.current = data.limit;
          apply({
            status: "ready",
            items: data.items,
            limit: data.limit,
            held: data.held,
            readError: null,
          });
        } else if (shown.current) {
          later(
            response.status === 401
              ? "You are signed out. Sign in again to see changes."
              : problemMessage(error),
          );
        } else if (response.status === 404) apply({ status: "off" });
        else if (response.status === 403) apply({ status: "no-access" });
        else if (response.status === 401) apply({ status: "signed-out" });
        else apply({ status: "error", message: problemMessage(error) });
      })
      .catch((e: unknown) => {
        if (shown.current) later(problemMessage(e));
        else apply({ status: "error", message: problemMessage(e) });
      });
  }, [agent]);

  useEffect(() => {
    alive.current = true;
    load();
    const again = () => {
      if (document.visibilityState === "hidden" || Date.now() - lastRead.current < 250) return;
      load();
    };
    window.addEventListener("focus", again);
    document.addEventListener("visibilitychange", again);
    return () => {
      alive.current = false;
      window.removeEventListener("focus", again);
      document.removeEventListener("visibilitychange", again);
    };
  }, [load]);

  const failed = useCallback(
    (problem: Problem): { ok: false; failure: Failure } => {
      const failure = failureOf(problem, { limit: limit.current });
      if (failure.reread) load();
      return { ok: false, failure };
    },
    [load],
  );

  const add = useCallback<SchedulesView["add"]>(
    async (body) => {
      try {
        const { data, error, response } = await api.createSchedule({ body });
        if (data) {
          // a read that began before this write may not hold it: read again, and drop the older one
          load();
          return { ok: true, value: data };
        }
        return failed(problemOf(error, response.status));
      } catch {
        return failed({ status: 0 });
      }
    },
    [failed, load],
  );

  const remove = useCallback<SchedulesView["remove"]>(
    async (id) => {
      try {
        const { error, response } = await api.deleteSchedule({ scheduleId: id });
        // a second delete is a 404: the schedule is gone, which is what was asked
        if (response.ok || response.status === 404) {
          settled.current = ++asked.current;
          setState((s) =>
            s.status === "ready"
              ? {
                  ...s,
                  items: s.items.filter((x) => x.id !== id),
                  held: Math.max(0, s.held - 1),
                }
              : s,
          );
          return { ok: true, value: null };
        }
        return failed(problemOf(error, response.status));
      } catch {
        return failed({ status: 0 });
      }
    },
    [failed],
  );

  return { state, reload: load, add, remove };
}
