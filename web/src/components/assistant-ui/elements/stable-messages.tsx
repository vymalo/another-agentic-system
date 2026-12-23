"use client";

import { ThreadPrimitive, useAuiState } from "@assistant-ui/react";
import { type ComponentType, useMemo, useRef } from "react";

/** How the AG-UI runtime names the message of a run before it has a name of its own (`react-ag-ui`). */
const OPTIMISTIC = "__optimistic__";

export type Keyed = { ids: readonly string[]; keys: readonly string[] };

/**
 * The React key of each message. The runtime renames the running turn when it gets its own id (when the job ends,
 * or when the server names the message): the message at that place keeps the key it had, so React keeps its
 * elements, and with them the person's focus and an open tooltip.
 */
export function stableKeys(before: Keyed, ids: readonly string[]): Keyed {
  const known = new Map(before.ids.map((id, i) => [id, before.keys[i] as string]));
  const present = new Set(ids);
  const keys = ids.map((id, i) => {
    const held = known.get(id);
    if (held !== undefined) return held;
    const old = before.ids[i];
    const renamed = old?.startsWith(OPTIMISTIC) && !present.has(old);
    return renamed ? (before.keys[i] as string) : id;
  });
  return { ids, keys };
}

/** `ThreadPrimitive.Messages` with `stableKeys`: the library keys by message id, so a rename mounts the turn again. */
export function StableMessages({
  UserMessage,
  AssistantMessage,
}: {
  UserMessage: ComponentType;
  AssistantMessage: ComponentType;
}) {
  // one string, so the list is drawn again only when an id changes (an id has no line break)
  const joined = useAuiState((s) => s.thread.messages.map((m) => m.id).join("\n"));
  const last = useRef<Keyed>({ ids: [], keys: [] });
  const keyed = useMemo(() => {
    last.current = stableKeys(last.current, joined ? joined.split("\n") : []);
    return last.current;
  }, [joined]);
  const components = useMemo(
    () => ({ UserMessage, AssistantMessage, SystemMessage: AssistantMessage }),
    [UserMessage, AssistantMessage],
  );
  return keyed.keys.map((key, index) => (
    <ThreadPrimitive.MessageByIndex key={key} index={index} components={components} />
  ));
}
