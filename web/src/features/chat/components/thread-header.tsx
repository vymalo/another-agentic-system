import { WifiOffIcon } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useState } from "react";
import { Hint } from "@/components/hint";
import { InlineStatus } from "@/components/inline-status";
import { Input } from "@/components/ui/input";
import { Skeleton } from "@/components/ui/skeleton";
import { AgentMenu } from "@/features/agents/components/agent-menu";
import type { AgentsView } from "@/features/agents/hooks/use-agents";
import { useDescribeThread } from "@/features/chat/hooks/use-describe-thread";
import { useExportThread } from "@/features/chat/hooks/use-export-thread";
import { type ThreadRenamer, useRenameThread } from "@/features/chat/hooks/use-rename-thread";
import { useShowDescriptions } from "@/features/chat/hooks/use-ui-config";
import type { Connection } from "@/features/chat/lib/agui/thread-agent";
import { ReadOnlyChip } from "@/features/me/components/read-only-notice";
import { useMe } from "@/features/me/hooks/use-me";
import { PanelToggle } from "@/features/panel/components/panel-toggle";
import { ShareChip } from "@/features/sharing/components/share-chip";
import { useShareThread } from "@/features/sharing/hooks/use-share-thread";
import { menuOffersShare, sharingOf } from "@/features/sharing/lib/sharing";
import { TemporaryChip } from "@/features/temporary/components/temporary-mark";
import { isTemporary } from "@/features/temporary/lib/temporary";
import { ForkError, useThreadFork } from "@/features/threads/components/fork-provider";
import type { ApiThread, ThreadState } from "@/lib/api/types";
import { StateBadge } from "./state-badge";
import { DescriptionField, ThreadDescription } from "./thread-description";
import { ThreadMenu } from "./thread-menu";

type Props = {
  thread: ApiThread | null;
  /** The agents, for the picker: it names the thread's agent and offers the others as a new chat. */
  agents: AgentsView;
  state: ThreadState | undefined;
  connection: Connection;
  /** The agent asked something and waits for the answer: a blocked thread is then "Your turn". */
  waiting: boolean;
  /** The sidebar controls in front of the picker (open the sidebar, the sheet on a phone). */
  leading?: ReactNode;
  /** The server renamed the thread: here it is, so the title is not stale until the next fetch. */
  onRenamed: (thread: ApiThread) => void;
};

/** Why the other agents cannot be chosen while the agent works (the menu says it under the lists). */
const CONTINUE_BLOCKED =
  "The agent is working. Another agent, or another release, can continue this conversation once the turn is over.";

/** The title as a field while it is renamed: Enter or leaving it saves, Escape gives it up. */
function TitleField({ renamer, current }: { renamer: ThreadRenamer; current: string }) {
  const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Enter") {
      event.preventDefault();
      renamer.save();
    } else if (event.key === "Escape") {
      event.preventDefault();
      renamer.cancel();
    }
  };
  return (
    <>
      {/* the page keeps its heading while the field is open */}
      <h1 className="sr-only">{current}</h1>
      <Input
        ref={renamer.field}
        value={renamer.draft ?? ""}
        onChange={(event) => renamer.change(event.target.value)}
        onKeyDown={onKeyDown}
        onBlur={renamer.save}
        maxLength={200}
        disabled={renamer.saving}
        aria-label="Thread title"
        aria-invalid={renamer.error !== null}
        className="h-8 max-w-md text-[0.9375rem]"
      />
    </>
  );
}

/**
 * The top bar of a thread: the agent picker (a menu, like a model picker), the title, the state,
 * and the overflow menu. The title is the page's heading; below `md` it is for screen readers only.
 * Under it the thread's description, a muted line a person can read in full and write (ADR 0035),
 * unless the configuration hides descriptions (`ui.showDescriptions`). A thread the person may only
 * read (ADR 0033) says "Read only" beside its state, and its menu does not rename or describe it. A
 * thread that is shared (ADR 0040) says so beside its state, "Shared · signed-in" or "Shared · public",
 * and its menu has "Share…" while the deployment lets the person share, or the thread is shared.
 */
export function ThreadHeader({
  thread,
  agents,
  state,
  connection,
  waiting,
  leading,
  onRenamed,
}: Props) {
  const exporter = useExportThread(thread?.id ?? null);
  const renamer = useRenameThread(thread, onRenamed);
  const describer = useDescribeThread(thread, onRenamed);
  const showDescription = useShowDescriptions();
  const fork = useThreadFork();
  const sharer = useShareThread(thread, onRenamed);
  const cap = sharingOf(useMe().me);
  // why a thread's notification level could not be saved; kept with its thread, so another one does not show it
  const [notify, setNotify] = useState<{ threadId: string; problem: string } | null>(null);
  return (
    <>
      <header className="flex h-14 shrink-0 items-center gap-1 px-2 md:px-4">
        {leading}
        <AgentMenu
          mode="thread"
          agents={agents}
          value={{
            agentId: thread?.target.agentId ?? null,
            release: thread?.target.release ?? null,
          }}
          onContinue={(to) =>
            to.agentId === null
              ? Promise.resolve(false)
              : fork.continueWith({ agentId: to.agentId, release: to.release })
          }
          {...(fork.readOnly
            ? { blocked: fork.readOnly }
            : fork.childReason
              ? { blocked: fork.childReason }
              : fork.turnOpen
                ? { blocked: CONTINUE_BLOCKED }
                : {})}
        />
        <div className="flex min-w-0 flex-1 items-center ps-2">
          {thread && renamer.draft !== null ? (
            <TitleField renamer={renamer} current={thread.title} />
          ) : thread ? (
            <h1
              className="min-w-0 truncate text-[0.9375rem] text-muted-foreground max-md:sr-only"
              title={thread.title}
            >
              {thread.title}
            </h1>
          ) : (
            <>
              <h1 className="sr-only">Loading thread…</h1>
              <Skeleton aria-hidden="true" className="h-5 w-48 max-md:hidden" />
            </>
          )}
        </div>
        <div className="flex shrink-0 items-center gap-2">
          {connection === "reconnecting" ? (
            <Hint label="Reconnecting…">
              <span
                role="status"
                className="inline-flex size-7 items-center justify-center rounded-full bg-muted text-muted-foreground"
              >
                <WifiOffIcon
                  aria-hidden="true"
                  className="size-3.5 motion-safe:animate-pulse"
                  strokeWidth={2.25}
                />
                <span className="sr-only">Reconnecting…</span>
              </span>
            </Hint>
          ) : null}
          {fork.readOnly ? <ReadOnlyChip /> : null}
          {thread?.share ? <ShareChip share={thread.share} /> : null}
          {isTemporary(thread) ? <TemporaryChip /> : null}
          <StateBadge state={state} needsAnswer={waiting} />
          <div className="flex items-center">
            <PanelToggle />
            <ThreadMenu
              exporter={exporter}
              renamer={renamer}
              {...(showDescription ? { describer, hasDescription: !!thread?.description } : {})}
              disabled={thread === null}
              {...(thread ? { threadId: thread.id } : {})}
              onNotifySaved={(problem) =>
                setNotify(problem && thread ? { threadId: thread.id, problem } : null)
              }
              {...(fork.readOnly ? { readOnly: fork.readOnly } : {})}
              {...(menuOffersShare(cap, thread?.share) && !fork.childReason
                ? { share: { sharer, cap } }
                : {})}
            />
          </div>
        </div>
      </header>
      {showDescription && thread && (describer.draft !== null || thread.description) ? (
        <div className="mx-auto w-full max-w-3xl px-4 pb-2 md:px-6">
          {describer.draft !== null ? (
            <DescriptionField describer={describer} />
          ) : thread.description ? (
            <ThreadDescription key={thread.id} text={thread.description} />
          ) : null}
        </div>
      ) : null}
      {describer.error ? (
        <div className="mx-auto w-full max-w-3xl px-4 md:px-6">
          <InlineStatus tone="error" role="alert">
            Could not save the description: {describer.error}
          </InlineStatus>
        </div>
      ) : null}
      {renamer.error ? (
        <div className="mx-auto w-full max-w-3xl px-4 md:px-6">
          <InlineStatus tone="error" role="alert">
            Could not rename the thread: {renamer.error}
          </InlineStatus>
        </div>
      ) : null}
      <ForkError />
      {notify && notify.threadId === thread?.id ? (
        <div className="mx-auto w-full max-w-3xl px-4 md:px-6">
          <InlineStatus tone="error" role="alert">
            Could not save the notification setting: {notify.problem}
          </InlineStatus>
        </div>
      ) : null}
      {exporter.error ? (
        <div className="mx-auto w-full max-w-3xl px-4 md:px-6">
          <InlineStatus tone="error" role="alert">
            Could not export the thread: {exporter.error}
          </InlineStatus>
        </div>
      ) : null}
    </>
  );
}
