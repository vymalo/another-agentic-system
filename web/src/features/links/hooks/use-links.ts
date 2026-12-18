import { useCallback, useEffect, useRef, useState } from "react";
import { api, problemCode, problemMessage } from "@/lib/api/client";
import type { ApiAccountLink } from "@/lib/api/types";
import { redirectUri, refusalWords } from "../lib/links";

/*
 * The person's links (`listMyLinks`, `startGithubLink`, `completeGithubLink`, `deleteGithubLink`, docs/api/config/people/links-procedures.md).
 * Reading a list needs no permission; starting a link needs `account.link`, and the server decides: its refusal is shown in
 * its words. The `code` of a flow is passed on and never kept.
 */

export type LinksState =
  | { status: "loading" }
  | { status: "ready"; github: ApiAccountLink }
  | { status: "signed-out" }
  | { status: "error"; message: string };

export type Failure = { ok: false; message: string; code?: string };
export type Result<T = unknown> = ({ ok: true } & T) | Failure;

export type LinksView = {
  state: LinksState;
  reload: () => void;
  /** Asks for the consent page and returns where to send the browser. */
  start: () => Promise<Result<{ url: string }>>;
  complete: (code: string, state: string) => Promise<Result>;
  /** `force`: remove the link here even if GitHub cannot be reached. */
  unlink: (force: boolean) => Promise<Result<{ revokedAtGitHub: boolean }>>;
};

const failed = (response: { status: number }, error: unknown, signedOut: string): Failure => ({
  ok: false,
  message:
    response.status === 401 ? signedOut : refusalWords(problemCode(error), problemMessage(error)),
  ...(problemCode(error) ? { code: problemCode(error) } : {}),
});

export function useLinks(): LinksView {
  const [state, setState] = useState<LinksState>({ status: "loading" });
  const alive = useRef(true);
  const asked = useRef(0);

  const load = useCallback(() => {
    const mine = ++asked.current;
    const apply = (next: LinksState) => {
      if (alive.current && mine === asked.current) setState(next);
    };
    api
      .listMyLinks({})
      .then(({ data, error, response }) => {
        if (data?.github) apply({ status: "ready", github: data.github });
        else if (response.status === 401) apply({ status: "signed-out" });
        else apply({ status: "error", message: problemMessage(error) });
      })
      .catch((e: unknown) => apply({ status: "error", message: problemMessage(e) }));
  }, []);

  useEffect(() => {
    alive.current = true;
    load();
    return () => {
      alive.current = false;
    };
  }, [load]);

  const start = useCallback<LinksView["start"]>(async () => {
    try {
      const { data, error, response } = await api.startGithubLink({
        body: { redirectUri: redirectUri(window.location.origin) },
      });
      if (data && /^https?:\/\//.test(data.authorizeUrl))
        return { ok: true, url: data.authorizeUrl };
      return failed(response, error, "You are signed out. Sign in again to link an account.");
    } catch (e) {
      return { ok: false, message: problemMessage(e) };
    }
  }, []);

  const complete = useCallback<LinksView["complete"]>(
    async (code, flow) => {
      try {
        const { data, error, response } = await api.completeGithubLink({
          body: { code, state: flow },
        });
        if (data) {
          setState({ status: "ready", github: data });
          return { ok: true };
        }
        return failed(response, error, "You are signed out. Sign in again, then link the account.");
      } catch (e) {
        return { ok: false, message: problemMessage(e) };
      } finally {
        load();
      }
    },
    [load],
  );

  const unlink = useCallback<LinksView["unlink"]>(async (force) => {
    try {
      const { data, error, response } = await api.deleteGithubLink(force ? { force: true } : {});
      if (data) {
        setState((s) =>
          s.status === "ready"
            ? { status: "ready", github: { available: s.github.available, state: "unlinked" } }
            : s,
        );
        return { ok: true, revokedAtGitHub: data.revokedAtGitHub };
      }
      return failed(response, error, "You are signed out. Sign in again to unlink the account.");
    } catch (e) {
      return { ok: false, message: problemMessage(e) };
    }
  }, []);

  return { state, reload: load, start, complete, unlink };
}
