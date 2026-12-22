import { useCallback, useEffect, useState } from "react";
import { api, problemMessage } from "@/lib/api/client";

export type Level = "all" | "needs_you" | "off";
export type ThreadLevel = Level | "inherit";

export type LevelState<L> =
  | { status: "loading" }
  | { status: "ready"; level: L }
  /** The deployment sends no notifications (`notifications_disabled`, a 404), or the thread is not the person's. */
  | { status: "unavailable" }
  | { status: "error"; message: string };

/** The person's own level and the language of ntfy's fixed text, which the web keeps as it reads it (`en`). */
export function useMyLevel(): LevelState<Level> & {
  save: (level: Level) => Promise<string | null>;
} {
  const [state, setState] = useState<LevelState<Level>>({ status: "loading" });
  useEffect(() => {
    let cancelled = false;
    api
      .getNotificationSettings({})
      .then(({ data, error, response }) => {
        if (cancelled) return;
        if (data) setState({ status: "ready", level: data.level });
        else if (response.status === 404) setState({ status: "unavailable" });
        else setState({ status: "error", message: problemMessage(error) });
      })
      .catch(
        (e: unknown) => !cancelled && setState({ status: "error", message: problemMessage(e) }),
      );
    return () => {
      cancelled = true;
    };
  }, []);
  const save = useCallback(async (level: Level) => {
    // `PUT` replaces the level and the language: the language is `en`, the only one there is
    try {
      const { data, error } = await api.putNotificationSettings({
        body: { level, language: "en" },
      });
      if (!data) return problemMessage(error);
      setState({ status: "ready", level: data.level });
      return null;
    } catch (e) {
      return problemMessage(e);
    }
  }, []);
  return { ...state, save };
}

/** One thread's own level (`inherit` until the person sets one). */
export function useThreadLevel(
  threadId: string | null,
): LevelState<ThreadLevel> & { save: (level: ThreadLevel) => Promise<string | null> } {
  const [state, setState] = useState<LevelState<ThreadLevel>>({ status: "loading" });
  useEffect(() => {
    if (threadId === null) return;
    let cancelled = false;
    setState({ status: "loading" });
    api
      .getThreadNotifications({ threadId })
      .then(({ data, error, response }) => {
        if (cancelled) return;
        if (data) setState({ status: "ready", level: data.level });
        else if (response.status === 404) setState({ status: "unavailable" });
        else setState({ status: "error", message: problemMessage(error) });
      })
      .catch(
        (e: unknown) => !cancelled && setState({ status: "error", message: problemMessage(e) }),
      );
    return () => {
      cancelled = true;
    };
  }, [threadId]);
  const save = useCallback(
    async (level: ThreadLevel) => {
      if (threadId === null) return null;
      try {
        const { data, error } = await api.putThreadNotifications({ threadId, body: { level } });
        if (!data) return problemMessage(error);
        setState({ status: "ready", level: data.level });
        return null;
      } catch (e) {
        return problemMessage(e);
      }
    },
    [threadId],
  );
  return { ...state, save };
}
