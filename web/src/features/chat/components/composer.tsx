import { ComposerPrimitive, isMessageNotSentError, useAui, useAuiState } from "@assistant-ui/react";
import { useAgUiInterrupts, useAgUiSteerAway } from "@assistant-ui/react-ag-ui";
import { ArrowUpIcon, SquareIcon } from "lucide-react";
import {
  type FormEvent,
  type KeyboardEvent,
  type ReactNode,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from "react";
import { Hint } from "@/components/hint";
import { InlineStatus } from "@/components/inline-status";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { HeldCallCard } from "@/features/approvals/components/held-call-card";
import { useAnswerCall } from "@/features/approvals/hooks/use-answer-call";
import { asksByInterface } from "@/features/chat/lib/a2ui/surfaces";
import { SendError } from "@/features/chat/lib/agui/thread-agent";
import type { JobView, SendMode } from "@/features/chat/lib/agui/vymalo";
import { isTextSet, readSet } from "@/features/chat/lib/questions/set";
import { modeOfKey, stopRoundHint } from "@/features/chat/lib/send";
import type { AgentCommand } from "@/features/commands/lib/commands";
import { MentionChips } from "@/features/mentions/components/mention-chips";
import { MentionListbox } from "@/features/mentions/components/mention-listbox";
import { useMentions } from "@/features/mentions/hooks/use-mentions";
import { MentionsStore } from "@/features/mentions/lib/store";
import { PromptFillDialog } from "@/features/prompts/components/prompt-fill-dialog";
import { SlashMenu } from "@/features/slash/components/slash-menu";
import { useSlashMenu } from "@/features/slash/hooks/use-slash-menu";
import type { ApiAgent, ThreadState } from "@/lib/api/types";
import { isActive, isTerminal } from "@/lib/api/types";
import { cn } from "@/lib/utils";
import { QuestionsHost } from "./questions/questions-host";
import { SendSplit } from "./send-split";
import { useThreadView } from "./thread-view";

type Props = {
  /** The thread's state; undefined until known. */
  state: ThreadState | undefined;
  /** Where the job stands under a verification gate; null without one. */
  job?: JobView | null;
  /** The `RUN_ERROR` that ended the newest run, if it failed: why the thread is `failed`. */
  failure?: { code: string; message: string } | null;
  /** The new-thread page: no thread yet. */
  isNew: boolean;
  sendError: string | null;
  /** Ask the orchestrator to cancel (`POST /api/threads/{id}/cancel`). */
  onCancel: () => void;
  /** The textarea, so an A2UI `userMessage` can focus it. */
  inputRef?: RefObject<HTMLTextAreaElement | null>;
  /**
   * The left of the box's bottom row: the tools picker and its chips (`features/tools`); the chips of
   * the mentions follow them. The agent is picked in the top bar (agent-menu.tsx).
   */
  toolbar?: ReactNode;
  /**
   * The thread's token usage (ADR 0056, `usage-ring.tsx`): at the right of the box's bottom row, just
   * before Stop and Send. Absent, or nothing to show: nothing is drawn there.
   */
  usage?: ReactNode;
  /**
   * What is true of the message before it is sent, as lines above the box: the agent cannot use the
   * attached tools, a change of them was refused. The send error is the last of them.
   */
  notices?: ReactNode;
  /**
   * Mentioning agents (ADR 0026): the agents the person may mention here (invokable, and not the
   * agent that reads the message), and the store that keeps the mentions of the text in the box
   * (`features/mentions`). Absent: no "@" opens anything.
   */
  mentions?: {
    agents: readonly ApiAgent[];
    store: MentionsStore;
  };
  /**
   * The commands the agent in this thread serves (ADR 0079, `docs/api/commands-v1.md` section 6),
   * from its live card (`useCommands`). Empty or absent: the one `/` menu holds the person's prompts
   * alone, and says nothing about commands.
   */
  commands?: readonly AgentCommand[];
  /**
   * The thread is a subagent's own (child-sessions/v1): its round is what Stop ends, and where the
   * session closes when its round is stopped there is no Stop and send (the orchestrator refuses it).
   * The box of such a thread has no "@" (a subagent cannot ask agents).
   */
  child?: { keepOpen: boolean };
  /**
   * Sending while the agent works (ADR 0036). Absent: the box does not offer it (the thread's agent
   * is not known yet).
   */
  sending?: {
    /** `ThreadAgent.sendWhileWorking`: resolves when the orchestrator accepted the message. */
    send: (text: string, mode: SendMode) => Promise<void>;
    /**
     * A message that was refused: what the orchestrator said (the text is back in the box), and its
     * HTTP status when it answered (a 422 or a 503 has the agent list read again).
     */
    onFailed: (message: string, status?: number, code?: string) => void;
    /** Who works, for the menu ("Adam reads it at its next step"). */
    agent: string;
    /** Whether the agent's card lists `steer/v1`; null when it could not be read. */
    steers: boolean | null;
    /**
     * The conversation is on screen (the replay has been applied, or the newest turns imported): a person writes to what they
     * have seen, and the runs the stream delivered are in the transcript before the message is. A plain send made before is
     * held and goes out then: the import of a thread opened at its end replaces what the runtime holds (ADR 0059).
     */
    ready: boolean;
  };
};

/** `RUN_ERROR.code` of a job whose last attempt did not pass the verification gate (ADR 0018). */
export const CHECKS_FAILED = "checks_failed";

/** The commands of an agent that serves none: one value, so the menu's memos do not churn. */
const NO_COMMANDS: readonly AgentCommand[] = [];

const attempts = (n: number): string => `${n} ${n === 1 ? "attempt" : "attempts"}`;

/**
 * The message box. Sending is the runtime's: a message starts a run (`POST /agui/agents/{id}`).
 * Three things are ours: while an interrupt waits, the text is the interrupt's answer (a run that
 * `resume`s it); Stop asks the orchestrator, because the runtime's own cancel only detaches (AG-UI:
 * a consumer that leaves has a truncated run, not a cancelled one); and while the agent works the
 * box stays open and a message is sent with `vymalo.send` (ADR 0036): **Send** (Enter) steers, and
 * **Stop and send** (Ctrl/⌘+Shift+Enter, or the menu beside Send) interrupts. Stop is always there.
 * That send does not go through the runtime, whose own send would end the run it is showing as
 * cancelled (`ThreadAgent.sendWhileWorking` says why): the message comes back by the stream.
 */
export function Composer({
  state,
  job,
  failure,
  isNew,
  sendError,
  onCancel,
  inputRef,
  toolbar,
  usage,
  notices,
  mentions,
  commands,
  child,
  sending,
}: Props) {
  const aui = useAui();
  const interrupts = useAgUiInterrupts();
  const steerAway = useAgUiSteerAway();
  const composerEmpty = useAuiState((s) => s.composer.isEmpty);
  // "@" in the box opens the agents that may be mentioned, unless the box is an answer (a resume has no message to carry them)
  const [ownStore] = useState(() => new MentionsStore());
  const ownRef = useRef<HTMLTextAreaElement | null>(null);
  const boxRef = inputRef ?? ownRef;
  const store = mentions?.store ?? ownStore;
  const running = isActive(state);
  const notReady = sending !== undefined && !sending.ready;
  // A plain send made before the conversation is on screen, which goes out once it is. Not queued in the runtime: the message
  // would be in the transcript the import then replaces. It goes out as a submit of the box, as it would have, with whatever the
  // box holds and whatever the thread is doing by then.
  const [held, setHeld] = useState(false);
  useEffect(() => {
    if (!held || notReady) return;
    setHeld(false);
    boxRef.current?.closest("form")?.requestSubmit();
  }, [held, notReady, boxRef]);
  const finished = !isNew && isTerminal(state);
  const blocked = state === "blocked";
  // A thread never locks (ADR 0020): the box is always there. What the agent says next is
  // the placeholder's business, not a reason to disable it.
  // A set of the agent's own is answered in the stepper above the box: its answer is `{askId, answers}` for the questions it
  // names, which words in the box cannot be. The one `text` question of a wait with no set is the box's as well.
  const asked = readSet(interrupts[0]?.metadata);
  const stepperOnly = asked !== undefined && !isTextSet(asked);
  // A held tool call (approvals/v1) is answered by its card, never in words: a message refuses the call, then goes.
  const { approval, threadId } = useThreadView();
  const call = blocked ? (approval ?? null) : null;
  const answer = useAnswerCall(threadId);
  // A wait with no set of its own, under an interface the agent drew: the interface is the question, and the box answers as before.
  const byInterface = useAuiState((s) => asksByInterface(s.thread.messages));
  const quiet = byInterface && asked !== undefined && isTextSet(asked);
  const placeholder = stepperOnly
    ? "Answer the questions above, or choose Not now"
    : isNew
      ? "Describe a task for the agent…"
      : call
        ? "Sending a message cancels the call that waits for you"
        : blocked
          ? "Reply…"
          : state === "failed" || state === "cancelled"
            ? "Tell the agent how to go on…"
            : state === "idle"
              ? "Tell the team how to go on…"
              : "Send a follow-up…";

  // While the agent works (and does not wait for an answer) a message goes out with how it is
  // delivered; the runtime's own send would be a 409 on an open run.
  const whileWorking = running && interrupts.length === 0 && sending !== undefined;
  // One "/" menu over the agent's own commands (ADR 0079: the card's, already read, and a pick only
  // writes text) and the person's prompts (docs/api/prompts-v1.md: a pick fills one into the box),
  // as two labelled groups of one list (ADR 0067 slice P3). A pick never sends anything.
  const slashMenu = useSlashMenu({
    commands: commands ?? NO_COMMANDS,
    enabled: interrupts.length === 0,
    inputRef: boxRef,
  });
  const mention = useMentions({
    agents: mentions?.agents ?? [],
    store,
    inputRef: boxRef,
    // a message that is one "/name" is the slash menu's: the two lists never open together
    enabled: mentions !== undefined && interrupts.length === 0 && !slashMenu.open,
  });
  const sendWhileWorking = (mode: SendMode) => {
    if (!sending?.ready) return;
    const composer = aui.composer();
    const text = composer.getState().text.trim();
    if (!text) return;
    // what the message mentions, before the box is emptied: a refused one gets it back with its words
    const taken = store.take(text);
    composer.setText("");
    sending.send(text, mode).catch((e: unknown) => {
      // refused: nothing of it reached the log, so the words come back in front of anything written since,
      // with the agents they mention
      const since = composer.getState().text;
      composer.setText(store.restoreInFront(text, taken, since));
      if (e instanceof SendError) sending.onFailed(e.message, e.status, e.code);
      else sending.onFailed(e instanceof Error ? e.message : String(e));
    });
    focusBox();
  };
  // the button that was pressed is gone with the text: the box is where the person is
  const focusBox = () => {
    requestAnimationFrame(() => boxRef.current?.focus());
  };
  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    // the one "/" menu has the arrows, Enter, Tab and Escape while it is open, and so does the list
    // of agents; at most one of them is open
    slashMenu.onKeyDown(e);
    if (e.defaultPrevented) return;
    mention.onKeyDown(e);
    if (e.defaultPrevented) return;
    if (!whileWorking || e.nativeEvent.isComposing) return;
    const mode = modeOfKey(e, child?.keepOpen ?? true);
    if (!mode) return;
    e.preventDefault();
    sendWhileWorking(mode);
  };

  // The orchestrator takes no words while a call waits: the call is refused by its id, and the agent reads the message at its next
  // step. A call answered elsewhere meanwhile waits no more, so the message goes all the same. Any other refusal keeps the words.
  const refuseThenSend = async (callId: string) => {
    if (!sending?.ready || answer.pending || composerEmpty) return;
    if (await answer.send(callId, "refuse")) sendWhileWorking("steer");
  };

  // With an interrupt open the runtime refuses a plain message; the text answers it instead.
  const answerInterrupt = (e: FormEvent<HTMLFormElement>) => {
    if (whileWorking) {
      // a submit that is not a key we read (Ctrl+Enter): the same as Send
      e.preventDefault();
      sendWhileWorking("steer");
      return;
    }
    if (stepperOnly) {
      e.preventDefault();
      return;
    }
    if (call) {
      e.preventDefault();
      void refuseThenSend(call.callId);
      return;
    }
    if (interrupts.length === 0) {
      if (notReady) {
        e.preventDefault();
        if (!composerEmpty) setHeld(true);
      }
      return; // otherwise an ordinary send: the runtime's own handler
    }
    e.preventDefault();
    const composer = aui.composer();
    const text = composer.getState().text.trim();
    if (!text) return;
    composer.setText("");
    void steerAway(
      { role: "user", content: [{ type: "text", text }] },
      interrupts.map((i, n) =>
        n === 0
          ? {
              interruptId: i.id,
              status: "resolved" as const,
              payload: { askId: i.id, answers: [{ id: "answer", value: text }] },
            }
          : { interruptId: i.id, status: "cancelled" as const },
      ),
    ).catch((e: unknown) => {
      // a refused answer is reported through the runtime's onError; the draft comes back
      if (isMessageNotSentError(e)) composer.setText(text);
    });
  };

  const round =
    "size-9 shrink-0 rounded-full p-0 [&_svg:not([class*='size-'])]:size-4.5 disabled:bg-muted disabled:text-muted-foreground disabled:opacity-100";
  return (
    <div className={cn("flex flex-col gap-2", isNew ? "" : "pb-3")}>
      {/* The question is the agent's last message, in the conversation; the box only says that
          the agent waits, for a screen reader. The live region stays mounted and only its text
          changes: one that appears with its text is often not announced. */}
      <p role="status" className="sr-only">
        {blocked
          ? "Waiting for your answer."
          : held
            ? "Your message goes out as soon as the conversation is shown."
            : slashMenu.prompts.notice?.tone === "muted"
              ? slashMenu.prompts.notice.text
              : ""}
      </p>
      {finished && state === "failed" && failure?.code === CHECKS_FAILED ? (
        <Alert variant="destructive" role="status" data-slot="checks-failed" className="rounded-xl">
          <AlertTitle>
            {job ? `Checks failed after ${attempts(job.attempt)}` : "Checks failed"}
          </AlertTitle>
          <AlertDescription>
            The agent finished, but its work did not pass verification and no attempts are left. The
            findings are in the side panel, under Activity. Write a message to go on.
          </AlertDescription>
        </Alert>
      ) : null}
      {notices}
      {sendError ? (
        <InlineStatus tone="error" role="alert">
          {sendError}
        </InlineStatus>
      ) : null}
      {slashMenu.prompts.notice ? (
        <InlineStatus
          tone={slashMenu.prompts.notice.tone}
          role={slashMenu.prompts.notice.tone === "error" ? "alert" : undefined}
        >
          {slashMenu.prompts.notice.text}
        </InlineStatus>
      ) : null}
      {call ? <HeldCallCard key={call.callId} call={call} answer={answer} /> : null}
      <QuestionsHost interrupts={interrupts} waiting={blocked} quiet={quiet || call !== null} />
      <ComposerPrimitive.Root
        onSubmit={answerInterrupt}
        data-slot="composer"
        className="relative flex flex-col gap-1 rounded-3xl border border-input bg-card p-2 shadow-composer transition-[border-color,box-shadow] focus-within:border-ring/60 focus-within:ring-4 focus-within:ring-ring/15"
      >
        {slashMenu.open ? (
          <SlashMenu
            id={slashMenu.listboxId}
            commandOptions={slashMenu.commandOptions}
            promptOptions={slashMenu.promptOptions}
            showPrompts={slashMenu.showPrompts}
            state={slashMenu.prompts.state}
            query={slashMenu.query}
            active={slashMenu.active}
            onPick={slashMenu.pick}
            onHover={slashMenu.hover}
          />
        ) : null}
        {mention.open ? (
          <MentionListbox
            id={mention.listboxId}
            optionId={mention.optionId}
            options={mention.options}
            active={mention.active}
            onPick={mention.pick}
            onHover={mention.hover}
          />
        ) : null}
        <ComposerPrimitive.Input
          ref={boxRef}
          {...mention.comboboxProps}
          {...slashMenu.comboboxProps}
          className="max-h-60 min-h-11 w-full min-w-0 resize-none bg-transparent px-3 pt-2 pb-1 text-base leading-6 outline-none placeholder:text-muted-foreground disabled:cursor-not-allowed"
          aria-label="Message"
          disabled={stepperOnly}
          placeholder={placeholder}
          rows={1}
          maxRows={8}
          cancelOnEscape={false}
          // Enter sends. While the agent works `onKeyDown` takes it first (the runtime's own Enter
          // does nothing on an open run), and Ctrl/⌘+Shift+Enter is Stop and send.
          submitMode="enter"
          onKeyDown={onKeyDown}
          onSelect={mention.onSelect}
        />
        <div className="flex min-w-0 items-center gap-2 ps-1">
          <div className="flex min-w-0 flex-1 flex-wrap items-center gap-1.5">
            {toolbar}
            <MentionChips
              mentions={store.current}
              agents={mentions?.agents ?? []}
              onRemove={mention.remove}
            />
          </div>
          {usage}
          {running ? (
            <>
              <Hint label={child ? stopRoundHint(child.keepOpen) : "Stop the agent"} side="top">
                <Button
                  type="button"
                  variant="secondary"
                  aria-label="Stop"
                  className={cn(round, "bg-foreground text-background hover:bg-foreground/85")}
                  onClick={onCancel}
                >
                  <SquareIcon aria-hidden="true" className="size-3.5 fill-current" />
                </Button>
              </Hint>
              {whileWorking && !composerEmpty && sending ? (
                <SendSplit
                  agent={sending.agent}
                  steers={sending.steers}
                  loading={!sending.ready}
                  interrupt={child?.keepOpen ?? true}
                  onSend={sendWhileWorking}
                  onClosed={focusBox}
                />
              ) : null}
            </>
          ) : interrupts.length > 0 ? (
            // not ComposerPrimitive.Send: its click would also send the text as a plain message
            <Hint label="Send" side="top">
              <Button type="submit" aria-label="Send" className={round} disabled={composerEmpty}>
                <ArrowUpIcon aria-hidden="true" />
              </Button>
            </Hint>
          ) : notReady ? (
            // not ComposerPrimitive.Send either: its click sends at once, and this one waits for the conversation
            <Hint label="Send" side="top">
              <Button
                type="submit"
                aria-label="Send"
                className={round}
                disabled={composerEmpty}
                aria-busy={held || undefined}
              >
                <ArrowUpIcon aria-hidden="true" />
              </Button>
            </Hint>
          ) : (
            <Hint label="Send" side="top">
              <ComposerPrimitive.Send asChild>
                <Button type="submit" aria-label="Send" className={round}>
                  <ArrowUpIcon aria-hidden="true" />
                </Button>
              </ComposerPrimitive.Send>
            </Hint>
          )}
        </div>
      </ComposerPrimitive.Root>
      {slashMenu.prompts.filling ? (
        <PromptFillDialog
          prompt={slashMenu.prompts.filling}
          fill={slashMenu.prompts.fill}
          loadCurrent={slashMenu.prompts.loadCurrent}
          onFilled={slashMenu.prompts.filled}
          onClose={slashMenu.prompts.close}
        />
      ) : null}
      {isNew ? null : (
        <p className="px-4 text-center text-xs text-muted-foreground">
          Agents can make mistakes. Check their work.
        </p>
      )}
    </div>
  );
}
