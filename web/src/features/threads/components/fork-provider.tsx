"use client";

import { XIcon } from "lucide-react";
import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useMemo,
  useRef,
  useState,
} from "react";
import { InlineStatus } from "@/components/inline-status";
import type { ThreadAgent } from "@/features/chat/lib/agui/thread-agent";
import type { NetworkTier } from "@/features/network/lib/network-tier";
import { type ForkTarget, useFork } from "@/features/threads/hooks/use-fork";
import type { Tier } from "@/features/tier/lib/tier";
import { isActive, type ThreadState } from "@/lib/api/types";
import { uuidv7 } from "@/lib/uuid";

/** What the chat needs to fork the open thread (ADR 0029); the defaults are those of a page with no thread. */
export type ThreadFork = {
  /** There is a thread to fork. False on the new-chat page, and on a thread the person may only read. */
  available: boolean;
  /**
   * Why the person may not act on this thread (`Read only: your roles do not let you write in threads.`):
   * a fork, an edit and the other agents of the menu are not offered. Null when they may.
   */
  readOnly: string | null;
  /** Set on a subagent's own thread: why it is not forked, edited or continued by another agent. */
  childReason?: string | null;
  /** The agent's turn is going on: nothing of it can be copied (the server says `turn_open`). */
  turnOpen: boolean;
  /** A fork is being made. */
  busy: boolean;
  /** Why the last fork was refused, in words (`TURN_OPEN_MESSAGE` for a turn that was not over). */
  error: string | null;
  /** What the refused request was: "fork" (from here, another agent), "edit" (a message said again) or "regenerate". */
  errorKind: "fork" | "edit" | "regenerate";
  clearError: () => void;
  /** "Fork from here" on the turn that is the run `runId`; false when that run's end is not known (yet). */
  canForkRun: (runId: string | undefined) => boolean;
  forkRun: (runId: string) => void;
  /** Continue the conversation so far in a new chat with this agent (and release). */
  continueWith: (target: ForkTarget) => Promise<boolean>;
  /** The `seq` of the log event a person's message came in (the runtime's id of it); undefined until the page has read it. */
  seqOfMessage: (messageId: string) => number | undefined;
  /**
   * Says the message at `seq` again as `text`, in a new branch of the conversation (`replace`), and
   * goes to it. `messageId` is the id the new message gets: one per editing session, so that a retry
   * after a dropped connection is the same request. Resolves `false`, with `error`, when it was refused.
   */
  editMessage: (seq: number, text: string, messageId: string) => Promise<boolean>;
  /**
   * Regenerate: says the message at `seq` again with the same `text` (an edit with the same words),
   * sent with no access tier, so the server keeps the one of the message it replaces. The answer is
   * a new version the page goes to. A repeat of the same request (after a dropped connection) is
   * the same request. Resolves `false`, with `error`, when it was refused.
   */
  regenerate: (seq: number, text: string) => Promise<boolean>;
};

const NONE: ThreadFork = {
  available: false,
  readOnly: null,
  childReason: null,
  turnOpen: false,
  busy: false,
  error: null,
  errorKind: "fork",
  clearError: () => {},
  canForkRun: () => false,
  forkRun: () => {},
  continueWith: async () => false,
  seqOfMessage: () => undefined,
  editMessage: async () => false,
  regenerate: async () => false,
};

const Context = createContext<ThreadFork>(NONE);

/** The fork actions of the open thread; the defaults (outside a thread) fork nothing. */
export const useThreadFork = (): ThreadFork => useContext(Context);

/**
 * Forking for the open thread: the turn actions, the agent menu's "continue with another agent"
 * and the edit of a message of the person (a branch). A thread the person may only read
 * (`readOnly`) offers none of it. It never forks a turn that is not over (`turnOpen`: the thread is queued, working or
 * verifying), and says why the server refused a fork that was made anyway (a turn that began after
 * the page last heard, `turn_open`) in a line under the top bar.
 */
export function ForkProvider({
  threadId,
  agent,
  state,
  lastSeq,
  readOnly = null,
  childReason = null,
  tier,
  networkTier,
  children,
}: {
  threadId: string;
  agent: ThreadAgent;
  state: ThreadState | undefined;
  /** Why the person may not act on the thread, when they may not (`threadAccess`): it forks nothing. */
  readOnly?: string | null;
  /**
   * Why a subagent's own thread forks nothing (a subagent is part of its parent chat): no fork, edit
   * or regenerate is offered there, and the agent menu says it. Null for any other thread.
   */
  childReason?: string | null;
  /** The newest event the page has read: what the answers about the log (`seqOfMessage`) move with. */
  lastSeq: number;
  /** The tier the composer sends with its next message (ADR 0061): an edit is sent under it too. */
  tier?: Tier | undefined;
  /** The network tier it sends with it (ADR 0062), likewise. */
  networkTier?: NetworkTier | undefined;
  children: ReactNode;
}) {
  const forker = useFork(threadId);
  const { fork, busy, error, clearError } = forker;
  const [errorKind, setErrorKind] = useState<"fork" | "edit" | "regenerate">("fork");
  const turnOpen = isActive(state);

  const canForkRun = useCallback(
    (runId: string | undefined) => runId !== undefined && agent.endOfRun(runId) !== undefined,
    [agent],
  );
  const forkRun = useCallback(
    (runId: string) => {
      const after = agent.endOfRun(runId);
      if (after !== undefined) void fork({ after });
    },
    [agent, fork],
  );
  const continueWith = useCallback(
    (target: ForkTarget) => {
      // the whole conversation: any event of the last turn names it
      const after = agent.getSnapshot().lastSeq;
      if (after <= 0) return Promise.resolve(false);
      setErrorKind("fork");
      return fork({ after, target });
    },
    [agent, fork],
  );
  const editMessage = useCallback(
    (seq: number, text: string, messageId: string) => {
      setErrorKind("edit");
      return fork({
        replace: seq,
        text,
        messageId,
        ...(tier ? { tier } : {}),
        ...(networkTier ? { networkTier } : {}),
      });
    },
    [fork, tier, networkTier],
  );
  // one id for each regenerate, kept only until it succeeds: a retry after a refusal is the same request
  // (the same fork id and message id), and the next regenerate, of this thread or another, is a new one
  const regenerating = useRef<{ key: string; id: string } | null>(null);
  const regenerate = useCallback(
    async (seq: number, text: string) => {
      const key = `${threadId}\n${seq}\n${text}`;
      if (regenerating.current?.key !== key) regenerating.current = { key, id: uuidv7() };
      const attempt = regenerating.current;
      setErrorKind("regenerate");
      // no tier and no network tier: the server keeps those of the message it replaces
      const made = await fork({ replace: seq, text, messageId: attempt.id });
      if (made && regenerating.current === attempt) regenerating.current = null;
      return made;
    },
    [fork, threadId],
  );
  // `lastSeq` is what makes the answer new: a message's `seq` is known once its group was read
  // biome-ignore lint/correctness/useExhaustiveDependencies: see above
  const seqOfMessage = useCallback((id: string) => agent.seqOfUser(id), [agent, lastSeq]);

  const value = useMemo<ThreadFork>(
    () => ({
      available: readOnly === null && childReason === null,
      readOnly,
      childReason,
      turnOpen,
      busy,
      error,
      errorKind,
      clearError,
      canForkRun,
      forkRun,
      continueWith,
      seqOfMessage,
      editMessage,
      regenerate,
    }),
    [
      readOnly,
      childReason,
      turnOpen,
      busy,
      error,
      errorKind,
      clearError,
      canForkRun,
      forkRun,
      continueWith,
      seqOfMessage,
      editMessage,
      regenerate,
    ],
  );
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

/** Why the last fork was refused, under the top bar; nothing when there is nothing to say. */
export function ForkError() {
  const { error, errorKind, clearError } = useThreadFork();
  if (!error) return null;
  return (
    <div className="mx-auto w-full max-w-3xl px-4 md:px-6">
      <InlineStatus
        tone="error"
        role="alert"
        action={{ label: "Dismiss", icon: XIcon, onClick: clearError }}
      >
        {errorKind === "edit"
          ? "Could not edit the message"
          : errorKind === "regenerate"
            ? "Could not regenerate the answer"
            : "Could not fork the chat"}
        :{" "}
        {errorKind === "regenerate"
          ? `${error.replace(/[.\s]+$/, "")}. You can edit the message instead.`
          : error}
      </InlineStatus>
    </div>
  );
}
