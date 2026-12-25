import { AbstractAgent, type BaseEvent, EventType, type RunAgentInput } from "@ag-ui/client";
import { MessageNotSentError } from "@assistant-ui/react";
import { Observable, ReplaySubject, type Subscription } from "rxjs";
import {
  APPROVAL_ANSWERED_EVENT,
  APPROVAL_EVENT,
  type HeldCall,
  parseHeldCall,
  stillHeld,
} from "@/features/approvals/lib/held-call";
import {
  OWN_CATALOG,
  type OwnCatalog,
  shouldSendCatalog,
  UI_CATALOG_PROP,
  type UiCatalogRef,
} from "@/features/chat/lib/a2ui/catalog";
import {
  foldUsage,
  NO_USAGE,
  type ThreadUsage,
  USAGE_EVENT,
  USAGE_TOTAL_EVENT,
  usageFromCarry,
} from "@/features/chat/lib/usage";
import { interfaceTag, localeProps } from "@/features/locale/lib/locale";
import { parseMentions } from "@/features/mentions/lib/mentions";
import {
  NETWORK_KEY,
  NETWORK_PROP,
  type NetworkTier,
  parseNetworkTier,
} from "@/features/network/lib/network-tier";
import { type Effort, pickProps } from "@/features/pick/lib/pick";
import {
  ACTIVITY_SESSION,
  ACTIVITY_SESSION_START,
  parseSession,
  parseSessionStart,
  SESSION_SELF_ID,
  type SessionCard,
  type SessionStartCard,
} from "@/features/sessions/lib/cards";
import { type ShareSource, sharedFileHref } from "@/features/sharing/lib/sharing";
import {
  ACTIVITY_CHECKPOINT,
  ACTIVITY_HANDOFF,
  ACTIVITY_TEAM,
  type CheckpointCard,
  type HandoffCard,
  newestHandoff,
  parseCheckpoint,
  parseHandoff,
  parseTeam,
  type TeamCard,
} from "@/features/teams/lib/cards";
import type { SentTiers } from "@/features/tier/lib/sent";
import { parseTier, TIER_KEY, TIER_PROP, type Tier } from "@/features/tier/lib/tier";
import { problemMessage } from "@/lib/api/client";
import type { JsonValue } from "@/lib/api/generated/chat/src/runtime";
import { chatClient, type Frame, publicClient, RpcRefusal } from "@/lib/api/rpc";
import { withSessionRefresh } from "@/lib/api/session-refresh";
import type { ApiActor, ApiHistoryPage, ApiMention, ThreadState } from "@/lib/api/types";
import { authenticatedFetch } from "@/lib/auth/fetch";
import { atApi } from "@/lib/runtime-config";
import { uuidv7 } from "@/lib/uuid";
import { backoffMs } from "./backoff";
import { DraftIds } from "./draft-ids";
import { type HistoryConfig, HistoryWindow, type PageMeta } from "./history-window";
import {
  applyLive,
  type Draft,
  isLiveActivity,
  isLiveNow,
  type LiveEvent,
  pending,
  resolveGroup,
} from "./live-drafts";
import {
  A2UI_SURFACE,
  ACTIVITY,
  ACTOR_KEY,
  ACTOR_PART,
  DELIVERY_KEY,
  type JobView,
  MEMBER_KEY,
  MENTIONS_KEY,
  MENTIONS_PROP,
  type MessageOrigin,
  ORIGIN_KEY,
  PURPOSE_KEY,
  PURPOSE_PART,
  parseDelivery,
  parseJob,
  parseMember,
  parseOrigin,
  parsePurpose,
  parseToolIds,
  parseUiCatalog,
  parseWhen,
  RELEASE_CHANNELS_URI,
  SEND_PROP,
  type SendMode,
  TEAM_PROP,
  TEMPORARY_PROP,
  TOOLS_PROP,
  WHEN_KEY,
} from "./vymalo";

/**
 * The AG-UI side of one thread (docs/api/agui.md, ADR 0012).
 *
 * `@assistant-ui/react-ag-ui` drives an `AbstractAgent`: it calls `run(input)` for a run it starts
 * and applies the events that come back. This agent serves those calls from ONE long-lived
 * connect stream per open thread (`connectThread`, our extension), so a run the
 * user starts, a run another tab started and a run that was already open when the page loaded all
 * reach the runtime the same way, and a dropped connection resumes with `lastEventId`.
 *
 * The API is CrateStack RPC (ADR 0125): a stream is a `@stream` procedure that answers a sequence of
 * `AguiFrame` items (`lib/api/rpc.ts`), read one at a time as they arrive. An `event` frame carries the
 * AG-UI event (`frame.event`) that is handled here as the SSE `data:` was; a `cursor` and a `keepalive`
 * only say the stream is alive.
 *
 * - `run(input)` is `runAgent`, read until `RUN_STARTED` (the run was accepted), then released. The
 *   events of that run are the connect stream's, routed here by `runId`.
 * - The connect stream is read in groups. A frame with an `id` closes a group (the orchestrator
 *   writes `id` on the last frame of every log event, with no text message open); only whole
 *   groups are handed on, so a cut connection never leaves half of a message in the runtime, and
 *   the reconnect (`lastEventId` = the last group) replays exactly what was not delivered.
 *   Groups at or below the last delivered `seq` are dropped, whatever the server sends.
 * - A run nobody here asked for (replay of an earlier run, another tab, a webhook) becomes an
 *   `ExternalRun`. `live-runs.ts` hands each one to the runtime, in order, through `adopt()`.
 * - `abortRun()` is a truncation, as in the protocol: it detaches this consumer and never cancels
 *   (the runtime calls it on unmount and on thread switches). Cancelling is `cancel()`.
 * - An A2UI surface (`a2ui-surface`) is handed to the runtime under our own activity type
 *   (`vymalo.a2ui-surface`), untouched. The runtime's own A2UI path converts a surface the moment
 *   it arrives, before any validator can run, drops `v0.9.1` operations (the version our
 *   orchestrator relays) and has no `openUrl`, so the surface stays an activity part that
 *   `lib/a2ui/prepare.ts` validates and the renderer draws (web/README.md, "A2UI surfaces").
 * - The UI catalog (ADR 0023): a run carries `forwardedProps["vymalo.uiCatalog"]` (this build's
 *   `{catalogId, version, digest, catalog}`) when the thread's last `STATE_SNAPSHOT` says it has
 *   none, or an older one, or another digest at the same version; the snapshot's
 *   `thread.uiCatalog` is kept in `ThreadSnapshot` for the renderer's "newer version" rule.
 * - The interface language (ADR 0085, `locale/v1`): a run that carries a message sends the tag of
 *   the page the person reads (`document.documentElement.lang`) as
 *   `forwardedProps["vymalo.locale"]`, read when the run goes out and only when it is a tag this
 *   build sends (`features/locale`). An action, a cancel or an answer to an interrupt carries none,
 *   and a page whose `lang` is not a tag sends none rather than risk a 400.
 * - Live text (ADR 0027, docs/api/agui/words/live-text.md): a frame marked `metadata["vymalo.live"]`
 *   that is not the log's own is a piece of a reply still being written. It has no `id:` (never a
 *   resume point), so it is read when it arrives, not held in a group, and it never reaches the
 *   runtime, whose transcript is the log: it is a **draft** (`getDrafts()`, see
 *   `live-drafts.ts`), drawn after the turn's parts. The log's message for the same id comes in its
 *   own group as `CONTENT{final}` + `END{final}`, which become the one message the runtime reads,
 *   made of the draft and the rest. A group that cannot be made whole (it continues a draft this
 *   connection never held) is not delivered and the connection is reopened at the last resume
 *   point, which says the message plainly. A cut connection forgets its drafts.
 * - Where a message or a turn is in the log (ADR 0029: forking and editing name events by `seq`):
 *   `seqOfUser(messageId)` is the `seq` of the event a person's message came in, and
 *   `endOfRun(runId)` the `seq` of the last event delivered for a run, which is "an event of the
 *   turn" for `forkThread {after}`. They are read from the groups as they are
 *   delivered, so they hold for the replay, a live run and a reconnect alike. A message this page sent
 *   is in the log under the id its draft minted (ADR 0082, C4), not under the one the runtime gave the
 *   message it draws, so `seqOfUser` resolves the runtime's id through that binding.
 * - A shared thread (ADR 0040, `source`): a reader follows it by its link's token, the same stream
 *   over `connectSharedThread` (signed in) or `connectPublicSharedThread`
 *   (anybody). It sends nothing, and the files its artifacts name are read by the shared route of
 *   the link (`/api/shared/{token}/artifacts/{sha256}`), not by the owner's: the `href` of an
 *   artifact is rewritten from its hash, here, so the rest of the app reads a file the way it always did.
 * - A user's action on a surface (`forwardedProps.a2uiAction`, from the runtime's
 *   `sendA2uiAction`, or staged by `stageA2uiAction` when an interrupt is open, which the runtime
 *   refuses to leave unanswered) goes out as a run with no message and no `resume`.
 */

/**
 * A user message the connect stream shows for an external run. `seq` is the log event it was
 * delivered with (the resume point of its group): what a fork or an edit of the message names.
 */
export type ExternalUserMessage = {
  id: string;
  text: string;
  actor?: ApiActor;
  seq?: number;
  /** `metadata["vymalo.at"]`: when the message was sent, in the log (RFC 3339); not the time it was read again. */
  at?: string;
  /** `metadata["vymalo.delivery"]`: the message was sent while the agent worked (ADR 0036). */
  delivery?: SendMode;
  /** `metadata["vymalo.mentions"]`: the agents the message mentions, as the log kept them (ADR 0026). */
  mentions?: ApiMention[];
  /** `metadata["vymalo.tier"]`: the access tier the message was sent under, as the log kept it (ADR 0061). */
  tier?: Tier;
  /** `metadata["vymalo.networkTier"]`: the network tier the message was sent under, as the log kept it (ADR 0062). */
  networkTier?: NetworkTier;
  /** `metadata["vymalo.origin"]`: a schedule of the person's fired the message (issue #414). */
  origin?: MessageOrigin;
};

/** A run that started without this consumer's `run()`. */
export class ExternalRun {
  /** Every event of the run for the runtime, replayed to whoever subscribes. */
  readonly frames = new ReplaySubject<BaseEvent>();
  readonly userMessages: ExternalUserMessage[] = [];
  /** Resolves when the run's first material is here: a user message, agent output or the end. */
  readonly leadIn: Promise<void>;
  /** Whether the run has been queued for the runtime: only once it has something to show (`ThreadAgent.material`). */
  offered = false;
  /** Whether the runtime shows the run (`ThreadAgent.applied`): until then the replay is not over. */
  settled = false;
  private release: () => void = () => {};

  constructor(readonly runId: string) {
    this.leadIn = new Promise<void>((resolve) => {
      this.release = resolve;
    });
  }

  markLeadIn() {
    this.release();
  }
}

export type Connection = "idle" | "connecting" | "open" | "reconnecting";

export type ThreadSnapshot = {
  connection: Connection;
  /** The `seq` of the last delivered group: the resume point (0 = nothing yet). */
  lastSeq: number;
  /** `STATE_SNAPSHOT.thread` of the last group: what the server says the thread is doing. */
  state: ThreadState | undefined;
  title: string | undefined;
  /**
   * `STATE_SNAPSHOT.job` of the last group, when the thread runs under a verification gate
   * (attempt, attempts there are, sources, commit); null without a gate (ADR 0018).
   */
  job: JobView | null;
  /**
   * `STATE_SNAPSHOT.thread.uiCatalog`: the catalog the thread's agents were told about (ADR 0023),
   * which decides whether a run carries this build's own and which surfaces it can draw;
   * undefined for a thread that has none.
   */
  uiCatalog: UiCatalogRef | undefined;
  /**
   * `STATE_SNAPSHOT.thread.tools`: the ids of the MCP servers attached to the thread (ADR 0024),
   * sorted; undefined when there are none (the member is absent then).
   */
  tools: string[] | undefined;
  /**
   * The `RUN_ERROR` that ended the newest run (`code` such as `agent_failed`, `checks_failed`), so
   * the page can say why a thread failed; null while a run is open and after a run that did not fail.
   */
  failure: { code: string; message: string } | null;
  /** The `runId` of the run that is open according to the delivered frames, if any. */
  openRun: string | null;
  /**
   * The newest run ended in an interrupt: the agent asked something and waits for the answer. The
   * runtime's own interrupt list says the same until a send fails and takes it back; this does
   * not, so the header can say "Your turn" for as long as the thread waits for the person.
   */
  waiting: boolean;
  /**
   * Runs the stream delivered that the runtime does not show yet (a replay being applied, another
   * tab's run on its way). The composer holds a send while there are any (`applied`, live-runs.ts):
   * a person replies to what is on screen, and a message sent through the runtime before then would
   * be hung off a head that is not the end of the conversation and replace the turns after it.
   */
  replaying: boolean;
  /** The connect stream answered 404: the thread does not exist for this user. */
  notFound: boolean;
  /** The last connect failure that is not a plain disconnect (401, 5xx). */
  error: string | null;
  /** How many sends the server refused, or could not be reached for (a counter, never reset). */
  sendFailures: number;
  /**
   * The thread's token usage (ADR 0056), folded from `CUSTOM` `vymalo.usage` and
   * `vymalo.usage_total` (`usage.ts`): never handed to the runtime, not part of the transcript.
   */
  usage: ThreadUsage;
  /**
   * The `vymalo.session` cards of the helper sessions this thread opened (child-sessions/v1), by card id
   * (`session-<seq>`), each with the newest content any event said. The card is said again in runs of its own;
   * it is drawn once, in its home run, and reads its live state here.
   */
  sessions: ReadonlyMap<string, SessionCard>;
  /**
   * The `vymalo.handoff` and `vymalo.checkpoint` cards of a team's thread (ADR 0074), by card id (`handoff-<n>`,
   * `checkpoint-<n>`): the newest state the stream said of each. A card is drawn once, in the run that first said it, and
   * reads its live state here, so the run of an answer draws nothing of its own.
   */
  handoffs: ReadonlyMap<string, HandoffCard>;
  checkpoints: ReadonlyMap<string, CheckpointCard>;
  /** A team thread's latest list of members (`vymalo.team`, replaced each time it is said); null before it is said. */
  team: TeamCard | null;
  /**
   * The tool call the agent holds for the person's yes (`vymalo.approval`, approvals/v1), until it is answered or its wait is over;
   * null otherwise. Never handed to the runtime: the card above the box draws it.
   */
  approval: HeldCall | null;
  /** The `vymalo.sessionStart` cards of a person's starts, by request, with the newest state. */
  sessionStarts: ReadonlyMap<string, SessionStartCard>;
  /** On a child thread: its own state, `session-self` (never drawn in the transcript). */
  self: SessionCard | null;
};

/**
 * A run the server refused or could not be reached for: nothing of it reached the log. It is
 * assistant-ui's `MessageNotSentError`, the signal a runtime gives for a send that never happened:
 * the composer takes its draft back, and the rejection is not reported as a crash.
 */
export class SendError extends MessageNotSentError {
  constructor(
    message: string,
    readonly status?: number,
    /** The refused run was an A2UI action: it carried no message, so there is nothing to take back. */
    readonly action = false,
    /** The problem's `code`, when the server gave one (`session_closed`, `child_mentions`, ...): what a screen words itself. */
    readonly code?: string,
    /** The question of a `questions/v1` set that a refused answer names (422): the sentence in `message` is for it. */
    readonly question?: string,
  ) {
    super(message);
    this.name = "SendError";
  }
}

/** An older page read and checked, not yet held: see `ThreadAgent.readEarlier`. */
export type EarlierRead = {
  /** The runs of the page, oldest first. */
  runs: ExternalRun[];
  /** Takes the page into the account, once. */
  commit: () => void;
};

/** A page of history as the contract says it (`HistoryPage`). */
type HistoryPageBody = ApiHistoryPage;

const metaOf = (page: HistoryPageBody): PageMeta => ({
  start: page.start,
  end: page.end,
  head: page.head,
  earlier: page.earlier,
  projection: page.projection,
});

/** What the page knows of the pages of history it holds (`ThreadAgent.getHistory`). */
export type HistoryView = {
  /** The thread was opened from its history: the transcript is a window on the end of it. */
  enabled: boolean;
  /** The log has events before the oldest page held. */
  earlier: boolean;
  /** Agent turns before the oldest page held (`carry.turns`): the number the first turn held is one after. */
  turnsBefore: number;
  /**
   * The kept files before the oldest page held (`carry.files`), each the `content` of its artifact activity, for a reader
   * through a link with the link's own `href`. An `Image` of a surface may name any file the thread holds.
   */
  files: readonly Record<string, unknown>[];
  /** The page was opened for a link to a message (`#m-<seq>`) that it could not reach: it shows the end of the thread. */
  anchorMissed: boolean;
};

const NO_FILES: readonly Record<string, unknown>[] = [];
const NO_HISTORY: HistoryView = {
  enabled: false,
  earlier: false,
  turnsBefore: 0,
  files: NO_FILES,
  anchorMissed: false,
};

/** How long the seed waits for whoever imports it before the thread is opened as it always was. */
const SEED_WAIT_MS = 30_000;

export type Target = {
  agentId: string | null;
  release: string | null;
  /**
   * The MCP servers a new chat attaches (ADR 0024): sent as `forwardedProps["vymalo.tools"]` on the
   * run that creates the thread, and only then. Absent for an open thread, whose set is changed
   * with `PUT /api/threads/{id}/tools` (`features/tools`).
   */
  tools?: readonly string[] | undefined;
  /**
   * A new chat is temporary (docs/api/temporary-chat-v1.md): sent as `forwardedProps["vymalo.temporary"]` on the run
   * that creates the thread, and only then. Absent for an open thread: a thread's flag is fixed when it is made.
   */
  temporary?: boolean | undefined;
  /**
   * The team preset a new chat starts with (ADR 0074): sent as `forwardedProps["vymalo.team"]` on the run that creates the
   * thread, and only then. Absent for an open thread: a team is formed once.
   */
  team?: string | undefined;
  /**
   * The access tier the person picked for the messages of the thread (ADR 0061): sent as
   * `forwardedProps["vymalo.tier"]` with each message, and with nothing else. Absent until they pick
   * one, and while the selected agent's card does not list the extension: the agent then works under
   * its own default and the orchestrator is told nothing.
   */
  tier?: Tier | undefined;
  /** The network tier they picked (ADR 0062), sent as `forwardedProps["vymalo.networkTier"]` the same way. */
  networkTier?: NetworkTier | undefined;
  /**
   * The model and the reasoning effort the person picked for the messages of the thread (ADR 0086,
   * `model-pick/v1` and `reasoning/v1`): sent as `forwardedProps["vymalo.model"]` and
   * `["vymalo.reasoningEffort"]` with each message, and with nothing else. An axis is absent until
   * they pick one, and while the selected agent's live card does not list that extension.
   */
  model?: string | undefined;
  effort?: Effort | undefined;
};

/** What `ThreadAgent` needs of the tiers of the messages it sends (`features/tier`'s `SentTiers`). */
export type TiersSink = Pick<SentTiers, "remember" | "forget">;
/** The same, of the network tiers (ADR 0062). */
export type NetworkTiersSink = Pick<SentTiers<NetworkTier>, "remember" | "forget">;

/** What `ThreadAgent` needs of the composer's mentions (`features/mentions`' `MentionsStore`). */
export type MentionsSource = {
  /** The mentions of the message that goes out as `text`, moved to it; kept for the bubble under `messageId`. */
  take(text: string, messageId?: string): ApiMention[];
  /** The run was accepted: what the box held is the log's now. */
  accepted(): void;
  /** The run was refused: the message is not in the transcript. */
  refused(messageId: string): void;
};

export type ThreadAgentOptions = {
  threadId: string;
  fetch?: typeof fetch;
  /** Empty in the app (the page's own origin); tests use an absolute one. */
  baseUrl?: string;
  /** The agent and release a send goes to (read at send time). */
  target: () => Target;
  /**
   * The thread is followed by a share link (ADR 0040): read-only, over the reader's route. Absent:
   * the owner's own thread.
   */
  source?: ShareSource;
  /** The UI catalog this build sends (ADR 0023); the build's own unless a test says otherwise. */
  catalog?: OwnCatalog;
  /**
   * The mentions of the message that goes out (ADR 0026): asked for the text of every message the
   * agent posts, sent as `forwardedProps["vymalo.mentions"]`. Absent: no message mentions anybody.
   */
  mentions?: MentionsSource;
  /**
   * Told the tier of each message that goes out under one (ADR 0061), by its id, and when the send is
   * refused: the bubble says the tier of a message this page sent, which the stream does not echo back.
   */
  tiers?: TiersSink;
  /** The same, of the network tier of each message (ADR 0062). */
  networkTiers?: NetworkTiersSink;
  /** A send begins (the composer clears its last error). */
  onSending?: () => void;
  /** A run was accepted (the server answered `RUN_STARTED`). */
  onAccepted?: (info: { threadId: string; runId: string }) => void;
  /**
   * Open the thread at its end (ADR 0059, docs/api/history.md): read the newest turns as a page of history, hand their
   * runs over as the **seed** (`takeSeed`), and follow the stream from the page's `end`, instead of replaying the whole log.
   * Asked when the stream is started, so a configuration that is read meanwhile counts. Absent, or returning undefined: the
   * log is replayed from its first event, as it always was (an orchestrator without `ui.history`, or a deployment that
   * leaves `ui.history.windowed` off).
   */
  history?: () => HistoryConfig | undefined;
  /**
   * The event a link names (`#m-<seq>`), asked when a thread is opened at its end: the first page then goes back to the chain
   * that holds it (`since`, at most the server's `maxTurns` turns), so the message is in the page. When the page cannot reach it,
   * the thread opens at its end and says so (`HistoryView.anchorMissed`).
   */
  anchor?: () => number | undefined;
  /**
   * The id of this device as the person's push device (ADR 0077, docs/api/notifications-v1.md "Presence"), asked for each time the
   * owner's connect stream is opened: sent as `deviceId` (the header `X-Vymalo-Device`), so that device gets no push for a
   * thread it shows. Absent, or returning undefined: the device is not registered and sends none. Not sent on a share link.
   */
  deviceId?: () => string | undefined;
  /** Delay before reconnect attempt `attempt` (0-based), in ms. */
  backoff?: (attempt: number) => number;
  sleep?: (ms: number, signal: AbortSignal) => Promise<void>;
};

/**
 * The orchestrator's keepalive (`docs/api/agui/connect/stream.md` §3: a `: keepalive` comment at
 * least every 15 s) and how many of them a client may miss before it takes the stream as dead (ADR 0082,
 * C3). Two missed heartbeats is a stream a proxy, a phone radio or a dead NAT entry holds open while
 * saying nothing: the socket is not closed, so only the silence can tell.
 */
export const KEEPALIVE_MS = 15_000;
export const MISSED_KEEPALIVES = 2;
/** How long the connect stream's reader waits with nothing at all — no frame, no comment. */
export const SILENCE_MS = KEEPALIVE_MS * MISSED_KEEPALIVES;

const defaultSleep = (ms: number, signal: AbortSignal) =>
  new Promise<void>((resolve) => {
    if (signal.aborted) return resolve();
    const timer = setTimeout(resolve, ms);
    signal.addEventListener(
      "abort",
      () => {
        clearTimeout(timer);
        resolve();
      },
      { once: true },
    );
  });

/** A group of the connect stream could not be told whole: reconnect at the last resume point. */
class Resync extends Error {}

type Ev = BaseEvent & Record<string, unknown>;
type Group = { events: Ev[]; id: number | undefined };
type Route =
  | { kind: "claimed"; runId: string; sink: ReplaySubject<BaseEvent> }
  | { kind: "external"; runId: string; run: ExternalRun };

const NO_SESSIONS: ReadonlyMap<string, SessionCard> = new Map();
const NO_STARTS: ReadonlyMap<string, SessionStartCard> = new Map();
const NO_HANDOFFS: ReadonlyMap<string, HandoffCard> = new Map();
const NO_CHECKPOINTS: ReadonlyMap<string, CheckpointCard> = new Map();
const NO_CARDS = {
  sessions: NO_SESSIONS,
  sessionStarts: NO_STARTS,
  self: null,
  handoffs: NO_HANDOFFS,
  checkpoints: NO_CHECKPOINTS,
  team: null,
};

/** The subagent of a session: `sub-session-<seq>` at its opening, `sub-session-<seq>-<seq of a report>` after one. */
const SESSION_SUBAGENT = /^sub-session-(\d+)(-\d+)?$/;

const str = (v: unknown): string | undefined => (typeof v === "string" ? v : undefined);
const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

const actorOf = (event: Ev): ApiActor | undefined => {
  const meta = event.metadata;
  const actor = isRecord(meta) ? meta[ACTOR_KEY] : undefined;
  return isRecord(actor) && str(actor.name) ? (actor as unknown as ApiActor) : undefined;
};

/** Text message frames of a user message: they belong to the transcript, not to a run's reply. */
const isUserText = (e: Ev, open: Set<string>): boolean => {
  const id = str(e.messageId);
  if (e.type === EventType.TEXT_MESSAGE_START) return e.role === "user";
  if (e.type === EventType.TEXT_MESSAGE_CONTENT || e.type === EventType.TEXT_MESSAGE_END) {
    return id !== undefined && open.has(id);
  }
  return false;
};

export class ThreadAgent extends AbstractAgent {
  private readonly rpc;
  private readonly publicRpc;
  private readonly options: ThreadAgentOptions;
  private snapshot: ThreadSnapshot = {
    connection: "idle",
    lastSeq: 0,
    state: undefined,
    title: undefined,
    job: null,
    uiCatalog: undefined,
    tools: undefined,
    failure: null,
    openRun: null,
    waiting: false,
    replaying: false,
    notFound: false,
    error: null,
    sendFailures: 0,
    usage: NO_USAGE,
    sessions: NO_SESSIONS,
    sessionStarts: NO_STARTS,
    self: null,
    handoffs: NO_HANDOFFS,
    checkpoints: NO_CHECKPOINTS,
    team: null,
    approval: null,
  };
  /** The team cards this stream (or page) said at least once: the first sight of one is its home, where it is drawn. */
  private readonly teamSeen = new Set<string>();
  /** The session cards whose subagent the open run started: the cards this run is the home of. */
  private readonly runHomes = new Set<string>();
  private readonly listeners = new Set<() => void>();
  // The replies that are still being written (live text). Apart from the snapshot, which moves
  // with every log event: a draft grows several times a second, and only the turn that draws it
  // should render for that.
  private drafts: readonly Draft[] = [];
  private readonly draftListeners = new Set<() => void>();
  private connectAbort: AbortController | undefined;
  private started = false;
  private pending: { events: Ev[] } = { events: [] };
  private route: Route | null = null;
  private readonly claims = new Map<string, ReplaySubject<BaseEvent>>();
  private readonly startedInvocations = new Set<string>();
  private readonly userTexts = new Map<string, ExternalUserMessage>();
  private readonly openUserText = new Set<string>();
  private readonly queue: ExternalRun[] = [];
  private waiter: ((run: ExternalRun | null) => void) | undefined;
  private adopted: ExternalRun | null = null;
  private posting: AbortController | undefined;
  /** The sends made while a run is open: `stop()` cancels them, which is how a call held for a sign-in is let go. */
  private readonly sends = new Set<AbortController>();
  private sendError: SendError | null = null;
  private stagedAction: Record<string, unknown> | undefined;
  /** The id each message the person sent goes out under: the draft's, keyed by the runtime's (ADR 0082, C4). */
  private readonly draftIds = new DraftIds();
  private readonly sentAs = new Map<string, string>();
  /** The `seq` of the group being delivered, for `userSeqs` and `runEnds`. */
  private groupSeq = 0;
  private readonly userSeqs = new Map<string, number>();
  private unsettled = 0;
  private readonly runEnds = new Map<string, number>();
  // ---- history (ADR 0059) ----
  /** The runs a page of history makes are collected here instead of being offered to the runtime. */
  private collect: ExternalRun[] | null = null;
  private window: HistoryWindow | null = null;
  private historyView: HistoryView = NO_HISTORY;
  /**
   * The usage events, in log order, of the pages held and of the stream after them, for a thread opened at its end (null
   * otherwise): an older page puts its events in front and the state is folded again from the carry of that page.
   */
  private usageLog: (readonly [string, unknown])[] | null = null;
  private readonly historyListeners = new Set<() => void>();
  /** The runs of the newest page, until `takeSeed`; and what the connect loop waits on until `seeded`. */
  private seed: ExternalRun[] | null = null;
  private seedDone: ((ok: boolean) => void) | null = null;
  /** The thread was opened (its first page read, or the stream started): a restart goes on from the cursor. */
  private opened = false;
  private older: Promise<EarlierRead> | null = null;
  /** While above zero, `nextExternalRun` hands nothing to the runtime (an import is being made). */
  private runsPaused = 0;
  private readonly resumers: (() => void)[] = [];

  constructor(options: ThreadAgentOptions) {
    super({ threadId: options.threadId });
    this.options = options;
    const fetchImpl = options.fetch ?? ((...args) => globalThis.fetch(...args));
    // a public reader carries nothing, but goes to the API's origin like everybody (`atApi`, ADR 0047)
    const send = async (request: Request) => fetchImpl(await atApi(request));
    // the connect stream's reconnect meets the expired session first: it refreshes it, or waits for
    // the person to sign in again, and goes on (a public reader has no session to expire: the
    // public route never answers 401, and it carries no token and opens no IndexedDB)
    const signed = (request: Request) => authenticatedFetch(request, fetchImpl);
    const baseUrl = options.baseUrl ?? "";
    this.rpc = chatClient(withSessionRefresh(signed), baseUrl);
    this.publicRpc = publicClient(send, baseUrl);
  }

  // ---- the observable state (useSyncExternalStore) ------------------------------------------

  getSnapshot = (): ThreadSnapshot => this.snapshot;

  onChange = (listener: () => void): (() => void) => {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  };

  /**
   * The replies that are still being written, oldest first, never in the runtime's transcript:
   * the turn draws them after its parts and the log's own message takes over (`live-drafts.ts`).
   */
  getDrafts = (): readonly Draft[] => this.drafts;

  /**
   * The `seq` of the log event a person's message arrived in (`TEXT_MESSAGE_START` of `messageId`),
   * once the group has been delivered; undefined before that, and for a message this page did not
   * see (a thread opened past it).
   */
  seqOfUser = (messageId: string): number | undefined =>
    this.userSeqs.get(this.sentAs.get(messageId) ?? messageId);

  /**
   * The `seq` of the last event delivered for the run `runId`: an event of the turn it belongs to,
   * the one a fork "from here" names (the server finds the end of the turn from it).
   */
  endOfRun = (runId: string): number | undefined => this.runEnds.get(runId);

  onDraftsChange = (listener: () => void): (() => void) => {
    this.draftListeners.add(listener);
    return () => void this.draftListeners.delete(listener);
  };

  private setDrafts(next: readonly Draft[]) {
    if (next === this.drafts) return;
    this.drafts = next;
    for (const l of [...this.draftListeners]) l();
  }

  private patch(p: Partial<ThreadSnapshot>) {
    this.snapshot = { ...this.snapshot, ...p };
    for (const l of [...this.listeners]) l();
  }

  // ---- the connect stream --------------------------------------------------------------------

  /** Start following the thread, from the last delivered `seq` on. Idempotent. */
  start() {
    if (this.started) return;
    this.started = true;
    this.connectAbort = new AbortController();
    void this.connectLoop(this.connectAbort.signal);
  }

  /**
   * Stop following (unmount, or nothing left to follow). A later `start()` resumes from the cursor.
   *
   * A send in flight is left alone: it is the runtime's run, which only `abortRun()` truncates.
   * The connect stream can deliver a run whole, and the page pause on its `Done`, before the
   * POST's own `RUN_STARTED` arrives; aborting the POST then would drop the reply it already holds.
   * A message sent while a run was open (`sendWhileWorking`) is not that: nothing waits for its
   * answer but the box, so it is cancelled here, which lets go a call that is held for a sign-in.
   */
  stop() {
    this.started = false;
    this.connectAbort?.abort();
    for (const send of this.sends) send.abort();
  }

  private async connectLoop(signal: AbortSignal) {
    const backoff = this.options.backoff ?? backoffMs;
    const sleep = this.options.sleep ?? defaultSleep;
    let attempt = 0;
    let opened = false;
    if (!this.opened && this.options.history?.()) {
      // the newest turns first, off the stream: it follows from where they end
      this.patch({ connection: "connecting" });
      const how = await this.openAtEnd(this.options.history() as HistoryConfig, signal);
      if (how === "gone" || signal.aborted) return;
    }
    this.opened = true;
    while (!signal.aborted) {
      this.patch({ connection: opened ? "reconnecting" : "connecting" });
      try {
        // The connect stream is the one that is followed for as long as the page is open, so it is the
        // one that can die without closing (ADR 0082, C3): two heartbeats missed and the reader lets go,
        // and this loop reopens from the last `id` as it does when the stream ends. A run's own response
        // is not watched: it is left at `RUN_STARTED`, and a watchdog there could turn a slow accept into
        // a second send.
        const frames = this.openStream(this.snapshot.lastSeq, signal, () => {
          opened = true;
          attempt = 0;
          this.patch({ connection: "open", error: null });
        });
        for await (const frame of frames) this.onFrame(frame);
      } catch (e) {
        if (e instanceof RpcRefusal && e.problem.status === 404) {
          this.patch({ notFound: true, connection: "idle" });
          return;
        }
        // a group that could not be made whole is a reconnect, not a failure to report
        if (!signal.aborted && !(e instanceof Resync)) {
          this.patch({
            error:
              e instanceof RpcRefusal
                ? e.problem.detail
                : e instanceof Error
                  ? e.message
                  : String(e),
          });
        }
      }
      // A cut connection: what was read after the last `id:` is discarded (the server sends it
      // again from the cursor), and so are the replies that were being written (the new
      // connection says them again from the start, or says the final message), then reconnect.
      this.pending = { events: [] };
      this.dropDrafts();
      if (signal.aborted) return;
      this.patch({ connection: "reconnecting" });
      await sleep(backoff(attempt++), signal);
    }
  }

  /**
   * One connect request, from `cursor` on (`lastEventId`, the resume point): the owner's procedure, or the reader's by the
   * link's token. The frames come as they are read; `onOpen` is called when the stream's answer begins.
   */
  private openStream(
    cursor: number,
    signal: AbortSignal,
    onOpen: () => void,
  ): AsyncGenerator<Frame> {
    const options = { signal, onOpen, silenceMs: SILENCE_MS };
    const resume = cursor > 0 ? { lastEventId: cursor } : {};
    const source = this.options.source;
    if (!source) {
      const deviceId = this.options.deviceId?.();
      return this.rpc.frames(
        "connectThread",
        { threadId: this.threadId, ...(deviceId ? { deviceId } : {}), ...resume },
        options,
      );
    }
    const args = { token: source.token, ...resume };
    return source.audience === "public"
      ? this.publicRpc.frames("connectPublicSharedThread", args, options)
      : this.rpc.frames("connectSharedThread", args, options);
  }

  /**
   * One item of a stream: an AG-UI event (with the `id` that closes its group, when it has one), or a cursor or a keep-alive,
   * which only say the stream is alive (the silence window is measured on every item).
   */
  private onFrame(frame: Frame) {
    if (frame.kind !== "event") return;
    const event = frame.event;
    if (!isRecord(event) || typeof event.type !== "string") {
      console.warn("Dropping an unparseable AG-UI frame");
      return;
    }
    this.acceptFrame(event as Ev, frame.id == null ? undefined : String(frame.id));
  }

  /** One frame of the stream, or of a page of history, with the `id:` it came with. */
  private acceptFrame(event: Ev, id: string | undefined) {
    if (isLiveNow(event)) {
      // a piece of a reply still being written: no `id:`, so no group to wait for
      this.live(event);
      return;
    }
    // An interface still being written (docs/api/agui/words/live-drawing.md): this page draws the
    // log's surface, which follows, and never an unfinished one.
    if (isLiveActivity(event)) return;
    this.pending.events.push(event);
    if (id === undefined) return;
    const events = this.pending.events;
    this.pending = { events: [] };
    const seq = Number(id);
    if (!Number.isSafeInteger(seq) || seq < 0) {
      console.warn(`Dropping a group with a bad id: ${id}`);
      return;
    }
    if (seq <= this.snapshot.lastSeq) return; // delivered before
    if (!this.deliver({ events, id: seq })) throw new Resync();
  }

  // ---- live text ------------------------------------------------------------------------------

  private live(event: Ev) {
    this.setDrafts(applyLive(this.drafts, event as LiveEvent));
  }

  private dropDrafts() {
    if (this.drafts.length > 0) this.setDrafts([]);
  }

  // ---- routing --------------------------------------------------------------------------------

  /** False when the group cannot be told whole (see `resolveGroup`): nothing of it was delivered. */
  private deliver(group: Group): boolean {
    // the replies the last group completed have reached the transcript by now
    const resolved = resolveGroup(pending(this.drafts), group.events as LiveEvent[]);
    if (!resolved) return false;
    this.setDrafts(resolved.drafts);
    this.groupSeq = group.id ?? this.groupSeq;
    for (const event of resolved.events) this.route1(event as Ev);
    if (group.id !== undefined) this.patch({ lastSeq: group.id });
    return true;
  }

  private route1(event: Ev) {
    switch (event.type) {
      case EventType.RUN_STARTED: {
        this.openUserText.clear();
        const runId = str(event.runId) ?? "";
        this.runEnds.set(runId, this.groupSeq);
        if (this.route?.runId === runId) return; // the preamble of a resumed run: already open
        if (this.route) this.finish(this.route, false);
        this.runHomes.clear();
        this.startedInvocations.clear();
        this.dropDrafts();
        const sink = this.claims.get(runId);
        if (sink) {
          // The POST answered RUN_STARTED to `run()`, which emitted it: not again.
          this.route = { kind: "claimed", runId, sink };
        } else {
          // queued for the runtime at its first material event, not here: a run that holds only
          // a snapshot (a rename of a finished thread) has nothing for the transcript
          const run = new ExternalRun(runId);
          this.route = { kind: "external", runId, run };
          run.frames.next(event);
        }
        this.patch({ openRun: runId, failure: null, waiting: false });
        return;
      }
      case EventType.STATE_SNAPSHOT: {
        const thread = isRecord(event.snapshot) ? event.snapshot.thread : undefined;
        if (isRecord(thread)) {
          const state = str(thread.state) as ThreadState | undefined;
          this.patch({
            state,
            title: str(thread.title) ?? this.snapshot.title,
            // a snapshot without a job is a thread without a gate
            job: parseJob(isRecord(event.snapshot) ? event.snapshot.job : undefined),
            // likewise: a snapshot without a catalog is a thread without one
            uiCatalog: parseUiCatalog(thread.uiCatalog) ?? undefined,
            // likewise: no `tools` is no server attached
            tools: parseToolIds(thread.tools),
          });
        }
        break;
      }
      case EventType.RUN_ERROR:
        this.patch({
          failure: { code: str(event.code) ?? "", message: str(event.message) ?? "" },
          waiting: false,
          approval: null,
        });
        break;
      case EventType.RUN_FINISHED:
        this.patch({
          waiting: isRecord(event.outcome) && event.outcome.type === "interrupt",
          approval: stillHeld(this.snapshot.approval, event.outcome),
        });
        break;
      case EventType.CUSTOM:
        if (event.name === APPROVAL_EVENT || event.name === APPROVAL_ANSWERED_EVENT) {
          // the answer opens the run that goes on, and takes the card away on the devices that did not press
          this.patch({
            approval: event.name === APPROVAL_EVENT ? parseHeldCall(event.value) : null,
          });
          if (this.route) this.runEnds.set(this.route.runId, this.groupSeq);
          return;
        }
        // token usage is the ring's, not the transcript's: folded here and never handed on, so a
        // run that holds only usage is not offered to the runtime
        if (event.name === USAGE_EVENT || event.name === USAGE_TOTAL_EVENT) {
          this.usageLog?.push([event.name, event.value]);
          const usage = foldUsage(this.snapshot.usage, event.name, event.value);
          if (usage !== this.snapshot.usage) this.patch({ usage });
          if (this.route) this.runEnds.set(this.route.runId, this.groupSeq);
          return;
        }
        break;
      default:
    }
    if (!this.route) {
      console.warn(`Dropping ${event.type} outside a run`);
      return;
    }
    const route = this.route;
    this.runEnds.set(route.runId, this.groupSeq);
    if (isUserText(event, this.openUserText)) {
      this.userText(route, event);
      return;
    }
    if (event.type === EventType.SUBAGENT_STARTED) {
      const invocation = str(event.subagentRunId) ?? "";
      if (this.startedInvocations.has(invocation)) return; // the preamble of a resumed run
      this.startedInvocations.add(invocation);
    }
    const ends = event.type === EventType.RUN_FINISHED || event.type === EventType.RUN_ERROR;
    if (route.kind === "external" && !route.run.offered && ends) {
      // A run that ends with nothing for the transcript but its snapshots: the snapshots have
      // updated this snapshot (the title, the state), and the runtime never hears of the run. A
      // failure or a wait it says again is the page's already (`failure`, `waiting`).
      this.finish(route, true);
      return;
    }
    // a session's cards and subagent frames are drawn in the run that opened them: any other run that
    // holds nothing else says the card again and is no turn
    const session = this.foldSession(event);
    if (route.kind === "external" && event.type !== EventType.STATE_SNAPSHOT && !session.quiet) {
      this.material(route.run);
    }
    for (const out of this.normalize(session.event, route.runId)) this.emit(route, out);
    if (event.type === EventType.RUN_FINISHED || event.type === EventType.RUN_ERROR) {
      this.finish(route, true);
    }
  }

  /**
   * Reads the cards of child sessions (child-sessions/v1) out of the event.
   *
   * - A session card (`session-<seq>`) and a start card (`session-start-<request>`) are kept in the snapshot, the
   *   newest content of each; the child's own card (`session-self`) is kept apart.
   * - A card is **home** in the run that holds `SUBAGENT_STARTED sub-session-<seq>` (no report suffix) for it; a start
   *   is home where it is `starting`. The event handed on says it (`home`) and names its card (`card`); only the home
   *   run draws the card, from the snapshot.
   * - `quiet` is a part of a session that makes no run worth showing: every other event of a session, and the
   *   child's own card. A run of nothing else is no turn.
   */
  private foldSession(event: Ev): { event: Ev; quiet: boolean } {
    if (
      event.type === EventType.SUBAGENT_STARTED ||
      event.type === EventType.SUBAGENT_FINISHED ||
      event.type === EventType.SUBAGENT_ERROR
    ) {
      const m = SESSION_SUBAGENT.exec(str(event.subagentRunId) ?? "");
      if (!m) return { event, quiet: false };
      const home = event.type === EventType.SUBAGENT_STARTED && m[2] === undefined;
      if (home) this.runHomes.add(`session-${m[1]}`);
      return { event, quiet: !home };
    }
    if (event.type !== EventType.ACTIVITY_SNAPSHOT) return { event, quiet: false };
    const type = str(event.activityType);
    const id = str(event.messageId) ?? "";
    if (type === ACTIVITY_SESSION) {
      const card = parseSession(event.content);
      if (!card) return { event, quiet: true };
      if (id === SESSION_SELF_ID) {
        this.patch({ self: card });
        return { event, quiet: true };
      }
      this.patch({ sessions: new Map(this.snapshot.sessions).set(id, card) });
      const home = this.runHomes.has(id);
      return { event: this.marked(event, id, home), quiet: !home };
    }
    if (type === ACTIVITY_SESSION_START) {
      const card = parseSessionStart(event.content);
      if (!card) return { event, quiet: true };
      this.patch({ sessionStarts: new Map(this.snapshot.sessionStarts).set(card.request, card) });
      if (card.state === "starting") this.runHomes.add(id);
      const home = this.runHomes.has(id);
      return { event: this.marked(event, id, home), quiet: !home };
    }
    if (type === ACTIVITY_TEAM) {
      // the member list feeds the redirect picker and draws nothing of its own
      const team = parseTeam(event.content);
      if (team) this.patch({ team });
      return { event, quiet: true };
    }
    if (type === ACTIVITY_HANDOFF || type === ACTIVITY_CHECKPOINT)
      return this.foldTeamCard(event, type, id);
    return { event, quiet: false };
  }

  /**
   * A team's hand-off or checkpoint card (ADR 0074): the newest content of each is kept in the snapshot, and the card is
   * drawn in the run that first said it, from the snapshot. The run of an answer says the card again (`replace`) and holds
   * nothing else a person reads, so it is no turn.
   */
  private foldTeamCard(event: Ev, type: string, id: string): { event: Ev; quiet: boolean } {
    if (type === ACTIVITY_HANDOFF) {
      const card = parseHandoff(event.content);
      if (!card) return { event, quiet: true };
      const handoffs = new Map(this.snapshot.handoffs);
      handoffs.set(id, newestHandoff(handoffs.get(id), card));
      this.patch({ handoffs });
    } else {
      const card = parseCheckpoint(event.content);
      if (!card) return { event, quiet: true };
      this.patch({ checkpoints: new Map(this.snapshot.checkpoints).set(id, card) });
    }
    const home = !this.teamSeen.has(id);
    this.teamSeen.add(id);
    return { event: this.marked(event, id, home), quiet: !home };
  }

  private marked(event: Ev, card: string, home: boolean): Ev {
    return { ...event, content: { ...(event.content as object), card, home } } as Ev;
  }

  /** A user text message: dropped in a claimed run (the requester holds it), else a transcript entry. */
  private userText(route: Route, e: Ev) {
    const id = str(e.messageId) ?? "";
    if (e.type === EventType.TEXT_MESSAGE_START) {
      this.openUserText.add(id);
      const actor = actorOf(e);
      const delivery = parseDelivery(isRecord(e.metadata) ? e.metadata[DELIVERY_KEY] : undefined);
      // the agents the person mentioned (ADR 0026); drawn against the text once it is whole
      const mentions = parseMentions(isRecord(e.metadata) ? e.metadata[MENTIONS_KEY] : undefined);
      // the access tier it was sent under (ADR 0061)
      const tier = parseTier(isRecord(e.metadata) ? e.metadata[TIER_KEY] : undefined);
      // the network tier it was sent under (ADR 0062)
      const networkTier = parseNetworkTier(
        isRecord(e.metadata) ? e.metadata[NETWORK_KEY] : undefined,
      );
      // one of the person's schedules fired it (issue #414)
      const origin = parseOrigin(isRecord(e.metadata) ? e.metadata[ORIGIN_KEY] : undefined);
      const at = parseWhen(isRecord(e.metadata) ? e.metadata[WHEN_KEY] : undefined);
      this.userSeqs.set(id, this.groupSeq);
      this.userTexts.set(id, {
        id,
        text: "",
        seq: this.groupSeq,
        ...(at ? { at: at.toISOString() } : {}),
        ...(actor ? { actor } : {}),
        ...(delivery ? { delivery } : {}),
        ...(mentions.length > 0 ? { mentions } : {}),
        ...(tier ? { tier } : {}),
        ...(networkTier ? { networkTier } : {}),
        ...(origin ? { origin } : {}),
      });
    } else if (e.type === EventType.TEXT_MESSAGE_CONTENT) {
      const m = this.userTexts.get(id);
      if (m) m.text += str(e.delta) ?? "";
    } else {
      this.openUserText.delete(id);
      const m = this.userTexts.get(id);
      this.userTexts.delete(id);
      if (m && route.kind === "external") {
        route.run.userMessages.push(m);
        this.material(route.run);
      }
    }
  }

  /**
   * The external run has something for the transcript: hand it to the runtime (`nextExternalRun`),
   * once, and let `leadIn` go.
   */
  private material(run: ExternalRun) {
    if (!run.offered) {
      run.offered = true;
      if (this.collect) {
        // a page of history: the seed makes the messages of its runs without the runtime
        this.collect.push(run);
      } else {
        this.unsettled++;
        this.patch({ replaying: true });
        this.queue.push(run);
        if (this.runsPaused === 0) this.waiter?.(this.queue.shift() ?? null);
      }
    }
    run.markLeadIn();
  }

  private emit(route: Route, event: BaseEvent) {
    if (route.kind === "claimed") route.sink.next(event);
    else route.run.frames.next(event);
  }

  private finish(route: Route, terminal: boolean) {
    if (route.kind === "claimed") {
      route.sink.complete();
      this.claims.delete(route.runId);
    } else {
      route.run.markLeadIn();
      route.run.frames.complete();
    }
    if (this.route === route) this.route = null;
    // the run is over: a reply that was still being written is not (the overlay ended it first)
    if (terminal) {
      this.dropDrafts();
      this.patch({ openRun: null });
    }
  }

  /**
   * What the runtime gets. It drops an event's `metadata`, so the actor moves into the activity
   * content, and into a `CUSTOM` marker part in front of an invocation's output (with the `runId`
   * of the run, which is how a turn finds its end in the log, `endOfRun`). What an assistant's
   * words are for (`vymalo.purpose`, ADR 0031) moves into a marker part right before the text it
   * marks, for the same reason: the turn reads it to keep the answer in the chat and file the
   * working text with the steps.
   */
  private normalize(frame: Ev, runId: string): BaseEvent[] {
    let event = frame;
    const source = this.options.source;
    if (
      source &&
      event.type === EventType.ACTIVITY_SNAPSHOT &&
      event.activityType === ACTIVITY.artifact &&
      isRecord(event.content)
    ) {
      event = { ...event, content: this.sharedFile(event.content, source) };
    }
    if (event.type === EventType.ACTIVITY_SNAPSHOT) {
      const type = str(event.activityType) ?? "";
      const actor = actorOf(event);
      if (type === A2UI_SURFACE && isRecord(event.content)) {
        // the label is the orchestrator's `vymalo.actor`; `surface` ties updates of one surface together
        return [
          {
            ...event,
            activityType: ACTIVITY.surface,
            content: {
              ...event.content,
              surface: str(event.messageId) ?? "",
              ...(actor ? { actor } : {}),
            },
          } as BaseEvent,
        ];
      }
      if (type === ACTIVITY.trustedRequest && isRecord(event.content)) {
        // `card` is the activity's `messageId` (`trusted-<seq>`): the receipt's action names the card
        // the person answered, and the runtime keeps no activity id of its own
        return [
          {
            ...event,
            content: {
              ...event.content,
              card: str(event.messageId) ?? "",
              ...(actor ? { actor } : {}),
            },
          } as BaseEvent,
        ];
      }
      if (actor && type.startsWith("vymalo.") && isRecord(event.content)) {
        return [{ ...event, content: { ...event.content, actor } } as BaseEvent];
      }
    }
    if (event.type === EventType.TEXT_MESSAGE_START && event.role === "assistant") {
      const purpose = parsePurpose(
        isRecord(event.metadata) ? event.metadata[PURPOSE_KEY] : undefined,
      );
      if (purpose) {
        const messageId = str(event.messageId);
        return [
          {
            type: EventType.CUSTOM,
            name: PURPOSE_PART,
            value: { purpose, ...(messageId ? { messageId } : {}) },
          } as BaseEvent,
          event,
        ];
      }
    }
    if (event.type === EventType.SUBAGENT_STARTED) {
      const actor = actorOf(event);
      if (actor) {
        // `runId` ties the turn the runtime builds to the run of the log, for a fork from it
        // `at`: when the invocation began, in the log: the runtime stamps the turn with the time the
        // frame arrived, which for a replay is now
        const at = parseWhen(isRecord(event.metadata) ? event.metadata[WHEN_KEY] : undefined);
        // the team member whose turn it is (ADR 0074), when the thread is a team's and the log says which
        const member = parseMember(
          isRecord(event.metadata) ? event.metadata[MEMBER_KEY] : undefined,
        );
        return [
          event,
          {
            type: EventType.CUSTOM,
            name: ACTOR_PART,
            value: {
              ...actor,
              runId,
              ...(at ? { at: at.toISOString() } : {}),
              ...(member ? { member } : {}),
            },
          } as BaseEvent,
        ];
      }
    }
    return [event];
  }

  /**
   * A kept file's artifact for a reader: `href` is the shared route of the link, made from the hash
   * (which the owner's `href` names too: `parseArtifact` takes only a payload where the two agree).
   * An artifact that is not a kept file is left as it is.
   */
  private sharedFile(
    content: Record<string, unknown>,
    source: ShareSource,
  ): Record<string, unknown> {
    const sha256 = str(content.sha256);
    if (str(content.href) === undefined || sha256 === undefined) return content;
    return { ...content, href: sharedFileHref(source.token, source.audience, sha256) };
  }

  // ---- external runs, for live-runs.ts --------------------------------------------------------

  /** The next run nobody here started, in log order; null when `signal` aborts first. */
  async nextExternalRun(signal?: AbortSignal): Promise<ExternalRun | null> {
    // an import is being made: the runtime is handed nothing until it has taken it (`pauseRuns`)
    while (this.runsPaused > 0) {
      if (signal?.aborted) return null;
      await new Promise<void>((resume) => {
        this.resumers.push(resume);
        signal?.addEventListener("abort", () => resume(), { once: true });
      });
    }
    const run = this.queue.shift();
    if (run) return run;
    if (signal?.aborted) return null;
    return new Promise((resolve) => {
      const done = (next: ExternalRun | null) => {
        signal?.removeEventListener("abort", onAbort);
        if (this.waiter === done) this.waiter = undefined;
        resolve(next);
      };
      const onAbort = () => done(null);
      signal?.addEventListener("abort", onAbort, { once: true });
      this.waiter = done;
    });
  }

  /**
   * The runtime shows `run` (its messages are in the transcript), or gave up on it: it no longer
   * holds a send back. Idempotent.
   */
  applied(run: ExternalRun) {
    if (run.settled) return;
    run.settled = true;
    this.unsettled = Math.max(0, this.unsettled - 1);
    if (this.unsettled === 0) this.patch({ replaying: false });
  }

  /** The next `run()` serves this run instead of sending a POST. */
  adopt(run: ExternalRun) {
    this.adopted = run;
  }

  // ---- history (ADR 0059) ---------------------------------------------------------------------

  /** What the page knows of the pages of history it holds. */
  getHistory = (): HistoryView => this.historyView;

  onHistoryChange = (listener: () => void): (() => void) => {
    this.historyListeners.add(listener);
    return () => void this.historyListeners.delete(listener);
  };

  private setHistory(next: HistoryView) {
    const was = this.historyView;
    if (
      next.enabled === was.enabled &&
      next.earlier === was.earlier &&
      next.turnsBefore === was.turnsBefore &&
      next.files === was.files &&
      next.anchorMissed === was.anchorMissed
    ) {
      return;
    }
    this.historyView = next;
    for (const l of [...this.historyListeners]) l();
  }

  /**
   * Opens the thread at its end: the newest page is read, its runs become the seed, and the stream is left to follow from
   * the page's `end` once the seed is in the runtime. `gone` when the caller left. Any failure to read the page, a 404 included,
   * opens the thread the old way, from the first event: nothing is lost but the speed. A 404 may be an orchestrator that does not
   * serve the route as much as a thread that is not there, and the stream says which (`start`).
   */
  private async openAtEnd(
    config: HistoryConfig,
    signal: AbortSignal,
  ): Promise<"seeded" | "replay" | "gone"> {
    // a start that follows one that left before the seed was in begins again
    this.window = null;
    this.seed = null;
    this.userSeqs.clear();
    this.runEnds.clear();
    this.teamSeen.clear();
    this.patch({ lastSeq: 0, usage: NO_USAGE, ...NO_CARDS });
    // the transcript is held back until the seed is in, as it is for a replay
    this.patch({ replaying: true });
    let page: HistoryPageBody;
    // a link to a message asks for the turns back to it; a page that has nothing (the event is not in the log) is the end
    const since = this.options.anchor?.();
    let anchorMissed = false;
    try {
      page = await this.getPage(
        since === undefined ? { limit: config.initialTurns } : { since },
        signal,
      );
      if (since !== undefined) {
        if (page.frames.length === 0)
          page = await this.getPage({ limit: config.initialTurns }, signal);
        anchorMissed = page.start > since && page.frames.length > 0;
      }
    } catch {
      if (signal.aborted) return "gone";
      this.patch({ replaying: false });
      return "replay";
    }
    // the thread's usage starts from what the turns before the page spent, and the page's frames add to it
    this.usageLog = [];
    this.patch({ usage: usageFromCarry(page.carry?.usage) });
    const runs = this.collectRuns(page);
    this.window = new HistoryWindow(metaOf(page), config);
    // the stream follows from where the page ends, which may be past the last frame it holds (events with no frame ride along)
    if (page.end > this.snapshot.lastSeq) this.patch({ lastSeq: page.end });
    this.setHistory({ ...this.viewOf(page, this.window.earlier), anchorMissed });
    if (runs.length > 0) {
      this.seed = runs;
      for (const l of [...this.historyListeners]) l();
      const imported = await this.seedWait(signal);
      // in the runtime: a start after this one goes on from the cursor, and does not seed again
      if (imported) this.opened = true;
      if (signal.aborted) return "gone";
      if (!imported) {
        this.openTheOldWay();
        return "replay";
      }
    }
    this.opened = true;
    this.patch({ replaying: false });
    return "seeded";
  }

  /** Waits until `seeded` or `seedFailed` is told, for a bounded time. */
  private seedWait(signal: AbortSignal): Promise<boolean> {
    return new Promise((resolve) => {
      const timer = setTimeout(() => finish(false), SEED_WAIT_MS);
      const finish = (ok: boolean) => {
        clearTimeout(timer);
        signal.removeEventListener("abort", onAbort);
        this.seedDone = null;
        resolve(ok);
      };
      const onAbort = () => finish(false);
      signal.addEventListener("abort", onAbort, { once: true });
      this.seedDone = finish;
    });
  }

  /** The runs of the newest page, once: the runtime's import is theirs to make, and then `seeded`. */
  takeSeed(): ExternalRun[] | null {
    const runs = this.seed;
    this.seed = null;
    return runs;
  }

  /** The seed is in the runtime: the stream may follow. */
  seeded() {
    this.seedDone?.(true);
  }

  /** The seed could not be made: the thread is opened the old way. */
  seedFailed(reason: unknown) {
    console.warn("Could not make the transcript of the newest turns; replaying the log", reason);
    this.seedDone?.(false);
  }

  /** Forgets the pages and starts the log from its first event, as a thread that was never opened from its history. */
  private openTheOldWay() {
    this.window = null;
    this.seed = null;
    this.usageLog = null;
    this.setHistory(NO_HISTORY);
    this.userSeqs.clear();
    this.runEnds.clear();
    this.teamSeen.clear();
    this.patch({ lastSeq: 0, usage: NO_USAGE, ...NO_CARDS, replaying: false });
  }

  /**
   * The next older page, read and checked but **not held yet**: its runs, for the caller to make their messages and put them in
   * front of the transcript, and `commit`, which takes the page into the account (the window, the usage, the turns before it, the
   * files) once the transcript has them. Nothing the screen shows changes before: the caller may wait minutes for a moment it can
   * import, and an import that fails is asked again for the same page. One read at a time (a second call is the first one's
   * answer). Throws when the page cannot be read or does not join the ones held ([`HistoryGap`], [`ProjectionChanged`]).
   */
  readEarlier(signal?: AbortSignal): Promise<EarlierRead> {
    if (this.older) return this.older;
    const window = this.window;
    if (!window?.earlier) return Promise.resolve({ runs: [], commit: () => {} });
    const read = (async (): Promise<EarlierRead> => {
      const page = await this.getPage(
        { limit: window.nextTurns, before: window.before },
        signal ?? new AbortController().signal,
      );
      window.check(metaOf(page));
      const runs = this.readOlder(page);
      let committed = false;
      return {
        runs,
        commit: () => {
          if (committed) return;
          committed = true;
          window.addOlder(metaOf(page));
          this.prependUsage(page);
          this.setHistory(this.viewOf(page, window.earlier));
        },
      };
    })();
    this.older = read;
    const clear = () => {
      if (this.older === read) this.older = null;
    };
    read.then(clear, clear);
    return read;
  }

  /** The runs of the next older page, with the page already held: for a caller that has no wait to make. */
  async fetchEarlier(signal?: AbortSignal): Promise<ExternalRun[]> {
    const read = await this.readEarlier(signal);
    read.commit();
    return read.runs;
  }

  /** What the page knows of the pages held once `page` is the oldest of them. */
  private viewOf(page: HistoryPageBody, earlier: boolean): HistoryView {
    const source = this.options.source;
    const carried = page.carry?.files;
    const files = Array.isArray(carried) ? (carried as Record<string, unknown>[]) : undefined;
    return {
      enabled: true,
      earlier,
      turnsBefore: page.carry?.turns ?? 0,
      files: files?.length
        ? files.map((f) => (source ? this.sharedFile(f as Record<string, unknown>, source) : f))
        : NO_FILES,
      anchorMissed: false,
    };
  }

  /**
   * An older page's usage events go in front of the ones held, and the state is folded again from the carry of that page:
   * the carry says what the turns before it spent, so the state is the thread's whatever order the pages came in.
   */
  private prependUsage(page: HistoryPageBody) {
    const older = page.frames.flatMap((f) => {
      const e = f.event as Ev;
      return e.type === EventType.CUSTOM && (e.name === USAGE_EVENT || e.name === USAGE_TOTAL_EVENT)
        ? [[e.name, e.value] as const]
        : [];
    });
    this.usageLog = [...older, ...(this.usageLog ?? [])];
    let usage = usageFromCarry(page.carry?.usage);
    for (const [name, value] of this.usageLog) usage = foldUsage(usage, name, value);
    this.patch({ usage });
  }

  /** The runs a page makes, by a reader of its own: this agent's routing state is the newest page's and the stream's. */
  private readOlder(page: HistoryPageBody): ExternalRun[] {
    const reader = new ThreadAgent({ ...this.options, history: () => undefined });
    const runs = reader.collectRuns(page);
    for (const [id, seq] of reader.userSeqs) if (!this.userSeqs.has(id)) this.userSeqs.set(id, seq);
    for (const [id, seq] of reader.runEnds) if (!this.runEnds.has(id)) this.runEnds.set(id, seq);
    this.takeOlderCards(reader.snapshot);
    return runs;
  }

  /**
   * The cards an older page said, for the sessions and starts the newer pages never said: what the newer ones said is newer.
   */
  private takeOlderCards(older: ThreadSnapshot) {
    const sessions = new Map(this.snapshot.sessions);
    for (const [id, card] of older.sessions) if (!sessions.has(id)) sessions.set(id, card);
    const sessionStarts = new Map(this.snapshot.sessionStarts);
    for (const [id, card] of older.sessionStarts)
      if (!sessionStarts.has(id)) sessionStarts.set(id, card);
    if (sessions.size !== this.snapshot.sessions.size) this.patch({ sessions });
    // a team's card: the newer page's state with the older page's start of the countdown
    const handoffs = new Map(this.snapshot.handoffs);
    for (const [id, card] of older.handoffs) {
      const newer = handoffs.get(id);
      if (!newer) handoffs.set(id, card);
      else if (card.proposedAt && newer.proposedAt !== card.proposedAt)
        handoffs.set(id, { ...newer, proposedAt: card.proposedAt });
    }
    const checkpoints = new Map(this.snapshot.checkpoints);
    for (const [id, card] of older.checkpoints) if (!checkpoints.has(id)) checkpoints.set(id, card);
    if (
      handoffs.size !== this.snapshot.handoffs.size ||
      [...handoffs].some(([id, c]) => c !== this.snapshot.handoffs.get(id))
    )
      this.patch({ handoffs });
    if (checkpoints.size !== this.snapshot.checkpoints.size) this.patch({ checkpoints });
    if (!this.snapshot.team && older.team) this.patch({ team: older.team });
    if (sessionStarts.size !== this.snapshot.sessionStarts.size) this.patch({ sessionStarts });
  }

  /** Routes a page's frames as the stream's, and returns the runs they make instead of offering them to the runtime. */
  private collectRuns(page: HistoryPageBody): ExternalRun[] {
    const runs: ExternalRun[] = [];
    this.collect = runs;
    try {
      for (const frame of page.frames) {
        this.acceptFrame(frame.event as Ev, frame.id === undefined ? undefined : String(frame.id));
      }
    } finally {
      this.collect = null;
      // a page ends at a settled point, so nothing is left half read
      this.pending = { events: [] };
    }
    return runs;
  }

  /**
   * One page of history, from the owner's route or the link's. Throws an `Error` for any answer that is not a page.
   */
  private async getPage(
    ask: { limit?: number; before?: number; since?: number },
    signal: AbortSignal,
  ): Promise<HistoryPageBody> {
    const query = {
      ...(ask.limit !== undefined ? { limit: ask.limit } : {}),
      ...(ask.before !== undefined ? { before: ask.before } : {}),
      ...(ask.since !== undefined ? { since: ask.since } : {}),
    };
    const source = this.options.source;
    const { data, error } = !source
      ? await this.rpc.calls.getThreadHistory({ threadId: this.threadId, ...query }, { signal })
      : source.audience === "public"
        ? await this.publicRpc.calls.getPublicSharedThreadHistory(
            { token: source.token, ...query },
            { signal },
          )
        : await this.rpc.calls.getSharedThreadHistory(
            { token: source.token, ...query },
            { signal },
          );
    if (!data) throw new Error(problemMessage(error));
    return data;
  }

  /**
   * Nothing is handed to the runtime until the returned function is called. For the moment an import takes (the runs that
   * arrive meanwhile wait): the caller has checked `idleForImport`. Idempotent.
   */
  pauseRuns(): () => void {
    this.runsPaused++;
    let released = false;
    return () => {
      if (released) return;
      released = true;
      if (--this.runsPaused > 0) return;
      for (const resume of this.resumers.splice(0)) resume();
      const next = this.queue[0];
      if (next && this.waiter) {
        this.queue.shift();
        this.waiter(next);
      }
    };
  }

  /**
   * Whether the transcript may be replaced now: no run is open, none is on its way to the runtime, nothing is being sent and no
   * action on a surface is staged. An import that came in the middle would lose the message of the open run, a staged click and
   * the reply it waits for (measured, ADR 0059).
   */
  idleForImport(): boolean {
    return (
      this.snapshot.openRun === null &&
      !this.snapshot.replaying &&
      this.queue.length === 0 &&
      this.claims.size === 0 &&
      this.posting === undefined &&
      this.sends.size === 0 &&
      this.stagedAction === undefined &&
      this.adopted === null
    );
  }

  // ---- runs -----------------------------------------------------------------------------------

  run(input: RunAgentInput): Observable<BaseEvent> {
    const adopted = this.adopted;
    this.adopted = null;
    if (adopted) return adopted.frames.asObservable();
    const action = this.takeAction(input);
    return new Observable<BaseEvent>((subscriber) => {
      const sink = new ReplaySubject<BaseEvent>();
      const abort = new AbortController();
      this.claims.set(input.runId, sink);
      this.posting = abort;
      this.options.onSending?.();
      this.sendError = null;
      let inner: Subscription | undefined;
      let accepted = false;
      this.post(input, action, undefined, abort.signal).then(
        (started) => {
          accepted = true;
          if (this.posting === abort) this.posting = undefined;
          // The run's events come by the connect stream, which a finished thread had paused
          // (nothing more to read): a thread never locks (ADR 0020), so a send on it starts a run
          // and the stream must follow. The run is open from here, unless the connect stream
          // already delivered it whole.
          if (this.claims.has(input.runId) && this.snapshot.openRun === null) {
            this.patch({ openRun: input.runId });
          }
          this.options.onAccepted?.({ threadId: this.threadId, runId: input.runId });
          subscriber.next(started);
          inner = sink.subscribe(subscriber);
        },
        (e: unknown) => {
          this.claims.delete(input.runId);
          if (abort.signal.aborted) return subscriber.complete();
          const error =
            e instanceof SendError ? e : new SendError(problemMessage(e), undefined, !!action);
          this.sendError = error;
          subscriber.error(error);
          // after the runtime has taken the failure (it removes the failed message in `onError`):
          // an observer that re-renders now must not see the transcript half way
          this.patch({ sendFailures: this.snapshot.sendFailures + 1 });
        },
      );
      return () => {
        inner?.unsubscribe();
        abort.abort();
        if (!accepted) this.claims.delete(input.runId);
      };
    });
  }

  /** The error of the last refused send, once: the runtime reports it through `onError`. */
  takeSendError(): SendError | null {
    const e = this.sendError;
    this.sendError = null;
    return e;
  }

  /**
   * The user's action on an A2UI surface that this run carries, once: the runtime's own
   * (`forwardedProps.a2uiAction.userAction`) or the one the app staged. It rides exactly one run.
   */
  private takeAction(input: RunAgentInput): Record<string, unknown> | undefined {
    const props = input.forwardedProps;
    const envelope = isRecord(props) ? props.a2uiAction : undefined;
    const fromRuntime =
      isRecord(envelope) && isRecord(envelope.userAction) ? envelope.userAction : undefined;
    const action = fromRuntime ?? this.stagedAction;
    this.stagedAction = undefined;
    return action;
  }

  /**
   * The next `run()` carries this action instead of a message or a `resume`. The runtime refuses
   * `sendA2uiAction` while an interrupt is open, so the app answers the interrupt through the
   * runtime (which starts the run) and stages the action here; the interrupt is answered by the
   * action on the server side (docs/api/agui/a2ui/actions.md). `clearStagedAction` is for when the
   * run never started.
   */
  stageA2uiAction(action: Record<string, unknown>) {
    this.stagedAction = action;
  }

  clearStagedAction() {
    this.stagedAction = undefined;
  }

  /**
   * Sends a message while a run is open (ADR 0036, docs/api/agui/run/send-while-working.md):
   * `steer` (Send) or `interrupt` (Stop and send), as `forwardedProps["vymalo.send"]`. It resolves
   * once the orchestrator has accepted the message (`RUN_STARTED` of the run it opens) and rejects
   * with a `SendError` when it did not (nothing of it reached the log).
   *
   * The runtime is **not** involved, on purpose. Its own `append` while a run is open supersedes
   * that run (`abortActiveRun`), which ends the run's message as `incomplete: cancelled` and
   * detaches from it: the turn would read "Stopped" while the agent goes on (it does, for a
   * steer), and a refused send would leave the rest of the run unseen. Here the run is left to
   * end the way the log ends it (`SUBAGENT_FINISHED{suspended}`, `RUN_FINISHED{success}`, which the
   * orchestrator writes at the message), and the message comes back by the connect stream like a
   * message from another tab: an `ExternalRun` that `live-runs.ts` appends to the transcript, once
   * the run before it has ended, with its `delivery` in the message's metadata.
   */
  async sendWhileWorking(text: string, how: SendMode): Promise<void> {
    this.options.onSending?.();
    const input: RunAgentInput = {
      threadId: this.threadId,
      runId: uuidv7(),
      // the id here is a placeholder: `post` sends the draft's, which is what a steer sent again reuses
      // (ADR 0082, C4), and no transcript message of this page carries this one
      messages: [{ id: uuidv7(), role: "user", content: text }],
      state: {},
      tools: [],
      context: [],
      forwardedProps: {},
    };
    const abort = new AbortController();
    this.sends.add(abort);
    try {
      await this.post(input, undefined, how, abort.signal);
    } catch (e) {
      throw e instanceof SendError ? e : new SendError(problemMessage(e));
    } finally {
      this.sends.delete(abort);
    }
  }

  /**
   * `{"vymalo.uiCatalog": …}` when this run should tell the thread about this build's catalog:
   * the thread has none (a new thread, or one nobody told yet), or ours is newer (ADR 0023,
   * docs/api/agui/props.md). An older build sends nothing, so it cannot move a thread back.
   * The orchestrator records a digest once, so a run that sends it needlessly costs bytes only.
   */
  private catalogProps(): Record<string, unknown> {
    const own = this.options.catalog ?? OWN_CATALOG;
    return shouldSendCatalog(own, this.snapshot.uiCatalog) ? { [UI_CATALOG_PROP]: own } : {};
  }

  private async post(
    input: RunAgentInput,
    action: Record<string, unknown> | undefined,
    send: SendMode | undefined,
    signal: AbortSignal,
  ): Promise<BaseEvent> {
    const { agentId, release, tools, team, temporary, tier, networkTier, model, effort } =
      this.options.target();
    if (!agentId) throw new SendError("Choose an agent first.", undefined, !!action);
    const resume = input.resume?.length ? input.resume : undefined;
    // The orchestrator owns the history: it wants the one new user message, or the `resume`
    // answering an interrupt, and refuses both together (docs/api/agui/props.md). An action
    // comes with neither.
    const last = input.messages.at(-1);
    const message = !action && !resume && last?.role === "user" ? last : undefined;
    // The id the message goes out under is the draft's, not the one the runtime minted for the message it
    // draws (ADR 0082, C4): minted once for the words in the box, kept while they are unchanged, and
    // minted again when the person edits them. A refused send, a steer sent twice and a POST the network
    // lost before the run started therefore all carry one id, which is what the log keys idempotency on.
    // `sentAs` keeps the runtime's id pointing at it, so the page still finds the message it sent; the
    // sinks below (the mentions, the tier badge) stay keyed by the id the transcript holds.
    const text = message && typeof message.content === "string" ? message.content : undefined;
    const draftId = text === undefined ? undefined : this.draftIds.of(text);
    if (message && draftId !== undefined && message.id !== draftId) {
      this.sentAs.set(message.id, draftId);
    }
    const messages = message ? [{ ...message, ...(draftId ? { id: draftId } : {}) }] : [];
    // the agents the message mentions (ADR 0026): asked for the text that goes out, for this message only
    const mentions =
      message && typeof message.content === "string"
        ? (this.options.mentions?.take(message.content, message.id) ?? [])
        : [];
    // the access tier the person picked (ADR 0061) and the model and effort they picked (ADR 0086)
    // ride with the message and with nothing else: an action, a cancel or an answer to an interrupt
    // has no message to carry them
    const sentTier = message && tier ? tier : undefined;
    if (message && sentTier) this.options.tiers?.remember(message.id, sentTier);
    // the network tier they picked (ADR 0062) rides the same way
    const sentNetwork = message && networkTier ? networkTier : undefined;
    if (message && sentNetwork) this.options.networkTiers?.remember(message.id, sentNetwork);
    const sentPick = message ? pickProps({ model, effort }) : {};
    // the language of the page the person reads (ADR 0085, locale/v1) rides with the message too,
    // read when the run goes out: an action, a cancel or an answer to an interrupt carries none
    const sentLocale = message ? localeProps(interfaceTag()) : {};
    const refused = () => {
      if (message) {
        this.options.mentions?.refused(message.id);
        this.options.tiers?.forget(message.id);
        this.options.networkTiers?.forget(message.id);
      }
    };
    try {
      const frames = this.rpc.frames(
        "runAgent",
        {
          agentId,
          body: {
            threadId: this.threadId,
            runId: input.runId,
            messages,
            state: {},
            tools: [],
            context: [],
            forwardedProps: {
              ...(action
                ? { a2uiAction: { userAction: action } }
                : release
                  ? { [RELEASE_CHANNELS_URI]: { release } }
                  : {}),
              // the servers of a new chat ride the run that creates it; an action carries nothing else
              ...(tools?.length && !action ? { [TOOLS_PROP]: [...tools] } : {}),
              // a temporary chat is made so by the run that creates it (docs/api/temporary-chat-v1.md); no member otherwise
              ...(temporary && !action ? { [TEMPORARY_PROP]: true } : {}),
              // the preset of a new chat (ADR 0074); the orchestrator forms the team in the commit of the first message
              ...(team && !action ? { [TEAM_PROP]: team } : {}),
              // how a message sent while a run is open is delivered (ADR 0036); no member otherwise
              ...(send ? { [SEND_PROP]: send } : {}),
              // who the message mentions (ADR 0026), in UTF-16 code units of its text; no member when nobody
              ...(mentions.length > 0 ? { [MENTIONS_PROP]: mentions } : {}),
              // how much the agent may do on its own for this message (ADR 0061); no member when the person picked none
              ...(sentTier ? { [TIER_PROP]: sentTier } : {}),
              // how much network what it runs may reach for this message (ADR 0062); no member when the person picked none
              ...(sentNetwork ? { [NETWORK_PROP]: sentNetwork } : {}),
              // the model and the effort of this message (ADR 0086); no member for an axis left alone
              ...sentPick,
              // the language of the page this message was written on (ADR 0085); no member when the page names no tag
              ...sentLocale,
              ...this.catalogProps(),
            },
            ...(resume && !action ? { resume } : {}),
          } as JsonValue,
        },
        { signal },
      );
      // The run's answer is read until `RUN_STARTED` and then let go of: the events of the run are the connect stream's. A
      // refusal (a conflict, a closed session, a refused message) is the stream's one item, an error, thrown at the first read.
      try {
        for await (const frame of frames) {
          const event = frame.kind === "event" ? frame.event : undefined;
          if (!isRecord(event)) continue;
          if (event.type === EventType.RUN_STARTED) {
            this.options.mentions?.accepted();
            // the words are the log's now: typed again, they are a new message and not a resend (ADR 0082, C4)
            if (text !== undefined) this.draftIds.accepted(text);
            return event as Ev;
          }
          if (event.type === EventType.RUN_ERROR) {
            throw new SendError(
              str(event.message) ?? "The run failed to start.",
              undefined,
              !!action,
            );
          }
        }
      } catch (e) {
        if (e instanceof RpcRefusal) {
          const { detail, status, code, question } = e.problem;
          throw new SendError(detail, status, !!action, code, question);
        }
        throw e;
      }
      throw new SendError("The stream ended before the run started.", undefined, !!action);
    } catch (e) {
      refused();
      throw e;
    }
  }

  /** Truncation, never cancellation: the run goes on (AG-UI lifecycle; see the class comment). */
  override abortRun() {
    this.posting?.abort();
  }

  /** `cancelThread`; the outcome arrives as `RUN_FINISHED{cancelled}`. */
  async cancel(): Promise<void> {
    const { error, response } = await this.rpc.calls.cancelThread({ threadId: this.threadId });
    if (!response.ok) throw new SendError(problemMessage(error), response.status);
  }
}
