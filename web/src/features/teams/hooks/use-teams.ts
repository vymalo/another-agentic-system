import { useCallback, useEffect, useRef, useState } from "react";
import { api, problemMessage } from "@/lib/api/client";
import type { ApiTeam, ApiTeamInput, ApiTeamSummary } from "@/lib/api/types";
import { type Context, type Failure, failureOf, readFailureOf } from "../lib/editor";
import { deleteFailure, type Problem } from "../lib/teams";

/*
 * The person's own team presets (`listTeams` and `deleteTeam`, docs/api/teams-v1.md). The list is read when the page
 * opens and when the window regains focus. The page of `listTeams` is as large as the most one person holds, so one read
 * is the whole list. A read that is overtaken by a newer one is dropped.
 */

export type TeamsState =
  | { status: "loading" }
  | {
      status: "ready";
      /** Ordered by id, as the API gives them. */
      items: ApiTeamSummary[];
      /** The most one person holds, and how many they hold now. */
      limit: number;
      held: number;
      /** Why the last read failed, beside the list it left on screen; null after a good read. */
      readError: string | null;
    }
  /** 404: this orchestrator has no team presets. A fact, not a failure. */
  | { status: "off" }
  /** 403: the person's roles grant nothing at all. */
  | { status: "no-access" }
  /** 401 that the app's own session handling did not take. */
  | { status: "signed-out" }
  | { status: "error"; message: string };

export type DeleteResult = { ok: true } | { ok: false; message: string };
export type WriteResult = { ok: true; value: ApiTeam } | { ok: false; failure: Failure };
export type ReadResult =
  | { ok: true; value: ApiTeam }
  | { ok: false; failure: { message: string; reread: boolean; gone: boolean } };

const summaryOf = (t: ApiTeam): ApiTeamSummary => ({
  id: t.id,
  name: t.name,
  title: t.title,
  lead: t.lead,
  memberCount: t.members.length,
  revision: t.revision,
  updatedAt: t.updatedAt,
});

export type TeamsView = {
  state: TeamsState;
  reload: () => void;
  /** A preset that is already gone is deleted. Only if it is still at `revision`. */
  remove: (team: ApiTeamSummary) => Promise<DeleteResult>;
  /** The whole preset (`getTeam`), which the editor opens on. */
  get: (id: string) => Promise<ReadResult>;
  /** `createTeam`: the server's refusals are said in words, with where they point. */
  create: (input: ApiTeamInput, ctx: Context) => Promise<WriteResult>;
  /** `replaceTeam` at `revision`, the one the form was opened at. A stale one is refused, never overwritten. */
  replace: (
    id: string,
    revision: string,
    input: ApiTeamInput,
    ctx: Context,
  ) => Promise<WriteResult>;
};

const problemOf = (error: unknown, status: number): Problem & { at?: string } => {
  const e = (error ?? {}) as { code?: unknown; detail?: unknown; at?: unknown };
  return {
    status,
    ...(typeof e.code === "string" ? { code: e.code } : {}),
    ...(typeof e.detail === "string" ? { detail: e.detail } : {}),
    ...(typeof e.at === "string" ? { at: e.at } : {}),
  };
};

export function useTeams(): TeamsView {
  const [state, setState] = useState<TeamsState>({ status: "loading" });
  const asked = useRef(0);
  const settled = useRef(0);
  const alive = useRef(true);
  const shown = useRef(false);
  const lastRead = useRef(0);

  const load = useCallback(() => {
    const mine = ++asked.current;
    lastRead.current = Date.now();
    const apply = (next: TeamsState) => {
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
      .listTeams({})
      .then(({ data, error, response }) => {
        if (data) {
          shown.current = true;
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
  }, []);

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

  const remove = useCallback<TeamsView["remove"]>(
    async (team) => {
      const failed = (problem: Problem): DeleteResult => {
        const failure = deleteFailure(problem);
        if (failure.reread) load();
        return { ok: false, message: failure.message };
      };
      try {
        const { error, response } = await api.deleteTeam({
          teamId: team.id,
          revision: team.revision,
        });
        // a second delete is a 404: the preset is gone, which is what was asked
        if (response.ok || response.status === 404) {
          settled.current = ++asked.current;
          setState((s) =>
            s.status === "ready"
              ? {
                  ...s,
                  items: s.items.filter((x) => x.id !== team.id),
                  held: Math.max(0, s.held - 1),
                }
              : s,
          );
          return { ok: true };
        }
        return failed(problemOf(error, response.status));
      } catch {
        return failed({ status: 0 });
      }
    },
    [load],
  );

  /** A write answers with the preset as it is now, which replaces its row. */
  const put = useCallback((team: ApiTeam) => {
    // a read that began before this write may carry what it changed: it is dropped when it answers
    settled.current = ++asked.current;
    const row = summaryOf(team);
    setState((s) => {
      if (s.status !== "ready") return s;
      const known = s.items.some((x) => x.id === row.id);
      const items = known
        ? s.items.map((x) => (x.id === row.id ? row : x))
        : [...s.items, row].sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
      return { ...s, items, held: known ? s.held : s.held + 1 };
    });
  }, []);

  const failedWrite = useCallback(
    (problem: Problem, ctx: Context): { ok: false; failure: Failure } => {
      const failure = failureOf(problem, ctx);
      if (failure.reread) load();
      return { ok: false, failure };
    },
    [load],
  );

  const get = useCallback<TeamsView["get"]>(async (id) => {
    try {
      const { data, response } = await api.getTeam({ teamId: id });
      if (data) return { ok: true, value: data };
      return { ok: false, failure: readFailureOf({ status: response.status }) };
    } catch {
      return { ok: false, failure: readFailureOf({ status: 0 }) };
    }
  }, []);

  const create = useCallback<TeamsView["create"]>(
    async (input, ctx) => {
      try {
        const { data, error, response } = await api.createTeam({ body: input as never });
        if (data) {
          put(data);
          return { ok: true, value: data };
        }
        return failedWrite(problemOf(error, response.status), ctx);
      } catch {
        return failedWrite({ status: 0 }, ctx);
      }
    },
    [failedWrite, put],
  );

  const replace = useCallback<TeamsView["replace"]>(
    async (id, revision, input, ctx) => {
      try {
        const { data, error, response } = await api.replaceTeam({
          teamId: id,
          body: { ...input, revision } as never,
        });
        if (data) {
          put(data);
          return { ok: true, value: data };
        }
        return failedWrite(problemOf(error, response.status), ctx);
      } catch {
        return failedWrite({ status: 0 }, ctx);
      }
    },
    [failedWrite, put],
  );

  return { state, reload: load, remove, get, create, replace };
}
