import { useCallback, useEffect, useRef, useState } from "react";
import { api, problemMessage } from "@/lib/api/client";
import type { ApiKeyView } from "@/lib/api/types";

/*
 * The person's own API keys (`listMyApiKeys` and `revokeApiKey`, docs/api/api-keys.md). The list is read when the page
 * opens and when the window regains focus (a key may be revoked or end elsewhere). A read that is overtaken by a newer one
 * is dropped. Revoking answers 204, and a second revoke is a 404: the key is gone, which is what was asked.
 */

export type KeysState =
  | { status: "loading" }
  | {
      status: "ready";
      /** Newest first, as the API gives them. */
      keys: ApiKeyView[];
      /** `auth.followRoles.maxAgeHours`: how long a followed maker may go unseen; undefined where no key can follow. */
      followRolesMaxAgeHours: number | undefined;
      /** Why the last read failed, beside the list it left on screen; null after a good read. */
      readError: string | null;
    }
  /** 404: this deployment keeps no API keys. A fact, not a failure. */
  | { status: "off" }
  /** 403: the person's roles grant nothing at all. */
  | { status: "no-access" }
  | { status: "signed-out" }
  | { status: "error"; message: string };

export type RevokeResult = { ok: true } | { ok: false; message: string };

export type KeysView = {
  state: KeysState;
  reload: () => void;
  revoke: (id: string) => Promise<RevokeResult>;
};

export function useApiKeys(): KeysView {
  const [state, setState] = useState<KeysState>({ status: "loading" });
  const asked = useRef(0);
  const settled = useRef(0);
  const alive = useRef(true);
  const shown = useRef(false);
  const lastRead = useRef(0);

  const load = useCallback(() => {
    const mine = ++asked.current;
    lastRead.current = Date.now();
    const apply = (next: KeysState) => {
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
      .listMyApiKeys({})
      .then(({ data, error, response }) => {
        if (data && Array.isArray(data.keys)) {
          shown.current = true;
          apply({
            status: "ready",
            keys: data.keys,
            followRolesMaxAgeHours: data.followRolesMaxAgeHours ?? undefined,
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

  const revoke = useCallback<KeysView["revoke"]>(async (id) => {
    try {
      const { error, response } = await api.revokeApiKey({ keyId: id });
      if (response.ok || response.status === 404) {
        settled.current = ++asked.current;
        setState((s) =>
          s.status === "ready" ? { ...s, keys: s.keys.filter((k) => k.id !== id) } : s,
        );
        return { ok: true };
      }
      return {
        ok: false,
        message:
          response.status === 401
            ? "You are signed out. Sign in again to revoke the key."
            : problemMessage(error),
      };
    } catch (e) {
      return { ok: false, message: problemMessage(e) };
    }
  }, []);

  return { state, reload: load, revoke };
}
