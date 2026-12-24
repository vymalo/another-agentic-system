"use client";

import { createContext, type ReactNode, useContext } from "react";
import type { Keyed } from "@/components/assistant-ui/elements/stable-messages";
import type { HeldCall } from "@/features/approvals/lib/held-call";
import type { KeptFile } from "@/features/chat/lib/files";
import type { SessionCard, SessionStartCard } from "@/features/sessions/lib/cards";
import type { CheckpointCard, HandoffCard, TeamCard } from "@/features/teams/lib/cards";
import type { ApiThread, ThreadState } from "@/lib/api/types";

/** What the transcript needs to know about the thread beyond its messages. */
export type ThreadView = {
  /** The thread's state; undefined until known. */
  state: ThreadState | undefined;
  /** The agent asked a question and waits for the answer (an interrupt is open). */
  waiting: boolean;
  /** The thread's id (null in a new chat): what a page remembers of a plan is keyed by it and by the plan's id. */
  threadId?: string | null | undefined;
  /** The id of the agent the thread talks to (`adam`), for "Adam is starting…". */
  agentId: string | null;
  /**
   * The version of the UI catalog the thread has recorded (`STATE_SNAPSHOT.thread.uiCatalog`, ADR
   * 0023), when it has one: a surface that names a component this build lacks is "needs a newer
   * version of the app" when this is above the build's own, an error of the agent's otherwise.
   */
  catalogVersion?: number | undefined;
  /**
   * Where the thread was forked from, as the resource says it (ADR 0029): the parent's `threadId`
   * is gone once the parent is deleted, and then the divider is not a link.
   */
  forkedFrom?: ApiThread["forkedFrom"];
  /**
   * Agent turns before the first one the transcript holds, for a thread opened at its end (ADR 0059): the number of a turn is
   * its place among the turns held and this, so it does not change when older turns load.
   */
  turnsBefore?: number | undefined;
  /**
   * The keys of the thread's messages across the runtime's renames, held for the page so that every reader of the
   * turns (the chat's lines, the panel) knows a turn by the same one.
   */
  turnKeys?: { current: Keyed } | undefined;
  /** The thread's kept files before the first turn the transcript holds: an `Image` may name them too. */
  carriedFiles?: readonly KeptFile[] | undefined;
  /** The helper sessions' cards by card id and the starts by request, as the stream said them last (child-sessions/v1). */
  sessions?: ReadonlyMap<string, SessionCard> | undefined;
  sessionStarts?: ReadonlyMap<string, SessionStartCard> | undefined;
  /** A team's hand-off and checkpoint cards by card id, as the stream said them last (ADR 0074). */
  handoffs?: ReadonlyMap<string, HandoffCard> | undefined;
  checkpoints?: ReadonlyMap<string, CheckpointCard> | undefined;
  /** The team's members as the stream said them last (`vymalo.team`): the redirect picker's list. Absent until said. */
  team?: TeamCard | null | undefined;
  /** The tool call the agent holds for the person's yes (approvals/v1); null or absent when none waits. */
  approval?: HeldCall | null | undefined;
  /** The thread is the person's own to answer in: a reader of a shared thread sees a team's cards inert. */
  mayAnswer?: boolean | undefined;
  /** In a subagent's own thread: the live `session-self` card, its state as the stream said it last. */
  self?: SessionCard | null | undefined;
  /**
   * Puts text in the message box and moves the focus there, without sending it: what a suggestion
   * chip under the last answer does (ADR 0035, ADR 0013 rule 7).
   */
  fillComposer?: ((text: string) => void) | undefined;
};

const Context = createContext<ThreadView>({ state: undefined, waiting: false, agentId: null });

export function ThreadViewProvider({
  value,
  children,
}: {
  value: ThreadView;
  children: ReactNode;
}) {
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

export const useThreadView = (): ThreadView => useContext(Context);
