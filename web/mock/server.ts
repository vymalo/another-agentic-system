/**
 * A small stateful mock of the orchestrator for `pnpm dev:mock` and the e2e tests. It serves the chat API as CrateStack RPC
 * (ADR 0125): `POST /rpc/procedure.<name>` and `POST /public/rpc/procedure.<name>`, in JSON or CBOR, the `@stream`
 * procedures as a sequence of `AguiFrame` items. The handlers below are the routes the API had before (agents, threads, rename,
 * cancel, the AG-UI run and connect, capabilities), kept as they were and reached only through the forwarder of
 * `rpc-front.ts`, which reads the orchestrator's own route table (`rpc-routes.ts`); a route asked for as it was is a 404.
 *
 * It is typed from the generated contract types and checked against the schemas of the orchestrator by
 * server.contract.test.ts; the AG-UI frames are the orchestrator's (mock/projection.ts, checked
 * against the goldens of docs/api/examples/agui by golden.test.ts). Authentication is not enforced
 * (oauth2-proxy's job in production), but who a session is, is: `GET /api/me`, and the 403s and 404s
 * its permissions give (ADR 0033), switched per session by `POST /__mock/config?me=` (fixtures.ts
 * `PROFILES`). The first word of the first message picks a scripted agent
 * behaviour: see scripts.ts and web/README.md.
 */
import { createHash, randomUUID } from "node:crypto";
import http from "node:http";
import { pathToFileURL } from "node:url";
import { catalogDigest } from "../src/features/chat/lib/a2ui/catalog/digest";
import { isInterfaceTag } from "../src/features/locale/lib/locale";
import { DEFAULT_LANGUAGES } from "../src/lib/language";
import { uuidv7 } from "../src/lib/uuid";
import {
  type AccountConfig,
  erased as accountErased,
  configure as configureAccount,
  newAccount,
  nothingLeft as nothingLeftOfAccount,
  refuse as refuseAccountErase,
} from "./account";
import {
  type ApiKeys,
  configure as configureApiKeys,
  createApiKey,
  listMyApiKeys,
  newApiKeys,
  revokeApiKey,
} from "./apikeys";
import { decide as decideCheckpoint, parseAnswer as parseCheckpointAnswer } from "./checkpoints";
import { COMMANDS_URI, readCommands } from "./commands";
import { conformArgs } from "./cstack-schema";
import {
  configure as configureDevices,
  type Devices,
  deleteDevice,
  getNotification,
  getNotificationSettings,
  getThreadNotifications,
  listMyDevices,
  newDevices,
  notificationsConfig,
  putNotificationSettings,
  putThreadNotifications,
  registerDevice,
  sendTestPush,
} from "./devices";
import { FILES, fileHeaders, foldArtifacts, keepUpload, MAX_UPLOAD_BYTES, UPLOADED } from "./files";
import {
  AGENTS,
  DEV_USER,
  isProfileName,
  MENTIONS_AGENTS,
  MENTIONS_URI,
  PROFILES,
  type ProfileName,
  REGISTRY_UNREACHABLE,
  STEER_AGENTS,
  STEER_URI,
  THREAD_TOOLS_AGENTS,
  THREAD_TOOLS_URI,
  TOOL_SERVERS,
} from "./fixtures";
import { decide as decideHandoff, parseAnswer as parseHandoffAnswer } from "./handoffs";
import {
  DEFAULT_LIMITS,
  type HistoryLimits,
  PROJECTION_VERSION,
  readPage,
  type Window,
} from "./history";
import { MAX_IMPORT_BYTES, readExport } from "./imports";
import { type BrowserAuthOptions, createIssuer } from "./issuer";
import {
  completeGithubLink,
  configure as configureLinks,
  deleteGithubLink,
  type Links,
  listMyLinks,
  newLinks,
  startGithubLink,
} from "./links";
import { LiveOverlay, type LivePiece } from "./live";
import {
  configureMemory,
  createMyMemory,
  deleteMyMemory,
  editMyMemory,
  getMyMemorySettings,
  listMyMemories,
  type MemoryShelf,
  newMemoryShelf,
  putMyMemorySettings,
  startsWithMemory,
  wantedThreadMemory,
} from "./memory-notes";
import { checkAgainstText, checkAgents, type MentionRef, readMentions } from "./mentions";
import {
  answerFor,
  breakdownFor,
  type MyUsage,
  type MyUsageBreakdown,
  parseAnswers,
  parseBreakdowns,
  readBreakdownQuery,
  readQuery,
} from "./my-usage";
import {
  type CardNetworkTiers,
  NETWORK_PROP,
  NETWORK_TIER_URI,
  NETWORK_TIERS,
  type NetworkTier,
  readOffer as readNetworkOffer,
  readNetworkProp,
  resolveNetworkTier,
} from "./network-tier";
import {
  configurePlatform,
  handlePlatform,
  newPlatformState,
  type PlatformState,
} from "./platform";
import {
  type Audience,
  type CatalogRef,
  catalogRefOf,
  type Frame,
  type GateInfo,
  Projector,
  surfacesOf,
  trustedCardsOf,
} from "./projection";
import {
  addShared,
  handlePrompts,
  MAX_PROMPTS,
  newShelf,
  MAX_BODY_BYTES as PROMPT_MAX_BODY_BYTES,
  MAX_RENDERED_BYTES as PROMPT_MAX_RENDERED_BYTES,
  MAX_VARIABLES as PROMPT_MAX_VARIABLES,
  type Shelf,
} from "./prompts";
import { type Answers, answerWords, checkAnswer, pendingSet, type Refusal } from "./questions";
import {
  CBOR_SEQ_TYPE,
  decodeBody,
  encodeValue,
  errorItem,
  fileFrames,
  forwardedRequest,
  isOldApiPath,
  PROFILE_HEADER,
  procedureOfPath,
  RPC_HEADER,
  rpcError,
  SseFrames,
  wantsSequence,
  wireOf,
} from "./rpc-front";
import { routeOf } from "./rpc-routes";
import {
  addSchedule,
  fireSchedule,
  handleSchedules,
  newShelf as newScheduleShelf,
  type Shelf as ScheduleShelf,
} from "./schedules";
import type { components } from "./schema-types";
import { cancelSteps, longThreadTurn, nextMessageId, type Step, scriptFor } from "./scripts";
import {
  type LogEvent,
  MAX_QUERY_LENGTH,
  MAX_TERMS,
  readRequest,
  type Searchable,
  searchableMessages,
  searchThreads,
} from "./search";
import {
  CHILD_SESSIONS_URI,
  createSessions,
  newSessionsConfig,
  type SessionsConfig,
} from "./sessions";
import { teamOf } from "./team-start";
import {
  addTeam,
  handleTeams,
  newShelf as newTeamShelf,
  TEAMS_CONFIG,
  type Shelf as TeamShelf,
} from "./teams";
import {
  type CardTiers,
  readOffer,
  readTierProp,
  resolveTier,
  TIER_PROP,
  TIER_URI,
  TIERS,
  type Tier,
} from "./tier";
import {
  approvalRedirect,
  authorizeUserToolServer,
  CALLBACK_PATH,
  configure as configureUserTools,
  createUserToolServer,
  deleteUserToolServer,
  finishAuthorization,
  listUserToolServers,
  newUserTools,
  notReady,
  ownToolServers,
  type Reply,
  type UserTools,
  updateUserToolServer,
} from "./user-tools";

type Thread = components["schemas"]["Thread"];
type Event = components["schemas"]["Event"];
type Actor = components["schemas"]["Actor"];
type Agent = components["schemas"]["Agent"];
type Me = components["schemas"]["Me"];
type ToolServer = components["schemas"]["ToolServer"];
type ThreadState = components["schemas"]["ThreadState"];
type Sharing = NonNullable<Me["sharing"]>;
type ShareLevel = "private" | "internal" | "public";
type ShareLink = components["schemas"]["ThreadShareLink"];
type SharedThread = components["schemas"]["SharedThread"];

/** One thread's share (ADR 0040): what it is stored as, the link's token, and when it was last set. */
type Share = { visibility: "internal" | "public"; token: string; sharedAt: string };
/** What a reader of a link is: signed in (`internal`) or anybody (`public`). */
type Reader = "internal" | "public";
const SHARE_TOKEN = /^[A-Za-z0-9_-]{43}$/;
const THREAD_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const RANK: Record<Sharing | ShareLevel, number> = {
  disabled: 0,
  private: 0,
  internal: 1,
  public: 2,
};

/** A run is open while the thread is queued, working or being verified. */
const isActiveState = (s: ThreadState): boolean =>
  s === "queued" || s === "working" || s === "verifying";

const RELEASE_CHANNELS_URI = "https://agents.vymalo.com/a2a/extensions/release-channels/v1";
const TOOLS_PROP = "vymalo.tools";
/** `forwardedProps["vymalo.temporary"]` (docs/api/temporary-chat-v1.md): a boolean; `true` on the creating run makes a temporary chat. */
const TEMPORARY_PROP = "vymalo.temporary";
const MENTIONS_PROP = "vymalo.mentions";
/** `ToolServer.id`, and the pattern of a thread's `tools` and of a request's `servers`. */
const SERVER_ID = /^[a-z0-9][a-z0-9-]{0,30}$/;
/** At most this many distinct servers on a thread. */
const MAX_SERVERS = 16;
const UI_CATALOG_PROP = "vymalo.uiCatalog";
const OWN_CATALOG_ID = "https://agents.vymalo.com/a2ui/catalogs/chat";
const MAX_CATALOG_BYTES = 64 * 1024;
const MAX_CATALOG_COMPONENTS = 64;
class BadCatalog extends Error {
  constructor(
    readonly status: 400 | 413,
    message: string,
  ) {
    super(message);
  }
}

/**
 * What a Choices answer says, for the scripted agent's echo: ` db=pg auth=none deploy=k8s,compose`
 * (the chosen values, `other:<text>` and `text:<text>`, in question order), then ` note:<text>` when
 * the form's free box was used; nothing for any other action.
 */
function chosen(context: Record<string, unknown>): string {
  const answers = context.answers;
  if (!Array.isArray(answers)) return "";
  const lines = answers
    .filter(isRecord)
    .map((a) => {
      const values = Array.isArray(a.values) ? a.values.map(String) : [];
      const other = typeof a.other === "string" ? [`other:${a.other}`] : [];
      const typed = typeof a.text === "string" ? [`text:${a.text}`] : [];
      return ` ${String(a.id)}=${[...values, ...other, ...typed].join(",")}`;
    })
    .join("");
  return typeof context.note === "string" ? `${lines} note:${context.note}` : lines;
}

/** A catalog as the screen sent it: what a `ui_catalog` event holds. */
type CatalogSent = CatalogRef & { catalog: Record<string, unknown> };

/**
 * `forwardedProps["vymalo.uiCatalog"]` (docs/api/agui/props.md), checked as the orchestrator
 * checks it, less the JSON Schema compilation: the shape, the id, the version, the size and the
 * keys, and the digest recomputed. Returns what the thread records (the event's data), or
 * undefined when the run carries none.
 */
async function readCatalog(props: unknown): Promise<CatalogSent | undefined> {
  if (!isRecord(props) || !(UI_CATALOG_PROP in props)) return undefined;
  const v = props[UI_CATALOG_PROP];
  if (!isRecord(v)) throw new BadCatalog(400, "vymalo.uiCatalog must be an object");
  const { catalogId, version, digest, catalog } = v;
  if (
    typeof catalogId !== "string" ||
    !/^https:\/\/\S+$/.test(catalogId) ||
    catalogId.length > 256
  ) {
    throw new BadCatalog(400, "vymalo.uiCatalog.catalogId must be an absolute https URL");
  }
  if (!Number.isInteger(version) || (version as number) < 1 || (version as number) > 1_000_000) {
    throw new BadCatalog(400, "vymalo.uiCatalog.version must be 1 to 1000000");
  }
  if (typeof digest !== "string" || !/^sha256:[0-9a-f]{64}$/.test(digest)) {
    throw new BadCatalog(400, "vymalo.uiCatalog.digest must be sha256: and 64 hex digits");
  }
  if (!isRecord(catalog) || catalog.catalogId !== catalogId || !isRecord(catalog.components)) {
    throw new BadCatalog(400, "vymalo.uiCatalog.catalog must be a catalog of the same catalogId");
  }
  // the orchestrator's `UiCatalogData`: A2UI 1.0 only, and a catalog without this is read as a v0.9 one (ADR 0075)
  if (catalog.protocolVersion !== "1.0") {
    throw new BadCatalog(
      400,
      'vymalo.uiCatalog.catalog.protocolVersion must be "1.0" (ui-catalog/v2)',
    );
  }
  if (Buffer.byteLength(JSON.stringify(catalog)) > MAX_CATALOG_BYTES) {
    throw new BadCatalog(413, "vymalo.uiCatalog.catalog is over 64 KiB");
  }
  const names = Object.keys(catalog.components);
  if (
    names.length > MAX_CATALOG_COMPONENTS ||
    !names.every((n) => /^[A-Z][A-Za-z0-9]{0,63}$/.test(n))
  ) {
    throw new BadCatalog(400, "vymalo.uiCatalog.catalog has too many components, or a bad name");
  }
  let actual: string;
  try {
    actual = await catalogDigest(catalog);
  } catch {
    throw new BadCatalog(400, "vymalo.uiCatalog.catalog cannot be canonicalised");
  }
  if (actual !== digest)
    throw new BadCatalog(400, "vymalo.uiCatalog.digest does not match the catalog");
  return { catalogId, version: version as number, digest, catalog };
}
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

type Run = {
  timer: NodeJS.Timeout | undefined;
  pending: Step[];
  resume: ((answer: string, context?: Record<string, unknown>) => Step[]) | undefined;
  /** Set while the run waits at a `{ pause: "release" }` step: goes on with the steps after it. */
  release?: () => void;
  /**
   * Messages sent while the job runs (`vymalo.send: "steer"`, ADR 0036) to an agent that does not
   * list `steer/v1` (`steerable` unset) reach it after its turn: the first of them starts the
   * thread's next job when this one is done.
   */
  held?: string[];
  /** The agent lists `steer/v1`: a steer is read by the running task, in the same job. */
  steerable?: boolean;
};

/** One open response that gets the frames of a thread as its log grows. */
type Viewer = {
  res: http.ServerResponse;
  projector: Projector;
  /** The live text of this connection (docs/api/agui/words/live-text.md), beside the projection. */
  overlay: LiveOverlay;
  audience: Audience;
  /** When the response ends: `first-close` at the first run close (a run response), `after-replay` when the replay is over and no run is open (`?mode=run`), else never. */
  end: "first-close" | "after-replay" | "never";
  keepalive: NodeJS.Timeout;
  /** When the stream ends on its own terms (ADR 0082): only a followed stream has one. */
  lifetime?: NodeJS.Timeout;
  /** Test hook: frames left before the connection is cut. */
  cutAfter: number | undefined;
  /** A reader of a share link (ADR 0040): the reader projection, and whether the link still serves them. */
  reader?: { kind: Reader; valid: () => boolean };
};

export type MockOptions = {
  stepMs?: number;
  keepaliveMs?: number;
  /**
   * How long a followed stream stays open before it ends on its own terms (ADR 0082): the orchestrator's
   * `sse_lifetime`, 60 s by default, shorter in tests. A run's response is not affected: it ends at its
   * terminal event.
   */
  lifetimeMs?: number;
  /** How often the text so far of a reply being written is said again from its start (default 1000). */
  refreshMs?: number;
  /**
   * Browser mode (ADR 0054): the mock is also the issuer, `GET /api/public/auth` names it, and every
   * route of the API wants a DPoP-bound token with a proof it checks (mock/issuer.ts). Without it the
   * mock is the edge deployment: the cookie, `/oauth2/*`, and a 404 for `/api/public/auth`.
   */
  browserAuth?: BrowserAuthOptions;
  /**
   * The origins whose pages may call the API from elsewhere, answered as the orchestrator's `server.cors` answers them
   * (`orchestrator/crates/api/src/cors.rs`): for running the desktop app against this mock (`MOCK_CORS_ORIGINS`).
   */
  corsOrigins?: string[];
};

/** A run response ends with `RUN_FINISHED` or `RUN_ERROR`. */
const isTerminalEvent = (event: { type?: unknown }) =>
  event.type === "RUN_FINISHED" || event.type === "RUN_ERROR";

/**
 * One event as a reader of a share link may have it (ADR 0040, the reader projection of the
 * orchestrator): a person's messages are by "the owner", never an e-mail address; the events a reader
 * may not see are not dropped but replaced by an inert one with the same `seq`, so the numbering holds
 * (the projection says nothing for it); and a public reader has no step input, output or detail, and
 * no file (the deployment's `sharing.public.stepIo` and `files` are off, their default): an artifact
 * that is only a file is not there at all, one that says more (a link, a text) is without the file.
 */
export function readerEvent(e: Event, reader: Reader): Event {
  // (and the helper sessions of the thread, ADR 0072: the child threads are the owner's alone)
  if (
    [
      "thread_forked",
      "ui_catalog",
      "thread_shared",
      "thread_unshared",
      "child_session_opened",
      "child_session_reported",
      "child_session_closed",
      "child_session_start_asked",
      "child_session_start_ended",
      "child_session_close_asked",
      "child_session_state",
    ].includes(e.kind)
  ) {
    return {
      ...e,
      kind: "thread_unshared",
      actor: { type: "system", name: "orchestrator" },
      data: {},
    };
  }
  const actor = e.actor.type === "user" ? { ...e.actor, name: "the owner" } : e.actor;
  let data = e.data;
  if (reader === "public" && e.kind === "agent_step") {
    const { input: _i, output: _o, detail: _d, ...rest } = data;
    data = rest;
  }
  if (reader === "public" && e.kind === "artifact" && data.file !== undefined) {
    // what it says besides the file (a link, a text), else it is not there at all
    if (data.uri === undefined && data.text === undefined) {
      return {
        ...e,
        kind: "thread_unshared",
        actor: { type: "system", name: "orchestrator" },
        data: {},
      };
    }
    const { file: _f, ...rest } = data;
    data = rest;
  }
  return { ...e, actor, data };
}

export function createMockServer(options: MockOptions = {}): http.Server {
  const stepMs = options.stepMs ?? 400;
  const keepaliveMs = options.keepaliveMs ?? 15_000;
  const lifetimeMs = options.lifetimeMs ?? 60_000;
  const refreshMs = options.refreshMs ?? 1000;
  const issuer = options.browserAuth ? createIssuer(options.browserAuth) : undefined;
  /** Who the verified token of a request is (browser mode): the profile the issuer approved. */
  const tokenProfiles = new WeakMap<http.IncomingMessage, ProfileName>();

  const threads = new Map<string, Thread>();
  /** The share of each thread that has one (ADR 0040); a thread that is not here is private. */
  const shares = new Map<string, Share>();
  const events = new Map<string, Event[]>();
  const viewers = new Map<string, Set<Viewer>>();
  const runs = new Map<string, Run>();
  /** The gate each verified thread's job runs under (from its script); absent: none. */
  const gates = new Map<string, GateInfo>();
  /**
   * How each fork was made (ADR 0029): the parent, the cut (the last event copied) and, for an
   * edit, the `seq` of the message that replaces the parent's. The edits of one message are the
   * versions `listBranches` says.
   */
  type Link = { parent: string; cut: number; kind: "fork" | "edit"; replacing?: number };
  const links = new Map<string, Link>();
  /**
   * How each thread sits in its owner's list (ADR 0042), which no event records. The server owns the
   * order: `rank` (lower is higher in the list; a new thread, a pin and an unpin take one below every
   * rank so far, a place between two neighbours), the pin, when it was archived (a tick, so that the
   * newest archive is first) and the thread it is nested under, one level deep.
   */
  type Rail = {
    /** When it was made, in the order threads were made: what "newest first" means. */
    born: number;
    rank: number;
    pinned: boolean;
    archivedAt?: number;
    parent?: string;
  };
  const rail = new Map<string, Rail>();
  let lowestRank = 0;
  let archiveTick = 0;
  let born = 0;
  /**
   * The reply each thread's agent is writing right now (live text): what the relay says again from
   * the start every `refreshMs`, so a viewer that connects mid-stream, or lost a piece, has the text
   * so far within a second (ADR 0027). Gone when the log says the reply, when the stream is given
   * up, and with the run.
   */
  const writing = new Map<
    string,
    { messageId: string; agent: string; text: string; kind?: "reasoning" }
  >();
  let cutNextConnectAfter: number | undefined;
  /**
   * The platform's agent registry (ADR 0022), as a test sets it: the agents it lists (after the
   * configured ones, `source: "registry"`) and whether it can be read. A registry that cannot be
   * read lists none of its agents, and a run on one of them is a 503, never a 404.
   *
   * The state is kept per session, so that e2e tests running in parallel against one mock do not
   * see each other's registry: a browser says which in the cookie `mock-registry`, a test hook in
   * `?session=`. No session is the `default` one. The `ui` configuration (`GET /api/config`) is kept
   * the same way, so that a test can switch descriptions off for its own browser. So is who the
   * session is (`me`, a profile of fixtures.ts): the default is a person with every permission over
   * their own threads, which is what a session was before roles.
   */
  type Registry = {
    agents: Agent[];
    down: boolean;
    showDescriptions: boolean;
    /**
     * `ui.languages` (ADR 0085): the interface languages the deployment offers, in its order. The four unless a test
     * says otherwise (`POST /__mock/config?languages=en-GB,fr-FR`).
     */
    languages: string[];
    /**
     * `ui.history` (ADR 0059): the capability to read a thread in pages, and what the web asks for. Null: the
     * orchestrator does not serve the route, as an older one does not, and `GET /api/config` leaves the key out.
     * `maxPageBytes` is `server.history.maxPageBytes`, which is not in the configuration the web reads.
     */
    history: {
      initialTurns: number;
      pageTurns: number;
      maxTurns: number;
      maxPageBytes: number;
      windowed: boolean;
    } | null;
    me: ProfileName;
    /**
     * Who the session is, by name, over the profile's (`POST /__mock/config?user=`): a person of its own with the
     * profile's roles, so that a test has a list no other test writes to. Absent: the profile's own person.
     */
    user?: string;
    /**
     * The cap of the person's roles on the access tier as a test sets it (`POST /__mock/config?maxTier=`, ADR 0061):
     * a tier, `null` for none, `undefined` for the profile's own.
     */
    maxTier?: Tier | null;
    /**
     * What each agent's card says under `access-tier/v1` (ADR 0061), by agent id, as a test sets it
     * (`POST /__mock/tiers`): the raw params, or `"unreadable"` for a card that cannot be read when a
     * message is sent. An agent with no entry lists nothing, so the web draws no chip for it.
     */
    tiers: Map<string, CardTiers>;
    /** The cap on the network tier (`POST /__mock/config?maxNetworkTier=`, ADR 0062), as `maxTier` is. */
    maxNetworkTier?: NetworkTier | null;
    /** What each agent's card says under `network-tier/v1` (`POST /__mock/network-tiers`), as `tiers` is. */
    networkTiers: Map<string, CardNetworkTiers>;
    /**
     * What each agent's card says under `commands/v1` (ADR 0079), by agent id, as a test sets it
     * (`POST /__mock/commands`): the raw params of the extension. An agent with no entry lists no
     * command, so the web draws no commands menu for it.
     */
    commands: Map<string, unknown>;
    /** The subagents the session's agents offer and how a person's starts end (ADR 0072; `sessions.ts`, `POST /__mock/config`). */
    sessions: SessionsConfig;
    /** The MCP servers the deployment offers (`GET /api/tool-servers`), in its order. */
    toolServers: ToolServer[];
    /** What `GET /api/me/usage` answers (ADR 0065) by month, `"*"` for any other: as a test sets it (`POST /__mock/my-usage`). */
    myUsage: Record<string, MyUsage>;
    /** What `GET /api/me/usage/breakdown` answers by cut (`day`, `kind`, `conversation`, `agent`), as a test sets it (`POST /__mock/my-usage-breakdown`). */
    myUsageBreakdown: Record<string, MyUsageBreakdown>;
    /** The person's own MCP servers and the deployment's rules for them (ADR 0046; `user-tools.ts`, `POST /__mock/user-tools`). */
    userTools: UserTools;
    /** The person's link to GitHub and the deployment's rules for it (ADR 0064; `links.ts`, `POST /__mock/links`). */
    links: Links;
    /** The person's push devices and whether the deployment sends push (ADR 0077; `devices.ts`, `POST /__mock/devices`). */
    devices: Devices;
    /** The person's API keys and whether the deployment keeps any (ADR 0083; `apikeys.ts`, `POST /__mock/api-keys`). */
    apiKeys: ApiKeys;
    /** The person's own memory notes and grants, off unless a test turns it on (ADR 0091; `memory-notes.ts`, `POST /__mock/memory`). */
    memory: MemoryShelf;
    /** Whether the deployment erases accounts, and what it says of the identity provider (ADR 0098; `account.ts`, `POST /__mock/account`). */
    account: AccountConfig;
    /** The person's prompt library, and the shared prompts "of somebody else" a test puts beside it (ADR 0070; `prompts.ts`). */
    prompts: Shelf;
    /** The person's schedules (issue #414; `schedules.ts`, `POST /__mock/schedules`). */
    schedules: ScheduleShelf;
    /** The person's team presets (ADR 0074; `teams.ts`, `POST /__mock/teams`). */
    teams: TeamShelf;
    /** The deployment's cap on sharing (`sharing.mode`, ADR 0040); what `/api/me` says is the cap for a role that may share. */
    sharing: Sharing;
    /** The lowest client version this deployment serves (`server.minClientVersion`); `null`: none, and the header is never read. */
    minClient: string | null;
    /** The session has an identity: false, every route but the public ones is a 401, as for a person who is not signed in. */
    signedIn: boolean;
    /**
     * The session's token has run out and can be refreshed: every route but the public ones is a 401, as the edge's
     * `forward_auth` answers, until the browser itself asks `GET /oauth2/userinfo`, which refreshes it (oauth2-proxy does, and
     * is the only request whose renewed cookie reaches the browser).
     */
    stale: boolean;
    /** What the stand-in for the edge did, for a test to read (`GET /__mock/edge`). */
    edge: { refreshes: number; signIns: number; signOuts: number };
  };
  const registries = new Map<string, Registry>();
  /** What each session's Platform API says (`platform.ts`). */
  const platforms = new Map<string, PlatformState>();
  const platformOf = (session: string): PlatformState => {
    let state = platforms.get(session);
    if (!state) {
      state = newPlatformState();
      platforms.set(session, state);
    }
    return state;
  };

  const registryOf = (session: string): Registry => {
    let registry = registries.get(session);
    if (!registry) {
      registry = {
        agents: [],
        down: false,
        showDescriptions: true,
        languages: [...DEFAULT_LANGUAGES],
        history: {
          initialTurns: 12,
          pageTurns: 20,
          maxTurns: DEFAULT_LIMITS.maxTurns,
          maxPageBytes: DEFAULT_LIMITS.maxPageBytes,
          windowed: true,
        },
        me: "user",
        tiers: new Map(),
        networkTiers: new Map(),
        commands: new Map(),
        sessions: newSessionsConfig(),
        toolServers: [...TOOL_SERVERS],
        myUsage: {},
        myUsageBreakdown: {},
        userTools: newUserTools(),
        links: newLinks(),
        devices: newDevices(),
        apiKeys: newApiKeys(),
        memory: newMemoryShelf(),
        account: newAccount(),
        prompts: newShelf(),
        schedules: newScheduleShelf(),
        teams: newTeamShelf(),
        sharing: "internal",
        minClient: null,
        signedIn: true,
        stale: false,
        edge: { refreshes: 0, signIns: 0, signOuts: 0 },
      };
      registries.set(session, registry);
    }
    return registry;
  };
  const sessionOf = (req: http.IncomingMessage): string =>
    /(?:^|;\s*)mock-registry=([^;]+)/.exec(req.headers.cookie ?? "")?.[1] ?? "default";
  const listedAgents = (req: http.IncomingMessage): Agent[] => {
    const registry = registryOf(sessionOf(req));
    const read = meOf(req).agents.read;
    return [...AGENTS, ...(registry.down ? [] : registry.agents)].filter((a) => covers(read, a.id));
  };
  const findAgent = (req: http.IncomingMessage, id: string): Agent | undefined =>
    listedAgents(req).find((a) => a.id === id || a.aliases?.includes(id));
  /** Who the session is (`GET /api/me`). */
  const meOf = (req: http.IncomingMessage): Me => {
    const state = registryOf(sessionOf(req));
    const profile = PROFILES[tokenProfiles.get(req) ?? state.me];
    const { maxTier: own, ...me } = profile;
    const cap = state.maxTier === undefined ? own : (state.maxTier ?? undefined);
    // the cap for a role that holds `thread.share`, else `disabled` (ADR 0040)
    return {
      ...me,
      ...(state.user ? { user: state.user, email: state.user } : {}),
      ...(cap ? { maxTier: cap } : {}),
      ...(state.maxNetworkTier ? { maxNetworkTier: state.maxNetworkTier } : {}),
      sharing: holds(me, "thread.share") ? state.sharing : "disabled",
    };
  };
  const capOf = (req: http.IncomingMessage): Sharing => registryOf(sessionOf(req)).sharing;
  const scopeOf = (me: Me, permission: string): string | undefined =>
    me.permissions.find((p) => p.permission === permission)?.scope;
  const holds = (me: Me, permission: string): boolean =>
    me.permissions.some((p) => p.permission === permission);
  const covers = (ids: string[], agentId: string): boolean =>
    ids.includes("*") || ids.includes(agentId);
  /** The 403 of a permission no role of the person holds, whatever is asked for (`code: forbidden`). */
  const forbid = (res: http.ServerResponse, permission: string, agentId?: string) =>
    problem(
      res,
      403,
      "Forbidden",
      agentId === undefined
        ? `your roles do not grant ${permission}`
        : `your roles do not grant ${permission} for the agent ${agentId}`,
      "forbidden",
    );
  /**
   * The thread the caller reads (`act` false) or changes (`act` true), or the answer that refuses
   * it, as the orchestrator gives it: a permission no role holds is a 403; a thread that is not the
   * caller's is a 404, whatever their roles (it does not leak that it exists; ADR 0039).
   */
  const accessible = (
    req: http.IncomingMessage,
    res: http.ServerResponse,
    id: string,
    act: boolean,
  ): Thread | undefined => {
    const me = meOf(req);
    if (act && !holds(me, "thread.write")) return void forbid(res, "thread.write");
    const read = scopeOf(me, "thread.read");
    if (read === undefined) return void forbid(res, "thread.read");
    const thread = threads.get(id);
    if (!thread || thread.owner !== me.user) return void problem(res, 404, "Thread not found");
    return thread;
  };
  /** Every agent any session's registry lists: a thread keeps its agent when a session's registry goes. */
  const everyAgent = (): Agent[] => [
    ...AGENTS,
    ...[...registries.values()].flatMap((r) => r.agents),
  ];

  /** The refusal the next answer of a thread gets, as a test asked for it (`POST /__mock/refuse-next-answer`). */
  const refuseNext = new Map<string, Refusal>();
  /** The threads whose files the age sweep erased, as a test asked for it (`POST /__mock/erase-files`; ADR 0094). */
  const erasedFiles = new Set<string>();
  const reset = () => {
    writing.clear();
    for (const r of runs.values()) clearTimeout(r.timer);
    for (const set of viewers.values()) for (const v of set) closeViewer(v, true);
    threads.clear();
    shares.clear();
    events.clear();
    viewers.clear();
    runs.clear();
    gates.clear();
    links.clear();
    rail.clear();
    lowestRank = 0;
    born = 0;
    cutNextConnectAfter = undefined;
    historyFails.clear();
    historyDelays.clear();
    historyCalls.clear();
    registries.clear();
    platforms.clear();
    sessions.reset();
    refuseNext.clear();
    erasedFiles.clear();
  };

  // ---- helpers -------------------------------------------------------------------------

  const sendJson = (
    res: http.ServerResponse,
    status: number,
    body: unknown,
    type = "application/json",
  ) => {
    res.writeHead(status, { "Content-Type": type, "Cache-Control": "no-store" });
    res.end(JSON.stringify(body));
  };
  const problem = (
    res: http.ServerResponse,
    status: number,
    title: string,
    detail?: string,
    code?: string,
  ) =>
    sendJson(
      res,
      status,
      { title, status, ...(detail ? { detail } : {}), ...(code ? { code } : {}) },
      "application/problem+json",
    );

  /** The refusal of an answer to a question set: 422 `{code, question?, detail}` (docs/api/questions-v1/2-answers-and-helpers.md, section 7). */
  const refusal = (res: http.ServerResponse, r: Refusal) =>
    sendJson(res, 422, { title: "Unprocessable", status: 422, ...r }, "application/problem+json");

  /** An answer of `user-tools.ts`: JSON or a problem, or the callback's page; a 204 and a 405 have no body. */
  const reply = (res: http.ServerResponse, r: Reply) => {
    const type = r.type ?? "application/json";
    res.writeHead(r.status, { "Content-Type": type, "Cache-Control": "no-store", ...r.headers });
    if (r.status === 204 || r.status === 405) return void res.end();
    res.end(typeof r.body === "string" ? r.body : JSON.stringify(r.body ?? {}));
  };
  /** A request's JSON body, or `undefined` when it is none or not JSON (the routes answer 400 to both). */
  const readBody = (req: http.IncomingMessage): Promise<unknown> =>
    readJson(req).catch(() => undefined);

  const readBytes = (req: http.IncomingMessage): Promise<Buffer> =>
    new Promise((resolve, reject) => {
      const chunks: Buffer[] = [];
      req.on("data", (c: Buffer) => chunks.push(c));
      req.on("end", () => resolve(Buffer.concat(chunks)));
      req.on("error", reject);
    });
  const readJson = (req: http.IncomingMessage): Promise<unknown> =>
    new Promise((resolve, reject) => {
      const chunks: Buffer[] = [];
      req.on("data", (c: Buffer) => chunks.push(c));
      req.on("end", () => {
        try {
          resolve(JSON.parse(Buffer.concat(chunks).toString("utf8") || "null"));
        } catch (e) {
          reject(e);
        }
      });
      req.on("error", reject);
    });

  const touch = (t: Thread) => {
    t.updatedAt = new Date().toISOString();
  };

  const infoOf = (t: Thread) => ({
    threadId: t.id,
    title: t.title,
    target: {
      agentId: t.target.agentId,
      ...(t.target.release ? { release: t.target.release } : {}),
    },
    ...(gates.has(t.id) ? { gate: gates.get(t.id) } : {}),
    // the helper a child thread is a session of (ADR 0072): its own `vymalo.session` card says it
    ...(sessions.childMeta(t.id) ? { child: sessions.childMeta(t.id) } : {}),
  });

  /** What a share is served as under a cap (ADR 0040): the narrower of what it is stored as and the cap. */
  const effectiveOf = (share: Share, cap: Sharing): ShareLevel =>
    RANK[share.visibility] <= RANK[cap] ? share.visibility : cap === "disabled" ? "private" : cap;
  /** The link, `/s/<token>`; none while the cap is `disabled` (the deployment holds no keys then). */
  const linkOf = (share: Share, cap: Sharing): string | undefined =>
    cap === "disabled" ? undefined : `/s/${share.token}`;
  const linkView = (share: Share, cap: Sharing): ShareLink => {
    const url = linkOf(share, cap);
    return {
      visibility: share.visibility,
      effective: effectiveOf(share, cap),
      ...(url ? { url } : {}),
      sharedAt: share.sharedAt,
    };
  };

  /**
   * The thread as the resource API shows it: under a gate, with where its job stands (`job`). With
   * `sharing` (the caller's cap), a thread that is shared says so (`share`); the link (`url`) only
   * in the answers about one thread, never in the list or the export.
   */
  const viewOf = (thread: Thread, sharing?: { cap: Sharing; link: boolean }): Thread => {
    // how the owner's list shows it (ADR 0042): the owner's routes and the export say it, a reader never does
    const row = rail.get(thread.id);
    const t: Thread = row
      ? {
          ...thread,
          ...(row.pinned ? { pinned: true as const } : {}),
          ...(row.archivedAt !== undefined ? { archived: true as const } : {}),
          ...(row.parent === undefined ? {} : { nestedUnder: row.parent }),
        }
      : thread;
    const share = sharing ? shares.get(t.id) : undefined;
    const shared: Thread =
      share && sharing
        ? {
            ...t,
            share: {
              visibility: share.visibility,
              effective: effectiveOf(share, sharing.cap),
              ...(sharing.link && linkOf(share, sharing.cap)
                ? { url: linkOf(share, sharing.cap) as string }
                : {}),
            },
          }
        : t;
    if (!gates.has(t.id)) return shared;
    const projector = new Projector(infoOf(t));
    for (const e of events.get(t.id) ?? []) projector.apply(e);
    const job = projector.job();
    return job ? { ...shared, job } : shared;
  };

  // ---- the person's own list (ADR 0042) ------------------------------------------------

  const railOf = (id: string): Rail => {
    let row = rail.get(id);
    if (!row) {
      row = { born: ++born, rank: --lowestRank, pinned: false };
      rail.set(id, row);
    }
    return row;
  };
  const isEdit = (id: string): boolean => links.get(id)?.kind === "edit";
  /** A thread made now: on top of its owner's list, or nested under `under` (a fork, ADR 0042 decision 3). */
  const addThread = (t: Thread, under?: string) => {
    threads.set(t.id, t);
    rail.set(t.id, {
      born: ++born,
      rank: --lowestRank,
      pinned: false,
      ...(under ? { parent: under } : {}),
    });
  };
  /** Newest first: what ties are broken by, and the order of the children of a thread. */
  const newestFirst = (a: Thread, b: Thread) => railOf(b.id).born - railOf(a.id).born;
  /** Order of two rows of one section: by rank, ties newest first. */
  const byRank = (a: Thread, b: Thread) =>
    railOf(a.id).rank - railOf(b.id).rank || newestFirst(a, b);
  /** The owner's threads of the list's own level, edits left out. */
  const rootsOf = (owner: string): Thread[] =>
    [...threads.values()].filter(
      (t) => t.owner === owner && railOf(t.id).parent === undefined && !isEdit(t.id),
    );
  /** One section of the list in order: the owner's top-level, listed, not archived rows, pinned or not. */
  const sectionOf = (owner: string, pinned: boolean, except?: string): Thread[] =>
    rootsOf(owner)
      .filter(
        (t) =>
          t.id !== except &&
          railOf(t.id).archivedAt === undefined &&
          railOf(t.id).pinned === pinned,
      )
      .sort(byRank);

  type Slot = "top" | { before: string } | { after: string };

  /** The rank of the slot `slot` names for `moving`, among the rows of the anchor's section. */
  const rankFor = (owner: string, moving: string, slot: Slot): number => {
    if (slot === "top") return --lowestRank;
    const anchor = "before" in slot ? slot.before : slot.after;
    const rows = sectionOf(owner, railOf(anchor).pinned, moving);
    const at = rows.findIndex((t) => t.id === anchor);
    const rankAt = (i: number): number | undefined => {
      const row = rows[i];
      return row ? railOf(row.id).rank : undefined;
    };
    const [lower, upper] =
      "before" in slot ? [rankAt(at - 1), rankAt(at)] : [rankAt(at), rankAt(at + 1)];
    if (lower === undefined) return (upper ?? 0) - 1;
    if (upper === undefined) return lower + 1;
    return (lower + upper) / 2;
  };

  /** Whether `t` is already where `slot` puts it, in its own section. */
  const alreadyThere = (t: Thread, slot: Slot): boolean => {
    const row = railOf(t.id);
    if (row.parent !== undefined || row.archivedAt !== undefined) return false;
    const rows = sectionOf(t.owner, row.pinned);
    const mine = rows.findIndex((x) => x.id === t.id);
    if (mine < 0) return false;
    if (slot === "top") return mine === 0;
    const anchor = rows.findIndex((x) => x.id === ("before" in slot ? slot.before : slot.after));
    if (anchor < 0) return false;
    return "before" in slot ? mine + 1 === anchor : mine === anchor + 1;
  };

  /** Where an ejected row goes: right after the block it left, unless that is pinned or archived, which the row is not. */
  const afterBlock = (t: Thread): Slot => {
    const parent = railOf(t.id).parent;
    const block = parent === undefined ? undefined : threads.get(parent);
    if (!block || block.owner !== t.owner || isEdit(block.id)) return "top";
    const row = railOf(block.id);
    return row.pinned || row.archivedAt !== undefined ? "top" : { after: block.id };
  };

  /**
   * The row a fork made of `parent` is nested under in its owner's list (ADR 0042, decision 3): the row the
   * person sees, one level deep. The parent when it is a top-level row, its own parent when it is nested
   * (a fork of a fork is a sibling), the conversation's first thread when it is an edit branch, which the
   * list does not show. Nothing when that row is archived: out of sight in Archived, the fork is top-level.
   */
  const railParentOfFork = (parent: Thread): string | undefined => {
    let seen: Thread | undefined = parent;
    while (seen && isEdit(seen.id)) seen = threads.get(links.get(seen.id)?.parent ?? "");
    if (!seen) return undefined;
    const under = railOf(seen.id).parent ?? seen.id;
    return railOf(under).archivedAt === undefined ? under : undefined;
  };

  /**
   * `GET /api/threads` with `order=rail` (ADR 0042): the threads of the list's own level, the pinned
   * first, then the rest by rank, then the archived by when they were archived (newest first), each
   * followed by the threads nested under it (newest first). `limit` counts the top-level threads, so a
   * page never splits a block, and `before` is the last of them. Which are listed is `archived`.
   */
  function railList(
    owner: string,
    archived: "exclude" | "only" | "include",
    edits: boolean,
    before: string | null,
    limit: number,
  ): Thread[] {
    const mine = [...threads.values()].filter((t) => t.owner === owner && (edits || !isEdit(t.id)));
    const section = (t: Thread) => {
      const row = railOf(t.id);
      return row.archivedAt !== undefined ? 2 : row.pinned ? 0 : 1;
    };
    const order = (a: Thread, b: Thread) => {
      const [sa, sb] = [section(a), section(b)];
      if (sa !== sb) return sa - sb;
      if (sa < 2) return byRank(a, b);
      return (railOf(b.id).archivedAt ?? 0) - (railOf(a.id).archivedAt ?? 0) || newestFirst(a, b);
    };
    const archivedRoot = (id: string) => railOf(id).archivedAt !== undefined;
    const units = mine
      .filter((t) => {
        const row = railOf(t.id);
        if (archived === "exclude") return row.parent === undefined && row.archivedAt === undefined;
        if (archived === "include") return row.parent === undefined;
        return (
          row.archivedAt !== undefined && (row.parent === undefined || !archivedRoot(row.parent))
        );
      })
      .sort(order);
    let start = 0;
    if (before !== null) {
      const at = units.findIndex((t) => t.id === before);
      if (at < 0) return [];
      start = at + 1;
    }
    return units.slice(start, start + limit).flatMap((unit) => [
      unit,
      ...mine
        .filter((t) => {
          const row = railOf(t.id);
          return row.parent === unit.id && (archived !== "exclude" || row.archivedAt === undefined);
        })
        .sort(newestFirst),
    ]);
  }

  // ---- streams -------------------------------------------------------------------------

  const frameText = ({ id, event }: Frame) =>
    `${id === undefined ? "" : `id: ${id}\n`}data: ${JSON.stringify(event)}\n\n`;

  function closeViewer(v: Viewer, abrupt = false) {
    clearInterval(v.keepalive);
    clearTimeout(v.lifetime);
    for (const set of viewers.values()) set.delete(v);
    if (abrupt) v.res.destroy();
    else v.res.end();
  }

  function write(v: Viewer, frames: Frame[]) {
    for (const f of frames) {
      if (v.cutAfter !== undefined) {
        if (v.cutAfter <= 0) return closeViewer(v, true);
        v.cutAfter -= 1;
      }
      v.res.write(frameText(f));
    }
    if (v.cutAfter !== undefined && v.cutAfter <= 0) closeViewer(v, true);
  }

  /**
   * Starts an SSE response for `thread`: the frames of the events after `fromSeq` (the ones up to
   * it are folded and not written, like the orchestrator does), then the live ones.
   */
  function startViewer(
    res: http.ServerResponse,
    thread: Thread,
    opts: {
      fromSeq: number;
      audience?: Audience;
      end: Viewer["end"];
      /**
       * Start at the `RUN_STARTED` of this run: the response to a message that ended the run that
       * was open (ADR 0036) is the run the message opened, and nothing of the one it ended.
       */
      fromRun?: string;
      /** A reader of a share link: the log goes through the reader projection (`readerEvent`). */
      reader?: { kind: Reader; valid: () => boolean };
    },
  ) {
    res.writeHead(200, {
      "Content-Type": "text/event-stream",
      "Cache-Control": "no-cache, no-transform",
      Connection: "keep-alive",
      "X-Accel-Buffering": "no",
    });
    const projector = new Projector(infoOf(thread));
    const log = events.get(thread.id) ?? [];
    const seen = (e: Event): Event => (opts.reader ? readerEvent(e, opts.reader.kind) : e);
    for (const e of log) if (e.seq <= opts.fromSeq) projector.apply(seen(e));
    const viewer: Viewer = {
      res,
      projector,
      overlay: new LiveOverlay(),
      ...(opts.reader ? { reader: opts.reader } : {}),
      audience: opts.audience ?? {},
      end: opts.end,
      keepalive: setInterval(() => res.write(": keepalive\n\n"), keepaliveMs),
      cutAfter: cutNextConnectAfter,
    };
    viewer.keepalive.unref();
    cutNextConnectAfter = undefined;
    res.on("close", () => {
      clearInterval(viewer.keepalive);
      viewers.get(thread.id)?.delete(viewer);
    });
    if (opts.fromRun === undefined) write(viewer, projector.preamble());
    let writing = opts.fromRun === undefined;
    for (const e of log) {
      if (e.seq <= opts.fromSeq) continue;
      const wasOpen = projector.runOpen;
      let frames = viewer.overlay.logged(projector, projector.apply(seen(e), viewer.audience));
      if (!writing) {
        const at = frames.findIndex(
          (f) => f.event.type === "RUN_STARTED" && f.event.runId === opts.fromRun,
        );
        if (at < 0) continue;
        frames = frames.slice(at);
        writing = true;
      }
      if (viewer.end === "first-close") {
        // a run response ends at its terminal event, whatever the event goes on to open
        const last = frames.findIndex((f) => isTerminalEvent(f.event));
        if (last >= 0) {
          write(viewer, frames.slice(0, last + 1));
          return closeViewer(viewer);
        }
      }
      write(viewer, frames);
      if (viewer.end === "first-close" && wasOpen && !projector.runOpen) return closeViewer(viewer);
    }
    if (viewer.end === "after-replay" && !projector.runOpen) return closeViewer(viewer);
    const set = viewers.get(thread.id) ?? new Set();
    viewers.set(thread.id, set);
    set.add(viewer);
    // The deployment's stream lifetime (ADR 0082, decision 1): the response ends on its own terms after
    // `lifetimeMs`, whatever is open, and the client reopens from its last `id:` — the ordinary path, not
    // an error one. A run's response ends at its own terminal event instead.
    if (viewer.end === "never") {
      viewer.lifetime = setTimeout(() => closeViewer(viewer), lifetimeMs);
      viewer.lifetime.unref();
    }
  }

  function append(threadId: string, kind: Event["kind"], actor: Actor, data: Event["data"]): Event {
    const log = events.get(threadId) ?? [];
    events.set(threadId, log);
    const event: Event = {
      seq: log.length + 1,
      threadId,
      at: new Date().toISOString(),
      kind,
      actor,
      data,
    };
    log.push(event);
    const t = threads.get(threadId);
    if (t) {
      t.lastSeq = event.seq;
      touch(t);
      // the thread's description is what its last `thread_described` says; empty clears it
      if (kind === "thread_described") {
        const description = typeof data.description === "string" ? data.description : "";
        if (description === "") delete t.description;
        else t.description = description;
      }
    }
    for (const v of [...(viewers.get(threadId) ?? [])]) {
      const wasOpen = v.projector.runOpen;
      const seen = v.reader ? readerEvent(event, v.reader.kind) : event;
      const frames = v.overlay.logged(v.projector, v.projector.apply(seen, v.audience));
      if (v.end === "first-close") {
        // a run response ends at its terminal event, even when the event opens the next run (a
        // message sent while the agent works, ADR 0036)
        const last = frames.findIndex((f) => isTerminalEvent(f.event));
        if (last >= 0) {
          write(v, frames.slice(0, last + 1));
          closeViewer(v);
          continue;
        }
      }
      write(v, frames);
      if (v.end !== "never" && wasOpen && !v.projector.runOpen) closeViewer(v);
    }
    return event;
  }

  /**
   * A piece of the reply the agent is still writing (live text): every open response of the thread
   * hears it through its own overlay, as the orchestrator's processes do. It is not in the log, and
   * a viewer that connects later does not hear it.
   */
  function relay(threadId: string, piece: LivePiece) {
    for (const v of [...(viewers.get(threadId) ?? [])])
      write(v, v.overlay.live(v.projector, piece));
  }

  /** The sender's side: a piece goes to the viewers and is kept, to be said again from the start. */
  function send(threadId: string, piece: LivePiece) {
    const known = writing.get(threadId);
    if (piece.end === "abandoned") writing.delete(threadId);
    else if (piece.offset === 0 || known?.messageId !== piece.messageId) {
      writing.set(threadId, {
        messageId: piece.messageId,
        agent: piece.agent,
        text: piece.text,
        ...(piece.kind ? { kind: piece.kind } : {}),
      });
    } else if (known) known.text = known.text.slice(0, piece.offset) + piece.text;
    relay(threadId, piece);
  }

  const refresher = setInterval(() => {
    for (const [threadId, w] of writing) {
      const closed = ["done", "failed", "cancelled"].includes(threads.get(threadId)?.state ?? "");
      // the log has the message that completes the stream: an agent's, not the person's (whose id is the client's own
      // and may be spelled as a script's is, `m-1`)
      const said = (events.get(threadId) ?? []).some(
        (e) =>
          (e.kind === "agent_message" || e.kind === "agent_reasoning") &&
          e.data.messageId === w.messageId,
      );
      if (closed || said) {
        writing.delete(threadId);
        continue;
      }
      relay(threadId, {
        messageId: w.messageId,
        agent: w.agent,
        offset: 0,
        text: w.text,
        end: "open",
        ...(w.kind ? { kind: w.kind } : {}),
      });
    }
  }, refreshMs);
  refresher.unref();

  /** The seq of the last event of the thread: where the response to what is appended next starts. */
  const lastSeq = (threadId: string) => events.get(threadId)?.length ?? 0;

  /**
   * Records the catalog an input carried as a `ui_catalog` event of the user, first in the
   * commit of the input, unless the log holds its digest already (once per digest; no frame, so
   * the ledger of the projection moves and nothing is said).
   */
  function recordCatalog(threadId: string, sent: CatalogSent | undefined) {
    if (!sent) return;
    const known = (events.get(threadId) ?? []).some(
      (e) => e.kind === "ui_catalog" && catalogRefOf(e.data)?.digest === sent.digest,
    );
    if (known) return;
    append(threadId, "ui_catalog", { type: "user", name: DEV_USER }, sent as Event["data"]);
  }

  /** A person wrote (or cleared) the thread's description: the last `thread_described` is theirs. */
  const describedByPerson = (threadId: string): boolean =>
    (events.get(threadId) ?? []).findLast((e) => e.kind === "thread_described")?.data.source ===
    "user";

  const setState = (t: Thread, state: ThreadState) => {
    t.state = state;
    touch(t);
  };

  function agentActor(t: Thread): Actor {
    const agent = everyAgent().find((a) => a.id === t.target.agentId);
    const releases = agent?.releases;
    let revision: string | undefined;
    if (releases) {
      const release = t.target.release ?? releases.defaultChannel;
      revision = releases.channels[release] ?? release;
    }
    return { type: "agent", name: t.target.agentId, ...(revision ? { revision } : {}) };
  }

  // ---- MCP servers attached to a thread (ADR 0024) -------------------------------------

  /** What the deployment offers for this agent, in its order (`agents` absent: every agent). */
  const offeredFor = (req: http.IncomingMessage, agentId: string): ToolServer[] =>
    registryOf(sessionOf(req)).toolServers.filter(
      (t) => t.agents === undefined || t.agents.includes(agentId),
    );

  /**
   * Why `ids` cannot be attached to a thread of `agentId`, or undefined: a server the deployment
   * does not list, or does not offer for the agent, or more than 16 distinct ones. A server the
   * thread has already is not checked again (a deployment that stopped listing it leaves the thread
   * its attachment). The words name the server's id, never a URL.
   */
  function refusedServers(
    req: http.IncomingMessage,
    ids: readonly string[],
    agentId: string,
    attached: ReadonlySet<string>,
  ): { detail: string; code?: string } | undefined {
    if (new Set(ids).size > MAX_SERVERS) return { detail: `more than ${MAX_SERVERS} servers` };
    const registry = registryOf(sessionOf(req));
    const can = holds(meOf(req), "tools.user.add");
    const listed = [...registry.toolServers, ...ownToolServers(registry.userTools, can)];
    const offered = offeredFor(req, agentId);
    for (const id of ids) {
      if (attached.has(id)) continue;
      if (!listed.some((t) => t.id === id)) return { detail: `the server ${id} is not offered` };
      // one of the person's own that is not `ready` (ADR 0046): a call to action, or a cause that clears
      const own = notReady(registry.userTools, can, id);
      if (own) {
        const body = own.body as { detail: string; code: string };
        return { detail: body.detail, code: body.code };
      }
      // a person's own server has no `agents` list: it is offered for every agent
      if (!id.startsWith("u-") && !offered.some((t) => t.id === id)) {
        return { detail: `the server ${id} is not offered for the agent ${agentId}` };
      }
    }
    return undefined;
  }

  /**
   * Makes `wanted` the whole set of servers attached to the thread: what differs is one
   * `tools_attached` and one `tools_detached` event (ids sorted, never empty) of `actor`, and the
   * same set writes nothing. The thread's `tools` is the sorted set, and absent when there are none.
   */
  function setTools(thread: Thread, wanted: readonly string[], actor: Actor) {
    const have = new Set(thread.tools ?? []);
    const want = new Set(wanted);
    const attach = [...want].filter((id) => !have.has(id)).sort();
    const detach = [...have].filter((id) => !want.has(id)).sort();
    const after = [...want].sort();
    if (attach.length > 0) append(thread.id, "tools_attached", actor, { servers: attach });
    if (detach.length > 0) append(thread.id, "tools_detached", actor, { servers: detach });
    if (after.length > 0) thread.tools = after;
    else delete thread.tools;
  }

  /** The servers a log leaves attached: `tools_attached` adds and `tools_detached` takes away, in order. */
  const attachedBy = (log: readonly Event[]): Set<string> => {
    const set = new Set<string>();
    for (const e of log) {
      const ids = Array.isArray(e.data.servers) ? (e.data.servers as string[]) : [];
      if (e.kind === "tools_attached") for (const id of ids) set.add(id);
      if (e.kind === "tools_detached") for (const id of ids) set.delete(id);
    }
    return set;
  };

  /**
   * `PUT /api/threads/{id}/tools` (`putThreadTools`): the whole set wanted, in any state of the
   * thread. A body that is not exactly `{servers: [ids]}` of ids that are server ids is a 400; a server
   * the deployment does not list or does not offer for the thread's agent, or more than 16, is a 422.
   */
  async function putThreadTools(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    thread: Thread,
  ) {
    let body: unknown;
    try {
      body = await readJson(req);
    } catch {
      return problem(res, 400, "Bad Request", "the body is not JSON");
    }
    if (
      !isRecord(body) ||
      Object.keys(body).some((k) => k !== "servers") ||
      !Array.isArray(body.servers) ||
      !body.servers.every((id) => typeof id === "string")
    ) {
      return problem(
        res,
        400,
        "Bad Request",
        "the body is exactly an object with a `servers` array",
      );
    }
    const ids = body.servers as string[];
    const bad = ids.find((id) => !SERVER_ID.test(id));
    if (bad !== undefined) {
      return problem(res, 400, "Bad Request", "a server id is lower-case letters, digits and -");
    }
    const refused = refusedServers(req, ids, thread.target.agentId, new Set(thread.tools ?? []));
    if (refused !== undefined) {
      return problem(res, 422, "Unprocessable", refused.detail, refused.code);
    }
    setTools(thread, ids, { type: "user", name: meOf(req).user });
    return sendJson(res, 200, { servers: thread.tools ?? [] });
  }

  /** Turns the thread's memory switch (ADR 0091), as one `memory_switched` of `actor`; the same value writes nothing. */
  function setThreadMemory(thread: Thread, on: boolean, actor: Actor) {
    if ((thread.memory ?? false) === on) return;
    append(thread.id, "memory_switched", actor, { on });
    if (on) thread.memory = true;
    else delete thread.memory;
  }

  /**
   * `PUT /api/threads/{id}/memory` (`putThreadMemory`): whether the thread's agent may use the person's notes, in any
   * state. A 404 `memory_disabled` for a deployment without memory; turning it on is a 422 for a temporary chat and for
   * a helper's thread, and turning it off always works.
   */
  async function putThreadMemory(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    thread: Thread,
  ) {
    const on = wantedThreadMemory(registryOf(sessionOf(req)).memory, await readBody(req));
    if (typeof on !== "boolean") return reply(res, on);
    if (on && (thread.temporary || thread.childOf)) {
      const why = thread.temporary ? "a temporary" : "a helper's";
      return problem(res, 422, "Unprocessable", `${why} conversation has no memory`);
    }
    setThreadMemory(thread, on, { type: "user", name: meOf(req).user });
    return reply(res, { status: 200, body: { on: thread.memory ?? false } });
  }

  // ---- scripted agent ------------------------------------------------------------------

  function play(t: Thread, steps: Step[]) {
    const run = runs.get(t.id) ?? { timer: undefined, pending: [], resume: undefined };
    runs.set(t.id, run);
    clearTimeout(run.timer);
    run.release = undefined;
    run.pending = [...steps];
    // `{ pause: "release" }`: waits for the test's `POST /__mock/release`, then goes on a step later
    const hold = () => {
      run.release = () => {
        run.release = undefined;
        run.timer = setTimeout(tick, stepMs);
      };
    };
    const tick = () => {
      const step = run.pending.shift();
      if (!step) return;
      if ("pause" in step) {
        if (step.pause === "release") hold();
        return; // `cancel`: waits for the cancel
      }
      if ("live" in step) {
        send(t.id, { ...step.live, agent: agentActor(t).name, end: step.live.end ?? "open" });
      } else if ("session" in step) {
        // the scripted agent acts on its helper sessions (mock/sessions.ts)
        sessions.step(t, step.session);
      } else {
        // a description a person wrote is final: the model's, written after it, is dropped
        if (
          step.kind === "thread_described" &&
          step.data.source === "model" &&
          describedByPerson(t.id)
        ) {
          return;
        }
        const actor: Actor = step.system
          ? { type: "system", name: "orchestrator" }
          : step.as
            ? { type: "agent", name: step.as }
            : agentActor(t);
        // token usage (ADR 0056) names the job and the agent that spent it, as the orchestrator logs it
        const usage = step.kind === "model_usage" || step.kind === "model_usage_total";
        const job = (events.get(t.id) ?? []).filter((e) => e.kind === "job_started").length + 1;
        append(
          t.id,
          step.kind,
          actor,
          usage ? { job, agent: actor.name, ...step.data } : step.data,
        );
        if (step.setState) setState(t, step.setState);
        // the job is done and a message was sent while it ran: it starts the next job
        if (step.kind === "thread_state" && step.data.state === "done" && run.held?.length) {
          const text = run.held.shift() as string;
          startNextJob(t, text);
          return;
        }
      }
      const next = run.pending[0];
      if (next && "pause" in next && next.pause === "release") {
        // held with the step before it, not a step later: a test that sees that step may release at once
        run.pending.shift();
        return hold();
      }
      run.timer = setTimeout(tick, next && "quick" in next && next.quick ? 0 : stepMs);
    };
    run.timer = setTimeout(tick, stepMs);
  }

  /**
   * The number of the thread's next job: one after the newest `job_started` (the first job has none, so
   * the second is 2). A child thread's rounds are its jobs (ADR 0072), and an agent's round writes its own.
   */
  const nextJob = (threadId: string): number =>
    Math.max(
      1,
      ...(events.get(threadId) ?? [])
        .filter((e) => e.kind === "job_started")
        .map((e) => Number(e.data.job)),
    ) + 1;

  /** The script of a message that starts a job: a round when the thread is a helper session's (ADR 0072). */
  function scriptOf(
    t: Thread,
    text: string,
    interrupted = false,
  ): { start: Step[]; resume?: ReturnType<typeof scriptFor>["resume"]; steerable?: true } {
    const round = sessions.nextRound(t, text, interrupted);
    return round ? { start: round, steerable: true } : scriptFor(text);
  }

  /** The thread's next job starts with `text` (ADR 0020): `job_started`, then the script of the text. */
  function startNextJob(t: Thread, text: string, before: Step[] = [], interrupted = false) {
    const job = nextJob(t.id);
    const script = scriptOf(t, text, interrupted);
    runs.set(t.id, {
      timer: undefined,
      pending: [],
      resume: script.resume,
      steerable: script.steerable,
    });
    play(t, [
      ...before,
      { kind: "job_started", data: { job }, system: true, setState: "queued" },
      ...script.start,
    ]);
  }

  // ---- helper sessions (ADR 0072, mock/sessions.ts) ---------------------------------------

  const sessions = createSessions({
    threads,
    log: (id) => events.get(id) ?? [],
    append,
    addThread: (thread, under) => {
      addThread(thread, under);
      events.set(thread.id, []);
    },
    setState,
    agentActor,
    openRun: (thread, run) => {
      clearTimeout(runs.get(thread.id)?.timer);
      runs.set(thread.id, {
        timer: undefined,
        pending: [],
        resume: run.resume,
        steerable: run.steerable,
      });
    },
    halt: (id) => {
      const run = runs.get(id);
      if (run) {
        clearTimeout(run.timer);
        run.pending = [];
        run.release = undefined;
      }
    },
    play,
    stepMs,
    respond: {
      json: (res, status, body, headers) => {
        res.setHeader("Cache-Control", "no-store");
        for (const [name, value] of Object.entries(headers ?? {})) res.setHeader(name, value);
        sendJson(res, status, body);
      },
      problem: (res, status, title, detail, code) => problem(res, status, title, detail, code),
      forbid: (res, permission, agentId) => forbid(res, permission, agentId),
      body: (req) => readJson(req),
    },
    accessible,
    me: (req) => meOf(req),
    mayInvoke: (req, agentId) => covers(meOf(req).agents.invoke, agentId),
    agentOrRefuse: (req, res, agentId) => agentOrRefuse(req, res, agentId) !== undefined,
    config: (req) => registryOf(sessionOf(req)).sessions,
    tier: (req, res, agentId, named) => {
      const sent = readTierProp(named);
      if ("detail" in sent) return void problem(res, 400, "Bad Request", sent.detail);
      return tierOf(req, res, meOf(req), agentId, sent.tier, undefined);
    },
    network: (req, res, agentId, named) => {
      const sent = readNetworkProp(named);
      if ("detail" in sent) return void problem(res, 400, "Bad Request", sent.detail);
      return networkOf(req, res, meOf(req), agentId, sent.tier, undefined);
    },
  });

  // ---- routes --------------------------------------------------------------------------

  const server = http.createServer((req, res) => {
    handle(req, res).catch((e: unknown) => {
      if (!res.headersSent) problem(res, 500, "Internal error", String(e));
      else res.end();
    });
  });

  /** Whether a client's stated version (`X-Client-Version`) is at least `min`: dotted numbers, `1.4` equals `1.4.0`. */
  function clientIsCurrent(stated: string | string[] | undefined, min: string): boolean {
    const dotted = /^\d{1,9}(\.\d{1,9}){0,3}$/;
    if (typeof stated !== "string" || !dotted.test(stated)) return false;
    const a = stated.split(".").map(Number);
    const b = min.split(".").map(Number);
    for (let i = 0; i < Math.max(a.length, b.length); i++) {
      const [x, y] = [a[i] ?? 0, b[i] ?? 0];
      if (x !== y) return x > y;
    }
    return true;
  }

  /** The secret that marks a request as one the front forwarded to a handler (`rpc-front.ts`). */
  const rpcSecret = randomUUID();

  /**
   * The identity layer of the API: the minimum application version (`server.minClientVersion`), a DPoP-bound token and the
   * proof of the request in browser mode, or the session of the edge. True when it refused the request (the answer is
   * written). A procedure's identity is its own request: `POST /rpc/procedure.<name>`.
   */
  function refusedByIdentity(req: http.IncomingMessage, res: http.ServerResponse, url: URL) {
    const minClient = registryOf(sessionOf(req)).minClient;
    if (minClient !== null && !clientIsCurrent(req.headers["x-client-version"], minClient)) {
      problem(
        res,
        426,
        "Update required",
        `this deployment serves application version ${minClient} or later`,
        "client_update_required",
      );
      return true;
    }
    if (issuer) {
      // browser mode: a DPoP-bound token and a proof of the right request, as the orchestrator checks them
      const verified = issuer.verifyApi(req, url);
      if (!verified.ok) {
        res.setHeader(
          "WWW-Authenticate",
          `DPoP error="${verified.error}", algs="ES256 EdDSA", error_description="${verified.description.replace(/"/g, "'")}"`,
        );
        problem(res, 401, "Unauthorized", verified.description);
        return true;
      }
      tokenProfiles.set(req, verified.profile);
      verifiedProfile.set(req, verified.profile);
    } else if (!(registryOf(sessionOf(req)).signedIn && !registryOf(sessionOf(req)).stale)) {
      problem(res, 401, "Unauthorized", "sign in to continue");
      return true;
    }
    return false;
  }
  const verifiedProfile = new WeakMap<http.IncomingMessage, string>();

  /** An error as the RPC answer: the status class of the old problem, the code and the words CrateStack keeps. */
  function rpcFailure(
    res: http.ServerResponse,
    wire: "json" | "cbor",
    status: number,
    problemBody: unknown,
  ) {
    res.writeHead(status, {
      "Content-Type": wire === "cbor" ? "application/cbor" : "application/json",
      "Cache-Control": "private, no-store",
    });
    res.end(encodeValue(rpcError(status, problemBody), wire));
  }

  /**
   * `POST /rpc/procedure.<name>` and `POST /public/rpc/procedure.<name>`: the call is forwarded to the handler of the route it
   * replaced and the answer becomes the procedure's output (`rpc-front.ts`). A success is always 200; a refusal keeps its
   * status class with CrateStack's error body; a `@stream` procedure answers a sequence of `AguiFrame` items, and a refusal
   * before it opens is its one item, an error, in a 200.
   */
  async function serveProcedure(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    url: URL,
    target: { schema: "chat" | "public"; name: string },
  ) {
    const wire = wireOf(req.headers.accept);
    res.setHeader("Cache-Control", "private, no-store");
    res.setHeader("X-Robots-Tag", "noindex, nofollow");
    if (req.method !== "POST") {
      return rpcFailure(res, wire, 405, {
        title: "Method not allowed",
        detail: "procedures are POSTed",
      });
    }
    const route = routeOf(target.name);
    if (!route || route.schema !== target.schema) {
      return rpcFailure(res, wire, 404, { title: "Not found", detail: "no such procedure" });
    }
    if (target.schema === "public") issuer?.notePublic(req);
    else if (refusedByIdentity(req, res, url)) return;
    const sent = (req.headers["content-type"] ?? "").split(";")[0]?.trim();
    if (sent && sent !== "application/json" && sent !== "application/cbor") {
      return rpcFailure(res, wire, 415, {
        title: "Unsupported Media Type",
        detail: "JSON or CBOR",
      });
    }
    let args: Record<string, unknown>;
    try {
      args = (decodeBody(await readBytes(req), req.headers["content-type"]) ?? {}) as Record<
        string,
        unknown
      >;
    } catch {
      return rpcFailure(res, wire, 400, {
        title: "Bad Request",
        detail: "the arguments are not readable",
      });
    }
    const port = (server.address() as { port: number } | null)?.port ?? 4010;
    // the procedure's arguments are the ones it names, typed as the schema types them (an unknown member is dropped)
    const { options, body } = forwardedRequest(route, conformArgs(route.name, args), {
      port,
      secret: rpcSecret,
      pass: (name) => {
        const v = req.headers[name];
        return typeof v === "string" ? v : undefined;
      },
      profile: verifiedProfile.get(req),
    });
    const inner = http.request(options);
    const sequence = (route.stream || route.file === true) && wantsSequence(req.headers.accept);
    inner.on("error", () => {
      if (!res.headersSent)
        rpcFailure(res, wire, 503, {
          title: "Unavailable",
          detail: "the handler is not reachable",
        });
      else res.end();
    });
    // a caller that goes away lets go of the handler (which ends a stream it was following)
    res.on("close", () => inner.destroy());
    inner.on("response", (answer) => {
      const status = answer.statusCode ?? 500;
      if (route.file === true && status >= 200 && status < 400) {
        // a file (ADR 0133): read whole, answered as a head and its pieces (or one redirect)
        const pieces: Buffer[] = [];
        answer.on("data", (c: Buffer) => pieces.push(c));
        answer.on("end", () => {
          const frames = fileFrames(status, answer.headers, Buffer.concat(pieces));
          if (!sequence) {
            res.writeHead(200, {
              "Content-Type": wire === "cbor" ? "application/cbor" : "application/json",
              "Cache-Control": "private, no-store",
            });
            return void res.end(encodeValue(frames, wire));
          }
          res.writeHead(200, {
            "Content-Type": CBOR_SEQ_TYPE,
            "Cache-Control": "private, no-store, no-transform",
            "X-Accel-Buffering": "no",
          });
          for (const frame of frames) res.write(encodeValue(frame, "cbor"));
          res.end();
        });
        return;
      }
      if (!(route.stream || route.file === true) || status >= 300) {
        const chunks: Buffer[] = [];
        answer.on("data", (c: Buffer) => chunks.push(c));
        answer.on("end", () => {
          const text = Buffer.concat(chunks).toString("utf8");
          if (status >= 300) {
            let refused: unknown;
            try {
              refused = text ? JSON.parse(text) : {};
            } catch {
              refused = { title: text };
            }
            if ((route.stream || route.file === true) && sequence) {
              res.writeHead(200, {
                "Content-Type": CBOR_SEQ_TYPE,
                "Cache-Control": "private, no-store",
              });
              return void res.end(errorItem(rpcError(status, refused)));
            }
            return rpcFailure(res, wire, status, refused);
          }
          res.writeHead(200, {
            "Content-Type": wire === "cbor" ? "application/cbor" : "application/json",
            "Cache-Control": "private, no-store",
          });
          res.end(encodeValue(text ? JSON.parse(text) : {}, wire));
        });
        return;
      }
      const frames = new SseFrames();
      if (!sequence) {
        // read to the end and answer one array, which a caller that does not stream (curl) can read
        const items: unknown[] = [];
        answer.on("data", (c: Buffer) => items.push(...frames.push(c)));
        answer.on("end", () => {
          res.writeHead(200, {
            "Content-Type": wire === "cbor" ? "application/cbor" : "application/json",
            "Cache-Control": "private, no-store",
          });
          res.end(encodeValue(items, wire));
        });
        return;
      }
      res.writeHead(200, {
        "Content-Type": CBOR_SEQ_TYPE,
        "Cache-Control": "private, no-store, no-transform",
        "X-Accel-Buffering": "no",
      });
      res.flushHeaders();
      answer.on("data", (c: Buffer) => {
        for (const frame of frames.push(c)) res.write(encodeValue(frame, "cbor"));
      });
      answer.on("end", () => res.end());
      answer.on("error", () => res.end());
    });
    inner.end(body);
  }

  async function handle(req: http.IncomingMessage, res: http.ServerResponse) {
    const url = new URL(req.url ?? "/", "http://mock");
    const method = req.method ?? "GET";
    const path = url.pathname;

    if (path === "/healthz" || path === "/readyz") return void res.writeHead(200).end("ok");
    const origin = req.headers.origin;
    if (
      typeof origin === "string" &&
      options.corsOrigins?.includes(origin) &&
      (path.startsWith("/api/") || path.startsWith("/rpc/") || path.startsWith("/public/rpc/"))
    ) {
      res.setHeader("Access-Control-Allow-Origin", origin);
      res.setHeader("Vary", "Origin");
      res.setHeader("Access-Control-Expose-Headers", "www-authenticate, date, content-disposition");
      // a preflight is answered before identity, as the orchestrator's is
      if (method === "OPTIONS" && req.headers["access-control-request-method"]) {
        res.setHeader("Access-Control-Allow-Methods", "GET, HEAD, POST, PUT, PATCH, DELETE");
        res.setHeader(
          "Access-Control-Allow-Headers",
          "authorization, content-type, accept, dpop, last-event-id, x-web-revision, x-client-version, cratestack-contract, x-cratestack-schema-sha",
        );
        res.setHeader("Access-Control-Max-Age", "600");
        return void res.writeHead(204).end();
      }
    }
    // The chat API is CrateStack RPC (ADR 0125): a procedure is forwarded to the handler of its old route (`rpc-front.ts`), and
    // that route, asked for as such, no longer exists. A request the front forwarded says so.
    const forwarded = req.headers[RPC_HEADER] === rpcSecret;
    const procedure = procedureOfPath(path);
    if (procedure) return serveProcedure(req, res, url, procedure);
    if (!forwarded && isOldApiPath(path) && path !== CALLBACK_PATH) {
      return problem(res, 404, "Not found", "this route was removed: the API is served as RPC");
    }
    // the issuer's own routes, in browser mode (mock/issuer.ts)
    if (issuer && (await issuer.handle(req, res, url))) return;
    if (path === "/__mock/reset" && method === "POST") {
      reset();
      return void res.writeHead(204).end();
    }
    // Test hooks: cut every open stream (the network went away; `?thread=` cuts that thread's only,
    // so that tests running in parallel against one mock do not cut each other's), cut the next
    // connect stream after `frames` frames, mid-group, or let a run that waits at a `release` step
    // go on (`?thread=`; 409 when that thread's run is not waiting, so a test cannot release nothing).
    // `POST /__mock/refuse-next-answer?thread=&code=&question=&detail=`: the next answer to that thread's question set is
    // refused with that 422, whatever it holds (the one refusal the web did not foresee); the one after is checked as usual.
    if (path === "/__mock/refuse-next-answer" && method === "POST") {
      const thread = url.searchParams.get("thread");
      const code = url.searchParams.get("code");
      const detail = url.searchParams.get("detail");
      if (!thread || !code || !detail)
        return problem(res, 400, "Bad request", "thread, code and detail are needed");
      const question = url.searchParams.get("question");
      refuseNext.set(thread, { code, detail, ...(question ? { question } : {}) });
      return void res.writeHead(204).end();
    }
    // `POST /__mock/erase-files?thread=`: the retention sweep erased that thread's files (ADR 0094, `retention.filesDays`): the log
    // still names them, and reading one is `410` `file_erased` (the procedure's client reads it as a not-found error with that code).
    if (path === "/__mock/erase-files" && method === "POST") {
      const thread = url.searchParams.get("thread");
      if (!thread) return problem(res, 400, "Bad request", "thread is needed");
      erasedFiles.add(thread);
      return void res.writeHead(204).end();
    }
    if (path === "/__mock/drop-streams" && method === "POST") {
      const only = url.searchParams.get("thread");
      for (const [id, set] of viewers) {
        if (only === null || id === only) for (const v of [...set]) closeViewer(v, true);
      }
      return void res.writeHead(204).end();
    }
    // A stream that dies without closing (ADR 0082, C3): the socket stays open and says nothing, which is
    // what a proxy, a phone radio or a dead NAT entry leaves behind. The viewers open now stop sending
    // their keepalive; a client that reconnects gets a new one, beating as usual. `?thread=` as above.
    if (path === "/__mock/silence-streams" && method === "POST") {
      const only = url.searchParams.get("thread");
      for (const [id, set] of viewers) {
        if (only === null || id === only) for (const v of [...set]) clearInterval(v.keepalive);
      }
      return void res.writeHead(204).end();
    }
    if (path === "/__mock/release" && method === "POST") {
      const held = url.searchParams.get("thread") ?? "";
      const run = runs.get(held);
      if (run?.release) {
        run.release();
        return void res.writeHead(204).end();
      }
      // the starts of a thread that wait (`sessionStarts=hold`, mock/sessions.ts) come to their outcome
      if (sessions.release(held) > 0) return void res.writeHead(204).end();
      return problem(res, 409, "Not held", "no run of that thread is waiting");
    }
    // History (ADR 0059), for the tests of the web, each for one thread (`thread=<id>`, so tests that run side by side do not
    // spend each other's): `POST /__mock/history-fail?times=<n>&status=<code>` fails the next n requests,
    // `POST /__mock/history-delay?ms=<n>` holds each one back, and `GET /__mock/history-calls` lists the queries the page
    // was asked with, in order.
    if (
      (path === "/__mock/history-fail" || path === "/__mock/history-delay") &&
      method === "POST"
    ) {
      const thread = url.searchParams.get("thread");
      if (!thread) return problem(res, 400, "Bad Request", "thread is required");
      if (path === "/__mock/history-fail") {
        historyFails.set(thread, {
          left: Math.max(0, Number.parseInt(url.searchParams.get("times") ?? "1", 10) || 0),
          status: Number.parseInt(url.searchParams.get("status") ?? "503", 10) || 503,
        });
      } else {
        historyDelays.set(
          thread,
          Math.max(0, Number.parseInt(url.searchParams.get("ms") ?? "0", 10) || 0),
        );
      }
      return void res.writeHead(204).end();
    }
    if (path === "/__mock/history-calls" && method === "GET") {
      return sendJson(res, 200, historyCalls.get(url.searchParams.get("thread") ?? "") ?? []);
    }
    if (path === "/__mock/cut-next-connect" && method === "POST") {
      cutNextConnectAfter = Number(url.searchParams.get("frames") ?? 0) || 0;
      return void res.writeHead(204).end();
    }
    // The registry as a test sets it (per session, see above): `?down=true` makes it unreachable,
    // a body adds an agent.
    const session = url.searchParams.get("session") ?? "default";
    if (issuer?.hooks(req, res, url, session)) return;
    if (path === "/__mock/registry" && method === "POST") {
      registryOf(session).down = url.searchParams.get("down") === "true";
      return void res.writeHead(204).end();
    }
    // What a test sets for its own session, each only when it is given: `?showDescriptions=false`
    // (`ui.showDescriptions`), `?languages=en-GB,fr-FR` (`ui.languages`, ADR 0085: a comma-separated list of
    // the tags this client sends; anything else is a 400), and `?me=admin` (who the session is, `PROFILES`: `user`, `admin`,
    // `read-only`, `no-access`; 400 for another name), `?sharing=public` (the deployment's cap on
    // sharing, ADR 0040: `disabled`, `internal` (the default), `public`; `GET /api/me` says it as
    // `sharing` for a role that holds `thread.share`), `?signedIn=false` (no identity: every route
    // but the public ones is a 401) and `?stale=true` (a token that has run out: a 401 on every route
    // but the public ones until `GET /oauth2/userinfo` refreshes it), `?minClient=2.0.0` (the lowest application version the
    // deployment serves, `server.minClientVersion`: a client that states less in `X-Client-Version`, or nothing, is a 426
    // `client_update_required` on every route but the public ones; `none` takes it off), `?maxTier=plan|edits|auto|bypass|none` (the
    // cap of the session's roles on the access tier, over the profile's, ADR 0061), and `?user=<e-mail>` (the
    // session is a person of its own with the profile's roles: a list that no other test writes to).
    if (path === "/__mock/config" && method === "POST") {
      const state = registryOf(session);
      const shown = url.searchParams.get("showDescriptions");
      const languages = url.searchParams.get("languages");
      const history = url.searchParams.get("history");
      const who = url.searchParams.get("me");
      const cap = url.searchParams.get("sharing");
      const signedIn = url.searchParams.get("signedIn");
      const stale = url.searchParams.get("stale");
      const minClient = url.searchParams.get("minClient");
      const maxTier = url.searchParams.get("maxTier");
      const maxNetwork = url.searchParams.get("maxNetworkTier");
      // the subagents (ADR 0072, mock/sessions.ts): `sessions=off` takes the offer off the card, `sessions=unreadable` makes the card unreadable (a 503), `sessions=blocked` the person's agent blocked (a start is a 500 `agent_blocked`),
      // `sessions=on` puts the default back; `sessionStarts=open|refuse|hold` is how a person's starts end; `sessionsNoted=<n>` the most a thread notes
      const offer = url.searchParams.get("sessions");
      const starts = url.searchParams.get("sessionStarts");
      const noted = url.searchParams.get("sessionsNoted");
      if (
        offer !== null &&
        offer !== "on" &&
        offer !== "off" &&
        offer !== "unreadable" &&
        offer !== "blocked"
      ) {
        return problem(res, 400, "Bad Request", "sessions is one of on, off, unreadable, blocked");
      }
      if (starts !== null && !["open", "refuse", "hold"].includes(starts)) {
        return problem(res, 400, "Bad Request", "sessionStarts is one of open, refuse, hold");
      }
      if (noted !== null && !/^[1-9]\d{0,5}$/.test(noted)) {
        return problem(res, 400, "Bad Request", "sessionsNoted is a whole number from 1");
      }
      if (maxTier !== null && maxTier !== "none" && !TIERS.some((t) => t === maxTier)) {
        return problem(res, 400, "Bad Request", `maxTier is one of ${TIERS.join(", ")}, none`);
      }
      if (
        maxNetwork !== null &&
        maxNetwork !== "none" &&
        !NETWORK_TIERS.some((t) => t === maxNetwork)
      ) {
        return problem(
          res,
          400,
          "Bad Request",
          `maxNetworkTier is one of ${NETWORK_TIERS.join(", ")}, none`,
        );
      }
      const named = url.searchParams.get("user")?.trim().toLowerCase();
      if (named !== undefined && !/^[^\s@]+@[^\s@]+$/.test(named)) {
        return problem(res, 400, "Bad Request", "user is an e-mail address");
      }
      if (who !== null && !isProfileName(who)) {
        return problem(res, 400, "Bad Request", `me is one of ${Object.keys(PROFILES).join(", ")}`);
      }
      if (cap !== null && !["disabled", "internal", "public"].includes(cap)) {
        return problem(res, 400, "Bad Request", "sharing is one of disabled, internal, public");
      }
      if (
        minClient !== null &&
        minClient !== "none" &&
        !/^\d{1,9}(\.\d{1,9}){0,3}$/.test(minClient)
      ) {
        return problem(
          res,
          400,
          "Bad Request",
          "minClient is a dotted version such as 2.0.0, or none",
        );
      }
      if (
        languages !== null &&
        (!languages.split(",").every((tag) => isInterfaceTag(tag)) ||
          languages.split(",").length > 32)
      ) {
        return problem(
          res,
          400,
          "Bad Request",
          "languages is a comma-separated list of 1 to 32 language tags an interface offers",
        );
      }
      if (minClient !== null) state.minClient = minClient === "none" ? null : minClient;
      if (cap !== null) state.sharing = cap as Sharing;
      if (offer !== null) {
        state.sessions.offer =
          offer === "off"
            ? null
            : offer === "unreadable" || offer === "blocked"
              ? offer
              : newSessionsConfig().offer;
      }
      if (starts !== null) state.sessions.starts = starts as SessionsConfig["starts"];
      if (noted !== null) state.sessions.noted = Number(noted);
      if (maxTier !== null) state.maxTier = TIERS.find((t) => t === maxTier) ?? null;
      if (maxNetwork !== null) {
        state.maxNetworkTier = NETWORK_TIERS.find((t) => t === maxNetwork) ?? null;
      }
      if (signedIn !== null) state.signedIn = signedIn !== "false";
      if (stale !== null) state.stale = stale === "true";
      if (shown !== null) state.showDescriptions = shown !== "false";
      if (languages !== null) state.languages = languages.split(",");
      if (history !== null) {
        if (!["off", "on", "windowed"].includes(history)) {
          return problem(res, 400, "Bad Request", "history is one of off, on, windowed");
        }
        // `off`: no `ui.history`, as an orchestrator without the route; `on`: served, the web replays the log;
        // `windowed`: served, and the web opens a thread from its history
        if (history === "off") state.history = null;
        else {
          const turns = (name: string, was: number): number => {
            const raw = url.searchParams.get(name);
            return raw === null ? was : Math.max(1, Number.parseInt(raw, 10) || was);
          };
          const was = state.history ?? {
            initialTurns: 12,
            pageTurns: 20,
            maxTurns: DEFAULT_LIMITS.maxTurns,
            maxPageBytes: DEFAULT_LIMITS.maxPageBytes,
            windowed: true,
          };
          state.history = {
            initialTurns: turns("initialTurns", was.initialTurns),
            pageTurns: turns("pageTurns", was.pageTurns),
            maxTurns: turns("maxTurns", was.maxTurns),
            maxPageBytes: turns("maxPageBytes", was.maxPageBytes),
            windowed: history === "windowed",
          };
        }
      }
      if (who !== null) state.me = who as ProfileName;
      if (named !== undefined) state.user = named;
      return void res.writeHead(204).end();
    }
    // A stand-in for the edge's own routes (oauth2-proxy, behind the same origin in a deployment), for the page's
    // sign-in and its refresh (web/README.md "Signing in again"). `GET /oauth2/userinfo` answers a session with 200
    // and refreshes a stale one, answers none with 401 (what oauth2-proxy does for a session it cannot load);
    // `GET /oauth2/start?rd=<path>` signs the session in (the issuer approves anybody) and sends the browser to `rd`,
    // a path of this origin as oauth2-proxy requires; `GET /oauth2/sign_out?rd=<path>` ends the session (oauth2-proxy
    // clears its cookie and, with `--backend-logout-url`, the issuer's session) and sends the browser to `rd`.
    // `GET /__mock/edge?session=` says what they did.
    if (path === "/oauth2/userinfo" && method === "GET") {
      const state = registryOf(sessionOf(req));
      res.setHeader("Cache-Control", "no-store");
      if (!state.signedIn) {
        res.writeHead(401, { "Content-Type": "text/plain; charset=utf-8" });
        return void res.end("Unauthorized\n");
      }
      if (state.stale) {
        state.stale = false;
        state.edge.refreshes += 1;
      }
      return sendJson(res, 200, { user: meOf(req).user, email: meOf(req).user });
    }
    if (path === "/oauth2/start" && method === "GET") {
      const state = registryOf(sessionOf(req));
      state.signedIn = true;
      state.stale = false;
      state.edge.signIns += 1;
      const rd = url.searchParams.get("rd") ?? "/";
      res.writeHead(302, {
        Location: /^\/(?!\/)/.test(rd) ? rd : "/",
        "Cache-Control": "no-store",
      });
      return void res.end();
    }
    if (path === "/oauth2/sign_out" && method === "GET") {
      const state = registryOf(sessionOf(req));
      state.signedIn = false;
      state.edge.signOuts += 1;
      const rd = url.searchParams.get("rd") ?? "/";
      res.writeHead(302, {
        Location: /^\/(?!\/)/.test(rd) ? rd : "/",
        "Cache-Control": "no-store",
      });
      return void res.end();
    }
    if (path === "/__mock/edge" && method === "GET") {
      const state = registryOf(session);
      return sendJson(res, 200, { signedIn: state.signedIn, stale: state.stale, ...state.edge });
    }
    // The person a thread belongs to, as a test says it (a thread is made by the session that runs
    // into it, so this is how a thread of someone else gets into the list): `?thread=<id>&owner=<e-mail>`.
    if (path === "/__mock/owner" && method === "POST") {
      const thread = threads.get(url.searchParams.get("thread") ?? "");
      const owner = url.searchParams.get("owner")?.trim().toLowerCase();
      if (!thread || !owner) return problem(res, 404, "Not found", "no such thread, or no owner");
      thread.owner = owner;
      return void res.writeHead(204).end();
    }
    // `POST /__mock/team-thread`: a team's thread of the session's person, with a hand-off that waits for them (ADR 0074): a lead and
    // coders `a` and `b`, the lead's hand-off to both (`proposal` 1, a note, the timers' seconds), and the thread blocked on it. The
    // body, all optional: `{ note, to: [member], autoAfter, expiresAfter, members: [name], checkpoint: "<reason>", said: "<words>" }`. With `checkpoint`
    // the lead's checkpoint waits instead of the hand-off. The answer is `{threadId, proposal}`, and `checkpoint` (1) for a checkpoint.
    // Nothing of the mock writes these events by itself, as nothing of the orchestrator does yet.
    if (path === "/__mock/team-thread" && method === "POST") {
      const asked = (await readBody(req)) ?? {};
      const seed = seedTeamThread(meOf(req).user, asked as Record<string, unknown>);
      if ("error" in seed) return problem(res, 400, "Bad Request", seed.error);
      return sendJson(res, 201, seed);
    }
    // A finished thread of `?turns=<n>` turns (1 to 2000, default 200) made at once: for measuring what it costs to open a
    // long conversation. It belongs to the session's person; the answer is `{threadId, turns, lastSeq}`. Every turn is
    // the person's message and what the coder did (`longThreadTurn`), one minute after the one before.
    if (path === "/__mock/long-thread" && method === "POST") {
      const turns = Number(url.searchParams.get("turns") ?? 200);
      if (!Number.isInteger(turns) || turns < 1 || turns > 2000) {
        return problem(res, 400, "Bad Request", "turns is a whole number from 1 to 2000");
      }
      const owner = meOf(req).user;
      const started = Date.now() - turns * 60_000;
      const created: Thread = {
        id: uuidv7(started),
        owner,
        title: "Fix the redirect loop after signing in",
        target: { agentId: "adam" },
        state: "done",
        createdAt: new Date(started).toISOString(),
        updatedAt: new Date(started).toISOString(),
        lastSeq: 0,
      };
      addThread(created);
      events.set(created.id, []);
      const person: Actor = { type: "user", name: owner };
      const orchestrator: Actor = { type: "system", name: "orchestrator" };
      for (let n = 1; n <= turns; n++) {
        const turn = longThreadTurn(n);
        const first = events.get(created.id)?.length ?? 0;
        append(created.id, "user_message", person, {
          text: turn.text,
          messageId: `long-${n}`,
          runId: `long-run-${n}`,
        });
        if (n > 1) append(created.id, "job_started", orchestrator, { job: n });
        for (const step of turn.steps) {
          if (!("kind" in step)) continue;
          const actor = step.system ? orchestrator : agentActor(created);
          append(created.id, step.kind, actor, step.data);
        }
        // the turns are a minute apart, as they would be over a working day
        const at = new Date(started + n * 60_000).toISOString();
        for (const e of (events.get(created.id) ?? []).slice(first)) e.at = at;
      }
      setState(created, "done");
      created.updatedAt = new Date().toISOString();
      return sendJson(res, 201, {
        threadId: created.id,
        turns,
        lastSeq: events.get(created.id)?.length ?? 0,
      });
    }
    // The events a thread holds now happened `seconds` earlier (their `at` moves back), so that what comes
    // after is dated later by that much: `?thread=<id>&seconds=<n>`. A test that shows a message's real
    // time needs two messages that were not sent in the same second.
    if (path === "/__mock/age" && method === "POST") {
      const log = events.get(url.searchParams.get("thread") ?? "");
      const seconds = Number(url.searchParams.get("seconds"));
      if (!log || !Number.isFinite(seconds) || seconds <= 0) {
        return problem(
          res,
          404,
          "Not found",
          "no such thread, or seconds is not a positive number",
        );
      }
      for (const e of log) e.at = new Date(Date.parse(e.at) - seconds * 1000).toISOString();
      return void res.writeHead(204).end();
    }
    // A thread that is shared as it was when the deployment let it be (a test cannot get there through
    // `PUT …/share` once the cap is lowered): `?thread=<id>&visibility=internal|public`.
    if (path === "/__mock/share" && method === "POST") {
      const thread = threads.get(url.searchParams.get("thread") ?? "");
      const visibility = url.searchParams.get("visibility");
      if (!thread || (visibility !== "internal" && visibility !== "public")) {
        return problem(
          res,
          404,
          "Not found",
          "no such thread, or visibility is not internal or public",
        );
      }
      const now = new Date().toISOString();
      shares.set(thread.id, { visibility, token: newToken(), sharedAt: now });
      append(
        thread.id,
        "thread_shared",
        { type: "user", name: thread.owner },
        shareEventData(thread.id),
      );
      endStaleViewers(thread.id);
      return sendJson(res, 200, { token: shares.get(thread.id)?.token });
    }
    // The MCP servers the deployment offers, as a test sets them for its own session: the body is the
    // whole list (a JSON array of `ToolServer`s, in the deployment's order). It is taken as it is,
    // an icon that is a URL included, so that a test can show the screen never fetches one.
    if (path === "/__mock/tool-servers" && method === "POST") {
      const list = await readJson(req);
      if (!Array.isArray(list)) return problem(res, 400, "Bad Request", "the body is an array");
      registryOf(session).toolServers = list as ToolServer[];
      return void res.writeHead(204).end();
    }
    // What the card of an agent lists under `access-tier/v1`, as a test sets it for its own session:
    // `{ agent, params }`, where `params` is taken as given (a malformed one is a card that lists
    // nothing), `"unreadable"` is a card that cannot be read when a message is sent, and `null` takes
    // the listing away. An agent nobody set lists nothing.
    if (path === "/__mock/tiers" && method === "POST") {
      const body = await readJson(req);
      if (!isRecord(body) || typeof body.agent !== "string" || !("params" in body)) {
        return problem(res, 400, "Bad Request", "the body is { agent, params }");
      }
      const tiers = registryOf(session).tiers;
      if (body.params === null) tiers.delete(body.agent);
      else tiers.set(body.agent, body.params);
      return void res.writeHead(204).end();
    }
    // What the card of an agent lists under `network-tier/v1` (ADR 0062), as `/__mock/tiers` does it.
    if (path === "/__mock/network-tiers" && method === "POST") {
      const body = await readJson(req);
      if (!isRecord(body) || typeof body.agent !== "string" || !("params" in body)) {
        return problem(res, 400, "Bad Request", "the body is { agent, params }");
      }
      const tiers = registryOf(session).networkTiers;
      if (body.params === null) tiers.delete(body.agent);
      else tiers.set(body.agent, body.params);
      return void res.writeHead(204).end();
    }
    // What the card of an agent lists under `commands/v1` (ADR 0079), as a test sets it for its own
    // session: `{ agent, params }`, where `params` is taken as given (a malformed one is a card that
    // lists nothing), and `null` takes the listing away. An agent nobody set lists no command.
    if (path === "/__mock/commands" && method === "POST") {
      const body = await readJson(req);
      if (!isRecord(body) || typeof body.agent !== "string" || !("params" in body)) {
        return problem(res, 400, "Bad Request", "the body is { agent, params }");
      }
      const commands = registryOf(session).commands;
      if (body.params === null) commands.delete(body.agent);
      else commands.set(body.agent, body.params);
      return void res.writeHead(204).end();
    }
    if (path === "/__mock/platform" && method === "POST") {
      const of = url.searchParams.has("session") ? session : sessionOf(req);
      configurePlatform(platformOf(of), await readJson(req));
      return void res.writeHead(204).end();
    }
    if (path.startsWith("/v1/")) {
      const of = sessionOf(req);
      const registry = registryOf(of);
      const signedIn = issuer
        ? issuer.verifyApi(req, url).ok
        : registry.signedIn && !registry.stale;
      return handlePlatform(req, res, path, platformOf(of), signedIn);
    }
    // What `GET /api/me/usage` answers for this session (ADR 0065): `{ "<YYYY-MM>": MyUsage, "*": MyUsage }`, the body
    // taken whole (see `my-usage.ts`); a month it names none for is an empty, complete one.
    if (path === "/__mock/my-usage" && method === "POST") {
      const answers = parseAnswers(await readJson(req));
      if (!answers) {
        return problem(
          res,
          400,
          "Bad Request",
          "the body is an object of `YYYY-MM` (or `*`) to MyUsage",
        );
      }
      registryOf(url.searchParams.has("session") ? session : sessionOf(req)).myUsage = answers;
      return void res.writeHead(204).end();
    }
    // What `GET /api/me/usage/breakdown` answers for this session: `{ "<day|kind|conversation|agent>": MyUsageBreakdown }`,
    // the body taken whole; a cut it names none for has no group.
    if (path === "/__mock/my-usage-breakdown" && method === "POST") {
      const answers = parseBreakdowns(await readJson(req));
      if (!answers) {
        return problem(
          res,
          400,
          "Bad Request",
          "the body is an object of `day`, `kind`, `conversation` or `agent` to MyUsageBreakdown",
        );
      }
      registryOf(url.searchParams.has("session") ? session : sessionOf(req)).myUsageBreakdown =
        answers;
      return void res.writeHead(204).end();
    }
    // The person's own MCP servers (ADR 0046) as a test sets the deployment's rules for its own session: `enabled`,
    // `credentials`, `issuer`, `denyHosts`, `authorize` and `mark` (see `user-tools.ts`).
    // Prompts "of somebody else" for the session's library (ADR 0070): a list of `{name, title, description?, body, variables?,
    // audience}`; the session's roles decide which it sees. 400 for one the rules refuse, with the reason.
    if (path === "/__mock/prompts/shared" && method === "POST") {
      const refusal = addShared(
        registryOf(url.searchParams.has("session") ? session : sessionOf(req)).prompts,
        await readBody(req),
        new Date(),
      );
      if (refusal) return problem(res, 400, "Bad Request", refusal);
      return void res.writeHead(204).end();
    }
    // The session's schedules (issue #414), as a test sets them: `{ enabled?: false, items?: [{ agent, prompt, timetable, id?,
    // createdAt?, nextDue?, lastFired?, threadId?, credential?, state?, stoppedReason?, stoppedAt?, lastRefusal?, lastRefusalAt? }] }`. Nothing fires by itself: `POST /__mock/schedules/fire?id=<schedule>`
    // is a firing (the first one makes the thread, whose message has `origin: "schedule"`), and answers `{ threadId }`.
    if (path === "/__mock/schedules" && method === "POST") {
      const shelf = registryOf(
        url.searchParams.has("session") ? session : sessionOf(req),
      ).schedules;
      const body = (await readJson(req).catch(() => undefined)) as
        | { enabled?: boolean; items?: unknown[] }
        | undefined;
      if (!body || typeof body !== "object")
        return problem(res, 400, "Bad Request", "the body is a JSON object");
      if (body.enabled === false) shelf.enabled = false;
      for (const item of body.items ?? []) {
        if (!addSchedule(shelf, item, new Date())) {
          return problem(res, 400, "Bad Request", "an item is `{agent, prompt, timetable}`");
        }
      }
      return void res.writeHead(204).end();
    }
    // The session's team presets (ADR 0074), as a test sets them: `{ enabled?: false, items?: [{ name, title, lead, members, charter,
    // maxHandoffs, pushTokens, id?, revision?, updatedAt? }] }`. `enabled: false` is a deployment without presets: the routes are a 404 and
    // `GET /api/config` has no `teams`.
    if (path === "/__mock/teams" && method === "POST") {
      const shelf = registryOf(url.searchParams.has("session") ? session : sessionOf(req)).teams;
      const body = (await readJson(req).catch(() => undefined)) as
        | { enabled?: boolean; items?: unknown[] }
        | undefined;
      if (!body || typeof body !== "object")
        return problem(res, 400, "Bad Request", "the body is a JSON object");
      if (body.enabled === false) shelf.enabled = false;
      for (const item of body.items ?? []) {
        if (!addTeam(shelf, item, new Date())) {
          return problem(
            res,
            400,
            "Bad Request",
            "an item is a team: its input, and optionally `id`, `revision`",
          );
        }
      }
      return void res.writeHead(204).end();
    }
    if (path === "/__mock/schedules/fire" && method === "POST") {
      const shelf = registryOf(sessionOf(req)).schedules;
      const schedule = shelf.items.find((x) => x.id === url.searchParams.get("id"));
      if (!schedule) return problem(res, 404, "Not Found");
      const now = new Date();
      let threadId = schedule.threadId;
      if (!threadId) {
        const owner = meOf(req).user;
        const created: Thread = {
          id: uuidv7(now.getTime()),
          owner,
          title: schedule.prompt.slice(0, 60),
          target: { agentId: schedule.agent },
          state: "done",
          createdAt: now.toISOString(),
          updatedAt: now.toISOString(),
          lastSeq: 0,
        };
        addThread(created);
        events.set(created.id, []);
        threadId = created.id;
      }
      const thread = threads.get(threadId);
      if (!thread) return problem(res, 404, "Not Found", "the schedule's thread is gone");
      append(
        thread.id,
        "user_message",
        { type: "user", name: thread.owner },
        {
          text: schedule.prompt,
          messageId: `sched-${now.getTime()}`,
          runId: `sched-run-${now.getTime()}`,
          origin: "schedule",
        },
      );
      append(thread.id, "agent_message", agentActor(thread), {
        messageId: nextMessageId(),
        final: true,
        text: "Done: this is the answer to the scheduled prompt.",
      });
      setState(thread, "done");
      fireSchedule(shelf, schedule.id, thread.id, now);
      return sendJson(res, 200, { threadId: thread.id });
    }
    if (path === "/__mock/links" && method === "POST") {
      const refusal = configureLinks(
        registryOf(url.searchParams.has("session") ? session : sessionOf(req)).links,
        await readJson(req).catch(() => undefined),
      );
      if (refusal) return problem(res, 400, "Bad Request", refusal);
      return void res.writeHead(204).end();
    }
    if (path === "/__mock/devices" && method === "POST") {
      const refusal = configureDevices(
        registryOf(url.searchParams.has("session") ? session : sessionOf(req)).devices,
        await readJson(req).catch(() => undefined),
      );
      if (refusal) return problem(res, 400, "Bad Request", refusal);
      return void res.writeHead(204).end();
    }
    // The session's memory (ADR 0091, slice M1), off by default as the orchestrator is without a `memory` section: `{ enabled?,
    // down?, others? }`. `others` is how many notes of somebody else exist: never listed, a 404 to edit, a 204 to delete.
    if (path === "/__mock/memory" && method === "POST") {
      const refusal = configureMemory(
        registryOf(url.searchParams.has("session") ? session : sessionOf(req)).memory,
        await readJson(req).catch(() => undefined),
      );
      if (refusal) return problem(res, 400, "Bad Request", refusal);
      return void res.writeHead(204).end();
    }
    if (path === "/__mock/api-keys" && method === "POST") {
      const refusal = configureApiKeys(
        registryOf(url.searchParams.has("session") ? session : sessionOf(req)).apiKeys,
        await readJson(req).catch(() => undefined),
      );
      if (refusal) return problem(res, 400, "Bad Request", refusal);
      return void res.writeHead(204).end();
    }
    if (path === "/__mock/user-tools" && method === "POST") {
      const refusal = configureUserTools(
        registryOf(url.searchParams.has("session") ? session : sessionOf(req)).userTools,
        await readJson(req).catch(() => undefined),
      );
      if (refusal) return problem(res, 400, "Bad Request", refusal);
      return void res.writeHead(204).end();
    }
    // A stand-in for the authorization server's consent page: the browser of the person is sent here by `authorizeUrl`,
    // and on to the callback as the real one would (`?decline=1`: the person said no).
    if (path === "/__mock/oauth/approve" && method === "GET") {
      const state = url.searchParams.get("state") ?? "";
      const issuer = [...registries.values()].find((r) => r.userTools.flows.has(state))?.userTools
        .config.issuer;
      res.writeHead(302, {
        Location: approvalRedirect(
          state,
          issuer ?? "https://auth.mock-issuer.example",
          url.searchParams.get("decline") === "1",
        ),
        "Cache-Control": "no-store",
        "Referrer-Policy": "no-referrer",
      });
      return void res.end();
    }
    if (path === "/__mock/account" && method === "POST") {
      const refusal = configureAccount(
        registryOf(url.searchParams.has("session") ? session : sessionOf(req)).account,
        await readBody(req),
      );
      if (refusal) return problem(res, 400, "Bad Request", refusal);
      return void res.writeHead(204).end();
    }
    // A stand-in for GitHub's consent page (ADR 0064): the browser of the person is sent here by `authorizeUrl`, and back to the
    // client's page with a `code` and the `state`, as the real one would. `?code=` picks what GitHub gave (`links.ts` lists the
    // codes that reach each refusal); `?deny=1`: the person said no, and GitHub sends `error=access_denied` and no code.
    if (path === "/__mock/github/authorize" && method === "GET") {
      const state = url.searchParams.get("state") ?? "";
      let back: URL;
      try {
        back = new URL(url.searchParams.get("redirect_uri") ?? "");
      } catch {
        return problem(res, 400, "Bad Request", "redirect_uri is a URL");
      }
      if (url.searchParams.get("deny") === "1") back.searchParams.set("error", "access_denied");
      else back.searchParams.set("code", url.searchParams.get("code") ?? "mock-code");
      back.searchParams.set("state", state);
      res.writeHead(302, {
        Location: back.toString(),
        "Cache-Control": "no-store",
        "Referrer-Policy": "no-referrer",
      });
      return void res.end();
    }
    if (path === "/__mock/registry/agents" && method === "POST") {
      const agent = (await readJson(req)) as Agent;
      registryOf(session).agents.push({ ...agent, source: "registry" });
      return void res.writeHead(204).end();
    }
    // A session that is not signed in (`?signedIn=false`): every route but the public ones is the 401
    // the edge's identity layer gives (the public routes are outside it, ADR 0040)
    const publicRoute =
      path.startsWith("/api/public/") || path.startsWith("/agui/public/") || path === CALLBACK_PATH;
    // which kind of deployment this is (ADR 0054, decision 7): the issuer the web signs in at, or none
    if (path === "/api/public/auth" && method === "GET") {
      res.setHeader("Cache-Control", "no-store");
      return issuer
        ? sendJson(res, 200, issuer.publicConfig)
        : problem(res, 404, "Not found", "this deployment has no sign-in of its own");
    }
    if (issuer && publicRoute) issuer.notePublic(req);
    if ((path.startsWith("/api/") || path.startsWith("/agui/")) && !publicRoute) {
      if (forwarded) {
        // the identity layer ran on the procedure's own request (`serveProcedure`)
        const profile = req.headers[PROFILE_HEADER];
        if (typeof profile === "string") tokenProfiles.set(req, profile as ProfileName);
      } else if (refusedByIdentity(req, res, url)) return;
    }
    // a share link, read (ADR 0040): the thread, its files and its stream, for a signed-in reader
    // and, outside the identity layer, for anybody
    const shared =
      /^\/(api|agui)\/(public\/)?shared\/([^/]+)(?:\/(connect|history|artifacts\/([^/]+)))?$/.exec(
        path,
      );
    if (shared && method === "GET") {
      const what = shared[4];
      // `/api/…/shared/<token>` and `…/artifacts/<sha>` are the API's, `/agui/…/connect` is the stream and
      // `/agui/…/history` a page of it
      if ((shared[1] === "agui") !== (what === "connect" || what === "history")) {
        return problem(res, 404, "Not found");
      }
      return readShared(req, res, url, {
        reader: shared[2] ? "public" : "internal",
        token: decodeURIComponent(shared[3] ?? ""),
        stream: what === "connect",
        history: what === "history",
        ...(what?.startsWith("artifacts/") ? { sha256: decodeURIComponent(shared[5] ?? "") } : {}),
      });
    }
    // `finishUserToolAuthorization` (ADR 0046): outside the identity layer, the person found by the `state` alone.
    if (path === CALLBACK_PATH) {
      const found = (state: string) => {
        for (const r of registries.values()) {
          const flow = r.userTools.flows.get(state);
          if (flow) return { tools: r.userTools, flow };
        }
        return undefined;
      };
      return reply(res, finishAuthorization(found, method, url.searchParams, Date.now()));
    }
    // `GET /api/me` (`getMe`, ADR 0033): who the session is and what its roles let it do; the one
    // route that answers a person whose roles grant nothing. Every other route of the APIs refuses
    // such a person (`no_access`).
    if (path === "/api/me" && method === "GET") return sendJson(res, 200, meOf(req));
    // `GET /api/me/usage` (`getMyUsage`, ADR 0065): the caller's own month. No permission gates it, so a person whose roles
    // grant nothing reads their own too, and there is no `owner`: it, like any other key, is a 400. Never cached (`sendJson`).
    if (path === "/api/me/usage" && method === "GET") {
      const asked = readQuery(url.searchParams);
      if ("error" in asked) return problem(res, 400, "Bad Request", asked.error);
      return sendJson(res, 200, answerFor(registryOf(sessionOf(req)).myUsage, asked.month));
    }
    // `GET /api/me/usage/breakdown` (`getMyUsageBreakdown`): the same month cut one way; the same rules (own data, no role).
    if (path === "/api/me/usage/breakdown" && method === "GET") {
      const asked = readBreakdownQuery(url.searchParams);
      if ("error" in asked) return problem(res, 400, "Bad Request", asked.error);
      return sendJson(res, 200, breakdownFor(registryOf(sessionOf(req)).myUsageBreakdown, asked));
    }
    if (
      (path.startsWith("/api/") || path.startsWith("/agui/")) &&
      meOf(req).permissions.length === 0
    ) {
      return problem(
        res,
        403,
        "Forbidden",
        "your roles do not grant access to this API",
        "no_access",
      );
    }
    // Erasing the caller's own account (ADR 0098): `account.delete`, the account named is the caller's, a confirmation, no job.
    const accountPath = /^\/api\/accounts\/([^/]+)$/.exec(path);
    if (accountPath && method === "DELETE") {
      return eraseAccount(
        req,
        res,
        decodeURIComponent(accountPath[1] ?? ""),
        url.searchParams.get("confirm"),
      );
    }
    // A person's links to external accounts (ADR 0064): `account.link` to start, no permission to list, complete or unlink.
    if (path === "/api/me/links" || path.startsWith("/api/me/links/")) {
      const links = registryOf(sessionOf(req)).links;
      if (path === "/api/me/links" && method === "GET") return reply(res, listMyLinks(links));
      if (path === "/api/me/links/github" && method === "POST") {
        const port = (server.address() as { port: number } | null)?.port ?? 4010;
        return reply(
          res,
          startGithubLink(
            links,
            holds(meOf(req), "account.link"),
            await readBody(req),
            `http://127.0.0.1:${port}`,
            Date.now(),
          ),
        );
      }
      if (path === "/api/me/links/github/complete" && method === "POST") {
        return reply(res, completeGithubLink(links, await readBody(req), Date.now()));
      }
      if (path === "/api/me/links/github" && method === "DELETE") {
        return reply(res, deleteGithubLink(links, url.searchParams.get("force") === "true"));
      }
    }
    // A person's push devices (ADR 0077): `thread.read` for each call.
    if (path === "/api/me/devices" || path.startsWith("/api/me/devices/")) {
      const devices = registryOf(sessionOf(req)).devices;
      const may = holds(meOf(req), "thread.read");
      if (path === "/api/me/devices" && method === "GET")
        return reply(res, listMyDevices(devices, may));
      if (path === "/api/me/devices" && method === "POST") {
        return reply(res, registerDevice(devices, may, await readBody(req)));
      }
      const device = /^\/api\/me\/devices\/([^/]+)$/.exec(path);
      if (device && method === "DELETE") {
        return reply(res, deleteDevice(devices, may, decodeURIComponent(device[1] ?? "")));
      }
      const test = /^\/api\/me\/devices\/([^/]+)\/test$/.exec(path);
      if (test && method === "POST") {
        return reply(res, sendTestPush(devices, may, decodeURIComponent(test[1] ?? "")));
      }
    }
    // The person's notification settings and a thread's own level (ADR 0077, slice N3d).
    if (path === "/api/me/notification-settings") {
      const devices = registryOf(sessionOf(req)).devices;
      const may = holds(meOf(req), "thread.read");
      if (method === "GET") return reply(res, getNotificationSettings(devices, may));
      if (method === "PUT") {
        return reply(res, putNotificationSettings(devices, may, await readBody(req)));
      }
    }
    if (/^\/api\/me\/notifications\/[^/]+$/.test(path) && method === "GET") {
      const devices = registryOf(sessionOf(req)).devices;
      return reply(res, getNotification(devices, holds(meOf(req), "thread.read")));
    }
    const threadNotifications = /^\/api\/threads\/([^/]+)\/notifications$/.exec(path);
    if (threadNotifications && (method === "GET" || method === "PUT")) {
      const devices = registryOf(sessionOf(req)).devices;
      const may = holds(meOf(req), "thread.read");
      const id = decodeURIComponent(threadNotifications[1] ?? "");
      // the permission and the deployment come before the thread, as in the orchestrator
      if (may && devices.config.enabled && !owned(req, res, id)) return;
      return reply(
        res,
        method === "GET"
          ? getThreadNotifications(devices, may, id)
          : putThreadNotifications(devices, may, id, await readBody(req)),
      );
    }
    // The sign-up gate (issue #295): the mock models a deployment with no `signup` section, so each of the four
    // procedures is a 404 `signup_disabled`, as the orchestrator answers it.
    if (
      path === "/api/admin/invitations" ||
      path.startsWith("/api/admin/invitations/") ||
      path === "/api/me/invitation"
    ) {
      return reply(res, {
        status: 404,
        type: "application/problem+json",
        body: {
          title: "Not found",
          status: 404,
          detail: "sign-up is not gated on this deployment",
          code: "signup_disabled",
        },
      });
    }
    // The kill switch (issue #295): the mock models a deployment with no `killSwitch` section, so each of the three
    // procedures is a 404 `kill_switch_disabled`, as the orchestrator answers it.
    if (path === "/api/admin/blocks" || path === "/api/admin/blocks/lift") {
      return reply(res, {
        status: 404,
        type: "application/problem+json",
        body: {
          title: "Not found",
          status: 404,
          detail: "the kill switch is not on in this deployment",
          code: "kill_switch_disabled",
        },
      });
    }
    // The limit profiles (issue #282): the mock models a deployment with no `limits` section, so each of the three
    // procedures is a 404 `limits_disabled`, as the orchestrator answers it.
    if (path.startsWith("/api/admin/limit-profiles")) {
      return reply(res, {
        status: 404,
        type: "application/problem+json",
        body: {
          title: "Not found",
          status: 404,
          detail: "limits are not on in this deployment",
          code: "limits_disabled",
        },
      });
    }
    // A person's own memory (ADR 0091, slice M1): the caller's data, so no permission; a 404 `memory_disabled` until a test turns it on.
    if (path === "/api/me/memories" || path.startsWith("/api/me/memories/")) {
      const shelf = registryOf(sessionOf(req)).memory;
      if (path === "/api/me/memories" && method === "GET") {
        return reply(
          res,
          listMyMemories(shelf, url.searchParams.get("limit"), url.searchParams.get("offset")),
        );
      }
      if (path === "/api/me/memories" && method === "POST") {
        return reply(res, createMyMemory(shelf, await readBody(req)));
      }
      const note = /^\/api\/me\/memories\/([^/]+)$/.exec(path);
      if (note && method === "PATCH") {
        return reply(
          res,
          editMyMemory(shelf, decodeURIComponent(note[1] ?? ""), await readBody(req)),
        );
      }
      if (note && method === "DELETE") {
        return reply(res, deleteMyMemory(shelf, decodeURIComponent(note[1] ?? "")));
      }
    }
    if (path === "/api/me/memory-settings") {
      const shelf = registryOf(sessionOf(req)).memory;
      if (method === "GET") return reply(res, getMyMemorySettings(shelf));
      if (method === "PUT") return reply(res, putMyMemorySettings(shelf, await readBody(req)));
    }
    // A person's API keys (ADR 0083): `apikey.create` to make one, `thread.read` to list and to revoke.
    if (path === "/api/me/api-keys" || path.startsWith("/api/me/api-keys/")) {
      const keys = registryOf(sessionOf(req)).apiKeys;
      const me = meOf(req);
      const may = holds(me, "thread.read");
      if (path === "/api/me/api-keys" && method === "GET")
        return reply(res, listMyApiKeys(keys, may));
      if (path === "/api/me/api-keys" && method === "POST") {
        return reply(
          res,
          createApiKey(
            keys,
            me.permissions.map((p) => p.permission),
            await readBody(req),
          ),
        );
      }
      const key = /^\/api\/me\/api-keys\/([^/]+)$/.exec(path);
      if (key && method === "DELETE") {
        return reply(res, revokeApiKey(keys, may, decodeURIComponent(key[1] ?? "")));
      }
    }
    // People's own MCP servers (ADR 0046): `tools.user.add` for a change, no permission to read or to delete.
    if (path === "/api/user-tool-servers" && (method === "GET" || method === "POST")) {
      const tools = registryOf(sessionOf(req)).userTools;
      const can = holds(meOf(req), "tools.user.add");
      return reply(
        res,
        method === "GET"
          ? listUserToolServers(tools, can)
          : createUserToolServer(tools, can, await readBody(req)),
      );
    }
    const own = /^\/api\/user-tool-servers\/(u-[a-z0-9]{10})(\/authorize)?$/.exec(path);
    if (own) {
      const tools = registryOf(sessionOf(req)).userTools;
      const can = holds(meOf(req), "tools.user.add");
      const id = own[1] ?? "";
      if (!own[2] && method === "PATCH") {
        return reply(res, updateUserToolServer(tools, can, id, await readBody(req)));
      }
      if (!own[2] && method === "DELETE") {
        return reply(
          res,
          deleteUserToolServer(tools, id, url.searchParams.get("revision") ?? undefined),
        );
      }
      if (own[2] && method === "POST") {
        const port = (server.address() as { port: number } | null)?.port ?? 4010;
        return reply(
          res,
          authorizeUserToolServer(tools, can, id, `http://127.0.0.1:${port}`, Date.now()),
        );
      }
    }
    // A person's prompt library (ADR 0070): no permission to own prompts, `prompts.share` to share one (`prompts.ts`).
    if (path === "/api/prompts" || path.startsWith("/api/prompts/")) {
      const me = meOf(req);
      const raw = await readBytes(req);
      let body: string;
      try {
        body = new TextDecoder("utf-8", { fatal: true }).decode(raw);
      } catch {
        body = "\u0000"; // not UTF-8: not JSON, but the media type is judged first
      }
      const answered = handlePrompts(
        registryOf(sessionOf(req)).prompts,
        { roles: me.roles, canShare: holds(me, "prompts.share") },
        {
          method,
          rest: path.slice("/api/prompts".length),
          search: url.searchParams,
          contentType: req.headers["content-type"],
          body,
        },
        new Date(),
      );
      if (answered) return reply(res, answered);
    }
    // A person's schedules (issue #414): `thread.write` and `agent.invoke` to make one, nothing to read or delete (`schedules.ts`).
    if (path === "/api/schedules" || path.startsWith("/api/schedules/")) {
      const me = meOf(req);
      const raw = await readBytes(req);
      let body: unknown;
      try {
        body = raw.length === 0 ? undefined : JSON.parse(raw.toString("utf8"));
      } catch {
        body = undefined;
      }
      const answered = handleSchedules(
        registryOf(sessionOf(req)).schedules,
        {
          agents: holds(me, "agent.invoke") ? listedAgents(req).map((a) => a.id) : [],
          canWrite: holds(me, "thread.write"),
        },
        {
          method,
          rest: path.slice("/api/schedules".length),
          search: url.searchParams,
          body,
        },
        new Date(),
      );
      if (answered) return reply(res, answered);
    }
    // A person's team presets (ADR 0074, docs/api/teams-v1.md): their owner's alone (`teams.ts`).
    if (path === "/api/teams" || path.startsWith("/api/teams/")) {
      const me = meOf(req);
      const raw = await readBytes(req);
      let body: unknown;
      try {
        body = raw.length === 0 ? undefined : JSON.parse(raw.toString("utf8"));
      } catch {
        body = undefined;
      }
      const answered = handleTeams(
        registryOf(sessionOf(req)).teams,
        { agents: holds(me, "agent.invoke") ? listedAgents(req).map((a) => a.id) : [] },
        {
          method,
          rest: path.slice("/api/teams".length),
          search: url.searchParams,
          contentType: req.headers["content-type"],
          body,
        },
        new Date(),
      );
      if (answered) return reply(res, answered);
    }
    if (path === "/api/agents" && method === "GET") {
      if (!holds(meOf(req), "agent.read")) return forbid(res, "agent.read");
      return sendJson(res, 200, listedAgents(req));
    }
    // `GET /api/config` (`getConfig`, ADR 0034): the public subset, every `ui` key with its value
    if (path === "/api/config" && method === "GET") {
      const { showDescriptions, history, languages, teams } = registryOf(sessionOf(req));
      return sendJson(res, 200, {
        // the capability: this server serves `searchThreads` (ADR 0068)
        search: { maxQueryLength: MAX_QUERY_LENGTH, maxTerms: MAX_TERMS },
        // the capability: this server serves the prompt library (ADR 0070)
        prompts: {
          limit: MAX_PROMPTS,
          maxVariables: PROMPT_MAX_VARIABLES,
          maxBodyBytes: PROMPT_MAX_BODY_BYTES,
          maxRenderedBytes: PROMPT_MAX_RENDERED_BYTES,
        },
        // the capability: this server serves team presets (ADR 0074); a deployment without them leaves it out
        ...(teams.enabled ? { teams: TEAMS_CONFIG } : {}),
        // whether people's own tool servers are on (ADR 0046): the routes are a 404 when not
        userToolServers: { enabled: registryOf(sessionOf(req)).userTools.config.enabled },
        // push (ADR 0077): the channels and the VAPID public key; a deployment that sends none leaves it out
        ...notificationsConfig(registryOf(sessionOf(req)).devices),
        ui: {
          showDescriptions,
          languages,
          ...(history
            ? {
                history: {
                  initialTurns: history.initialTurns,
                  pageTurns: history.pageTurns,
                  maxTurns: history.maxTurns,
                  projection: PROJECTION_VERSION,
                  windowed: history.windowed,
                },
              }
            : {}),
        },
      });
    }
    if (path === "/api/registry" && method === "GET") {
      if (!holds(meOf(req), "agent.read")) return forbid(res, "agent.read");
      return sendJson(res, 200, {
        sources: [
          { name: "static", status: "ok" },
          registryOf(sessionOf(req)).down
            ? { name: "platform", status: "unavailable", detail: REGISTRY_UNREACHABLE }
            : { name: "platform", status: "ok" },
        ],
      });
    }

    // `GET /api/tool-servers` (`listToolServers`, ADR 0024): what a person may attach, in the
    // deployment's order. It takes `thread.write`, as attaching does; never cached.
    if (path === "/api/tool-servers" && method === "GET") {
      if (!holds(meOf(req), "thread.write")) return forbid(res, "thread.write");
      const registry = registryOf(sessionOf(req));
      return sendJson(res, 200, [
        ...registry.toolServers,
        ...ownToolServers(registry.userTools, holds(meOf(req), "tools.user.add")),
      ]);
    }

    if (path === "/api/threads" && method === "GET") return listThreads(req, res, url);
    if (path === "/api/thread-changes" && method === "GET") return listThreadChanges(req, res);
    if (path === "/api/hook-threads" && method === "GET") return listHookThreads(req, res);
    if (path === "/api/search/threads" && method === "POST") return searchThreadsRoute(req, res);

    const run = /^\/agui\/agents\/([^/]+)$/.exec(path);
    if (run && method === "POST") return runAgent(req, res, decodeURIComponent(run[1] ?? ""));
    const caps = /^\/agui\/agents\/([^/]+)\/capabilities$/.exec(path);
    if (caps && method === "GET") return capabilities(req, res, decodeURIComponent(caps[1] ?? ""));
    const history = /^\/agui\/threads\/([^/]+)\/history$/.exec(path);
    if (history && method === "GET") {
      return historyOf(req, res, url, decodeURIComponent(history[1] ?? ""));
    }
    const connect = /^\/agui\/threads\/([^/]+)\/connect$/.exec(path);
    if (connect && method === "GET") {
      return connectThread(req, res, url, decodeURIComponent(connect[1] ?? ""));
    }

    // `POST /api/thread-imports?agentId=&title=` (`importThread`, `thread-import/v1`): the person's own export file
    // becomes a thread that is `done`, whose log holds one `thread_imported` and no message
    if (path === "/api/thread-imports" && method === "POST") {
      const me = meOf(req);
      if (!holds(me, "thread.write")) return forbid(res, "thread.write");
      const agentId = url.searchParams.get("agentId") ?? "";
      const configured = AGENTS.find((a) => a.id === agentId);
      if (!configured) return problem(res, 400, "Bad Request", "that agent is not listed");
      const declared = Number(req.headers["content-length"] ?? 0);
      if (declared > MAX_IMPORT_BYTES) {
        return problem(res, 413, "Payload Too Large", "the file is too large", "too_large");
      }
      const read = readExport(await readBytes(req));
      if (typeof read === "string") {
        return read === "too_large"
          ? problem(res, 413, "Payload Too Large", "the file is too large", "too_large")
          : problem(res, 400, "Bad Request", `the file is not an import: ${read}`);
      }
      const given = (url.searchParams.get("title") ?? "").trim();
      const title = given !== "" ? given : (read.title ?? "Imported conversation");
      const id = randomUUID();
      const now = new Date().toISOString();
      const created: Thread = {
        id,
        owner: me.user,
        title,
        target: { agentId: configured.id },
        state: "done",
        createdAt: now,
        updatedAt: now,
        lastSeq: 0,
      };
      addThread(created);
      append(id, "thread_imported", { type: "user", name: me.user }, {
        source: "export",
        title,
        turns: read.turns,
        ...(read.omitted > 0 ? { omitted: read.omitted } : {}),
        ...(read.cut > 0 ? { cut: read.cut } : {}),
        ...(read.truncated ? { truncated: true } : {}),
      } as unknown as Event["data"]);
      return sendJson(res, 200, {
        threadId: id,
        turns: read.turns.length,
        omitted: read.omitted,
        cut: read.cut,
        truncated: read.truncated,
      });
    }

    // `POST /api/threads/{id}/attachments` (`uploadAttachment`, docs/api/attachments/request.md): the person's file, kept by its hash;
    // the size is checked before anything is kept, and only the hash and what was kept come back
    const attachment = /^\/api\/threads\/([^/]+)\/attachments$/.exec(path);
    if (attachment && method === "POST") {
      const me = meOf(req);
      if (!holds(me, "thread.write")) return forbid(res, "thread.write");
      const thread = threads.get(decodeURIComponent(attachment[1] ?? ""));
      if (!thread || thread.owner !== me.user) return problem(res, 404, "Not found");
      const declared = Number(req.headers["content-length"] ?? 0);
      if (declared > MAX_UPLOAD_BYTES) {
        return problem(res, 400, "Bad Request", "over the limit of 10 MiB", "too_large");
      }
      const bytes = await readBytes(req);
      if (bytes.length > MAX_UPLOAD_BYTES) {
        return problem(res, 400, "Bad Request", "over the limit of 10 MiB", "too_large");
      }
      if (bytes.length === 0) {
        return problem(res, 400, "Bad Request", "an empty file is not kept", "empty_body");
      }
      const name = /filename="((?:[^"\\]|\\.)*)"/.exec(
        String(req.headers["content-disposition"] ?? ""),
      )?.[1];
      const kept = keepUpload(bytes, req.headers["content-type"], name?.replace(/\\(.)/g, "$1"));
      return sendJson(res, 200, {
        sha256: kept.sha256,
        size: kept.bytes.length,
        mediaType: kept.mimeType,
        filename: kept.filename,
        url: `/api/threads/${thread.id}/artifacts/${kept.sha256}`,
      });
    }

    // `GET /api/threads/{id}/artifacts` (`listThreadArtifacts`): the files the log names, by name, with their versions
    const artifactList = /^\/api\/threads\/([^/]+)\/artifacts$/.exec(path);
    if (artifactList && method === "GET") {
      const me = meOf(req);
      if (!holds(me, "artifact.read")) return forbid(res, "artifact.read");
      const thread = threads.get(decodeURIComponent(artifactList[1] ?? ""));
      if (!thread || thread.owner !== me.user) return problem(res, 404, "Not found");
      return sendJson(res, 200, {
        artifacts: foldArtifacts(events.get(thread.id) ?? []),
        truncated: false,
        filesErased: erasedFiles.has(thread.id),
      });
    }

    // `GET /api/threads/{id}/artifacts/{sha256}` (`getArtifact`, ADR 0032): a file of the thread
    const artifact = /^\/api\/threads\/([^/]+)\/artifacts\/([^/]+)$/.exec(path);
    if (artifact && method === "GET") {
      const me = meOf(req);
      if (!holds(me, "artifact.read")) return forbid(res, "artifact.read");
      const thread = threads.get(decodeURIComponent(artifact[1] ?? ""));
      const sha = decodeURIComponent(artifact[2] ?? "");
      const file = FILES.get(sha) ?? UPLOADED.get(sha);
      if (!thread || !file) return problem(res, 404, "Not found");
      if (thread.owner !== me.user) return problem(res, 404, "Not found");
      if (erasedFiles.has(thread.id)) {
        return problem(
          res,
          410,
          "Gone",
          "the file was erased: its thread was idle past the retention",
          "file_erased",
        );
      }
      const download = url.searchParams.get("download");
      if (download !== null && !["0", "1", "true", "false"].includes(download)) {
        return problem(res, 400, "Bad Request", "download must be 1");
      }
      res.writeHead(200, fileHeaders(file, download === "1" || download === "true"));
      return void res.end(file.bytes);
    }

    // the owner's share of a thread (ADR 0040): `shareThread`, `unshareThread`, `rotateThreadShare`
    const share = /^\/api\/threads\/([^/]+)\/share(\/rotate)?$/.exec(path);
    if (share) {
      const id = decodeURIComponent(share[1] ?? "");
      if (!share[2] && method === "PUT") return shareThread(req, res, id);
      if (!share[2] && method === "DELETE") return unshareThread(req, res, id);
      if (share[2] && method === "POST") return rotateShare(req, res, id);
      return problem(res, 404, "Not found");
    }

    // the owner's list (ADR 0042) and erasing a thread (ADR 0043)
    const arrangement = /^\/api\/threads\/([^/]+)\/rail$/.exec(path);
    if (arrangement) {
      if (method !== "PATCH") return problem(res, 404, "Not found");
      return arrangeThread(req, res, decodeURIComponent(arrangement[1] ?? ""));
    }
    const bare = /^\/api\/threads\/([^/]+)$/.exec(path);
    if (bare && method === "DELETE")
      return deleteThread(req, res, decodeURIComponent(bare[1] ?? ""));

    // the owner answers a team's hand-off that waits (ADR 0074, `handoffs.ts`)
    const handoffRoute = /^\/api\/threads\/([^/]+)\/handoffs\/([^/]+)$/.exec(path);
    if (handoffRoute) {
      if (method !== "POST") return problem(res, 404, "Not found");
      return answerHandoff(
        req,
        res,
        decodeURIComponent(handoffRoute[1] ?? ""),
        decodeURIComponent(handoffRoute[2] ?? ""),
      );
    }

    // the owner continues a team's checkpoint that waits (ADR 0074, `checkpoints.ts`)
    const checkpointRoute = /^\/api\/threads\/([^/]+)\/checkpoints\/([^/]+)$/.exec(path);
    if (checkpointRoute) {
      if (method !== "POST") return problem(res, 404, "Not found");
      return answerCheckpoint(
        req,
        res,
        decodeURIComponent(checkpointRoute[1] ?? ""),
        decodeURIComponent(checkpointRoute[2] ?? ""),
      );
    }

    // a person starts a helper session of a thread, or closes the one a child thread is (ADR 0072)
    const sessionRoute = /^\/api\/threads\/([^/]+)\/(sessions|session\/close)$/.exec(path);
    if (sessionRoute) {
      if (method !== "POST") return problem(res, 404, "Not found");
      const id = decodeURIComponent(sessionRoute[1] ?? "");
      return sessionRoute[2] === "sessions"
        ? sessions.start(req, res, id)
        : sessions.close(req, res, id);
    }

    const m = /^\/api\/threads\/([^/]+)(?:\/(cancel|export|fork|branches|tools|memory))?$/.exec(
      path,
    );
    if (m) {
      const id = decodeURIComponent(m[1] ?? "");
      const sub = m[2];
      // reading a thread takes `thread.read`; patching, cancelling and forking it take `thread.write`
      // over it (another's thread is a 404 for every role: ADR 0039)
      const acts =
        method === "PATCH" ||
        (method === "POST" && (sub === "cancel" || sub === "fork")) ||
        (method === "PUT" && (sub === "tools" || sub === "memory"));
      if (!acts && method !== "GET") return problem(res, 404, "Not found");
      const thread = accessible(req, res, id, acts);
      if (!thread) return;
      if (!sub && method === "GET") {
        return sendJson(res, 200, viewOf(thread, { cap: capOf(req), link: true }));
      }
      if (!sub && method === "PATCH") return patchThread(req, res, thread);
      if (sub === "cancel" && method === "POST") return cancel(res, thread);
      if (sub === "export" && method === "GET") return exportThread(req, res, thread);
      if (sub === "fork" && method === "POST") return forkThread(req, res, thread);
      if (sub === "branches" && method === "GET") return listBranches(res, thread);
      if (sub === "tools" && method === "PUT") return putThreadTools(req, res, thread);
      if (sub === "memory" && method === "PUT") return putThreadMemory(req, res, thread);
    }
    return problem(res, 404, "Not found");
  }

  /**
   * `PATCH /api/threads/{id}` (`patchThread`): a person renames the thread or writes its description,
   * in any state. The body has `title` and/or `description` and nothing else, and both are checked
   * before either is written. A title is trimmed and one line of 1 to 200 characters; a description
   * is trimmed and one line of 0 to 500 characters, and an empty one clears it. Each is an event of
   * the person (`thread_titled`, `thread_described`, `source: user`) and final; the same title or
   * description again, once a person has written it, writes nothing.
   */
  async function patchThread(req: http.IncomingMessage, res: http.ServerResponse, thread: Thread) {
    let body: unknown;
    try {
      body = await readJson(req);
    } catch {
      return problem(res, 400, "Bad Request", "the body is not JSON");
    }
    if (!isRecord(body)) return problem(res, 400, "Bad Request", "the body must be an object");
    const unknown = Object.keys(body).find((k) => k !== "title" && k !== "description");
    if (unknown !== undefined) {
      return problem(res, 400, "Bad Request", `unknown member \`${unknown}\``);
    }
    if (body.title === undefined && body.description === undefined) {
      return problem(res, 400, "Bad Request", "`title` or `description` is required");
    }
    let title: string | undefined;
    if (body.title !== undefined) {
      if (typeof body.title !== "string") {
        return problem(res, 400, "Bad Request", "`title` must be a string");
      }
      title = body.title.trim();
      if (title === "") return problem(res, 400, "Bad Request", "the title is empty");
      if (/\p{Cc}/u.test(title)) {
        return problem(res, 400, "Bad Request", "the title has a control character");
      }
      if ([...title].length > 200) {
        return problem(res, 400, "Bad Request", "the title is longer than 200 characters");
      }
    }
    let description: string | undefined;
    if (body.description !== undefined) {
      if (typeof body.description !== "string") {
        return problem(res, 400, "Bad Request", "`description` must be a string");
      }
      description = body.description.trim();
      if (/\p{Cc}/u.test(description)) {
        return problem(res, 400, "Bad Request", "the description has a control character");
      }
      if ([...description].length > 500) {
        return problem(res, 400, "Bad Request", "the description is longer than 500 characters");
      }
    }
    if (title !== undefined) {
      const written = (events.get(thread.id) ?? []).some((e) => e.kind === "thread_titled");
      if (!(written && thread.title === title)) {
        thread.title = title;
        append(
          thread.id,
          "thread_titled",
          { type: "user", name: meOf(req).user },
          { title, source: "user" },
        );
      }
    }
    if (description !== undefined) {
      const same = (thread.description ?? "") === description && describedByPerson(thread.id);
      if (!same) {
        append(
          thread.id,
          "thread_described",
          { type: "user", name: meOf(req).user },
          { description, source: "user" },
        );
      }
    }
    return sendJson(res, 200, viewOf(thread, { cap: capOf(req), link: true }));
  }

  /** `GET /api/threads/{id}/export`: the thread, its job, its binding and its whole log, as a file. */
  function exportThread(req: http.IncomingMessage, res: http.ServerResponse, thread: Thread) {
    const view = viewOf(thread);
    // what the real server writes (ADR 0053): the web's revision is the caller's header when it is a plain
    // revision, `unknown` otherwise; the agents are the one the thread is bound to, whose card the mock never reads
    const header = req.headers["x-web-revision"];
    const web =
      typeof header === "string" && /^[A-Za-z0-9._+-]{1,64}$/.test(header) ? header : "unknown";
    const document: components["schemas"]["ThreadExport"] = {
      format: "another-agentic-system/thread-export",
      version: 1,
      exportedAt: new Date().toISOString(),
      thread: view,
      job: {
        number: (events.get(thread.id) ?? []).filter((e) => e.kind === "job_started").length + 1,
        attempt: view.job?.attempt ?? 1,
      },
      binding: { agentId: thread.target.agentId, contextId: thread.id },
      events: events.get(thread.id) ?? [],
      eventsTruncated: false,
      versions: {
        orchestrator: { version: "0.0.0-mock", revision: "unknown" },
        agents: [{ agent: thread.target.agentId, name: null, version: "unknown" }],
        web: { revision: web },
      },
    };
    res.writeHead(200, {
      "Content-Type": "application/json",
      "Content-Disposition": `attachment; filename="thread-${thread.id}.json"`,
      "Cache-Control": "no-store",
    });
    res.end(JSON.stringify(document, null, 2));
  }

  /**
   * `GET /api/thread-changes` (`listThreadChanges`): this mock keeps no count of changes, so every cursor is one it cannot go
   * on from. It answers `reset`, as the orchestrator does then, and a client reads its list.
   */
  function listThreadChanges(req: http.IncomingMessage, res: http.ServerResponse) {
    const me = meOf(req);
    if (!holds(me, "thread.read")) return forbid(res, "thread.read");
    sendJson(res, 200, { changed: [], removed: [], cursor: "mock", more: false, reset: true });
  }

  /**
   * `GET /api/hook-threads` (`listHookThreads`): the caller's own hook threads, the runs GitHub App webhooks started. This mock has
   * no webhook, so it lists none; the route is here so the table matches the orchestrator's.
   */
  function listHookThreads(req: http.IncomingMessage, res: http.ServerResponse) {
    const me = meOf(req);
    if (!holds(me, "thread.read")) return forbid(res, "thread.read");
    sendJson(res, 200, []);
  }

  /**
   * `GET /api/threads` (`listThreads`): the caller's own threads and nobody else's, for every role.
   * An `owner` parameter, whatever its value, is a 400 (ADR 0039: it was the administrators' way to
   * list another person's threads, or everyone's).
   */
  function listThreads(req: http.IncomingMessage, res: http.ServerResponse, url: URL) {
    const me = meOf(req);
    if (!holds(me, "thread.read")) return forbid(res, "thread.read");
    if (url.searchParams.has("owner")) {
      return problem(res, 400, "Bad Request", "owner is not supported (ADR 0039)");
    }
    const order = url.searchParams.get("order") ?? "recent";
    if (order !== "recent" && order !== "rail") {
      return problem(res, 400, "Bad Request", "`order` is `recent` or `rail`");
    }
    const archived = url.searchParams.get("archived") ?? "exclude";
    if (archived !== "exclude" && archived !== "only" && archived !== "include") {
      return problem(res, 400, "Bad Request", "`archived` is `exclude`, `only` or `include`");
    }
    const limit = Math.min(100, Math.max(1, Number(url.searchParams.get("limit") ?? 50) || 50));
    const before = url.searchParams.get("before");
    const edits = url.searchParams.get("branches") === "include";
    const cap = capOf(req);
    if (order === "rail") {
      const rows = railList(me.user, archived, edits, before, limit);
      return sendJson(
        res,
        200,
        rows.map((t) => viewOf(t, { cap, link: false })),
      );
    }
    let all = [...threads.values()].filter((t) => t.owner === me.user).reverse(); // newest first
    // an edit is a branch of a conversation the list already shows (`listBranches` finds it)
    if (!edits) all = all.filter((t) => !isEdit(t.id));
    all = all.filter((t) => {
      const archivedNow = railOf(t.id).archivedAt !== undefined;
      return archived === "include" || archivedNow === (archived === "only");
    });
    if (before) {
      const i = all.findIndex((t) => t.id === before);
      all = i >= 0 ? all.slice(i + 1) : [];
    }
    sendJson(
      res,
      200,
      all.slice(0, limit).map((t) => viewOf(t, { cap, link: false })),
    );
  }

  /**
   * `POST /api/search/threads` (`searchThreads`, ADR 0068): the caller's own threads and nobody else's, found by
   * `search.ts`, the second implementation of docs/api/thread-search-v1.md. A person searches in a burst of 20
   * and then twice a second (a token bucket, 429 with `Retry-After`).
   */
  const searchBuckets = new Map<string, { tokens: number; at: number }>();
  const SEARCH_BURST = 20;
  const SEARCH_REFILL_MS = 500;
  async function searchThreadsRoute(req: http.IncomingMessage, res: http.ServerResponse) {
    const me = meOf(req);
    const now = Date.now();
    // a session is a person here, so a test that searches a lot does not limit the next one
    const who = sessionOf(req);
    const bucket = searchBuckets.get(who) ?? { tokens: SEARCH_BURST, at: now };
    bucket.tokens = Math.min(SEARCH_BURST, bucket.tokens + (now - bucket.at) / SEARCH_REFILL_MS);
    bucket.at = now;
    searchBuckets.set(who, bucket);
    if (bucket.tokens < 1) {
      res.setHeader("Retry-After", "1");
      return problem(
        res,
        429,
        "Too Many Requests",
        "too many searches: try again shortly",
        "rate_limited",
      );
    }
    bucket.tokens -= 1;
    if (!holds(me, "thread.read")) return forbid(res, "thread.read");
    // the request as docs/api/thread-search-v1.md reads it: media type, shape, then (in `searchThreads`) the query, the limit, the
    // filters and the cursor, in that order
    const bytes = await readBytes(req);
    let raw: string;
    try {
      raw = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
    } catch {
      raw = "\u0000"; // not UTF-8: not JSON, but the media type is judged first
    }
    const read = readRequest(req.headers["content-type"], raw);
    if (!read.ok) {
      return read.status === 415
        ? problem(res, 415, "Unsupported Media Type", "the body is application/json")
        : problem(res, 400, "Bad Request", "the body is not a search request", "bad_request");
    }
    const mine: Searchable[] = [...threads.values()]
      .filter((t) => t.owner === me.user)
      .map((t) => ({
        id: t.id,
        title: t.title,
        description: t.description ?? null,
        archived: railOf(t.id).archivedAt !== undefined,
        edit: isEdit(t.id),
        ...(t.forkedFrom?.threadId !== undefined ? { copiedThrough: t.forkedFrom.seq } : {}),
        messages: searchableMessages(
          (events.get(t.id) ?? []).flatMap((e): LogEvent[] => {
            const data = e.data as Record<string, unknown>;
            if (e.kind !== "user_message" && e.kind !== "agent_message") return [];
            return [
              {
                seq: e.seq,
                at: e.at,
                kind: e.kind,
                text: typeof data.text === "string" ? data.text : "",
                ...(typeof data.messageId === "string" ? { messageId: data.messageId } : {}),
                ...(typeof data.final === "boolean" ? { final: data.final } : {}),
                ...(typeof data.purpose === "string" ? { purpose: data.purpose } : {}),
              },
            ];
          }),
        ),
      }));
    const found = searchThreads(mine, read.request);
    if (!found.ok) {
      const detail =
        found.code === "query_empty"
          ? "the query is empty"
          : found.code === "query_too_long"
            ? `the query is longer than ${MAX_QUERY_LENGTH} characters`
            : found.code === "bad_cursor"
              ? "not a cursor of this request"
              : "limit is 1 to 50";
      return problem(res, 400, "Bad Request", detail, found.code);
    }
    const cap = capOf(req);
    const { terms, results, next } = found.page;
    sendJson(res, 200, {
      query: { terms },
      results: results.map((h) => ({
        thread: viewOf(threads.get(h.id) as Thread, { cap, link: false }),
        rank: h.rank,
        hits: h.hits,
        messageHits: h.messageHits,
      })),
      ...(next !== undefined ? { next } : {}),
    });
  }

  /**
   * `PATCH /api/threads/{id}/rail` (`arrangeThread`, ADR 0042): pin, archive, eject or place a thread
   * in the caller's own list. A change of the row, written to no event: `version`, `updatedAt` and the
   * log do not move. Needs `thread.read` and the thread to be the caller's, not `thread.write`. The
   * server makes the rank from the anchor; a thread nested under another cannot be pinned or placed
   * (`nested_row`); an anchor that is gone, archived, nested, itself or another's is `bad_anchor`.
   */
  async function arrangeThread(req: http.IncomingMessage, res: http.ServerResponse, id: string) {
    const me = meOf(req);
    if (!holds(me, "thread.read")) return forbid(res, "thread.read");
    const thread = threads.get(id);
    if (!thread || thread.owner !== me.user) return problem(res, 404, "Thread not found");
    let body: unknown;
    try {
      body = await readJson(req);
    } catch {
      return problem(res, 400, "Bad Request", "the body is not JSON");
    }
    if (!isRecord(body)) return problem(res, 400, "Bad Request", "the body must be an object");
    const unknown = Object.keys(body).find(
      (k) => k !== "pinned" && k !== "archived" && k !== "nested" && k !== "place",
    );
    if (unknown !== undefined) {
      return problem(res, 400, "Bad Request", `unknown member \`${unknown}\``);
    }
    if (Object.keys(body).length === 0) {
      return problem(res, 400, "Bad Request", "at least one member is required");
    }
    for (const member of ["pinned", "archived", "nested"] as const) {
      if (body[member] !== undefined && typeof body[member] !== "boolean") {
        return problem(res, 400, "Bad Request", `\`${member}\` must be a boolean`);
      }
    }
    let slot: Slot | undefined;
    if (body.place !== undefined) {
      const place = body.place;
      const anchor = (v: unknown) => typeof v === "string" && THREAD_ID.test(v);
      if (place === "top") slot = "top";
      else if (isRecord(place) && Object.keys(place).length === 1 && anchor(place.before)) {
        slot = { before: place.before as string };
      } else if (isRecord(place) && Object.keys(place).length === 1 && anchor(place.after)) {
        slot = { after: place.after as string };
      } else {
        return problem(
          res,
          400,
          "Bad Request",
          "`place` is `top`, `{before: id}` or `{after: id}`",
        );
      }
    }
    if (body.nested === true) {
      return problem(res, 422, "Unprocessable", "nesting a thread by moving it is not built");
    }
    const row = railOf(id);
    const nested = row.parent !== undefined;
    const unnest = body.nested === false && nested;
    if (nested && !unnest && (body.pinned === true || slot !== undefined)) {
      return problem(
        res,
        422,
        "Unprocessable",
        "a thread nested under another cannot be pinned or placed: eject it first",
        "nested_row",
      );
    }
    if (slot !== undefined && slot !== "top") {
      const anchorId = "before" in slot ? slot.before : slot.after;
      const anchor = threads.get(anchorId);
      const usable =
        anchorId !== id &&
        anchor !== undefined &&
        anchor.owner === me.user &&
        railOf(anchorId).parent === undefined &&
        railOf(anchorId).archivedAt === undefined &&
        !isEdit(anchorId);
      if (!usable) {
        return problem(
          res,
          422,
          "Unprocessable",
          "the thread to place it by is gone, archived, nested or not the caller's",
          "bad_anchor",
        );
      }
    }
    const wantPinned = typeof body.pinned === "boolean" ? body.pinned : row.pinned;
    const wantArchived =
      typeof body.archived === "boolean" ? body.archived : row.archivedAt !== undefined;
    const pinChanged = wantPinned !== row.pinned;
    const archiveChanged = wantArchived !== (row.archivedAt !== undefined);
    const inPlace = !pinChanged && !unnest;
    let place: Slot | undefined;
    if (slot !== undefined) place = inPlace && alreadyThere(thread, slot) ? undefined : slot;
    else if (pinChanged) place = "top";
    else if (unnest) place = afterBlock(thread);
    if (place !== undefined) row.rank = rankFor(me.user, id, place);
    if (pinChanged) row.pinned = wantPinned;
    if (archiveChanged) row.archivedAt = wantArchived ? ++archiveTick : undefined;
    if (unnest) row.parent = undefined;
    return sendJson(res, 200, viewOf(thread, { cap: capOf(req), link: true }));
  }

  /**
   * `DELETE /api/threads/{id}` (`deleteThread`, ADR 0043): erases the caller's thread and every thread made
   * from it by an edit. Needs `thread.delete` (not `thread.write`) and the thread to be the caller's.
   * A thread that works, or has an edit that works, is a 409 `thread_active` and nothing is deleted. A
   * fork is kept, whole, and a thread nested under the deleted one takes its place in the list.
   */
  function deleteThread(req: http.IncomingMessage, res: http.ServerResponse, id: string) {
    const me = meOf(req);
    if (!holds(me, "thread.delete")) return forbid(res, "thread.delete");
    const thread = threads.get(id);
    if (!thread || thread.owner !== me.user) return problem(res, 404, "Thread not found");
    const doomed = new Set([id]);
    for (let grew = true; grew; ) {
      grew = false;
      for (const [edit, link] of links) {
        if (link.kind === "edit" && doomed.has(link.parent) && !doomed.has(edit)) {
          doomed.add(edit);
          grew = true;
        }
      }
    }
    // the helper sessions of what goes are erased with it (ADR 0072); one that works refuses the delete
    for (const d of [...doomed]) for (const child of sessions.childrenOf(d)) doomed.add(child);
    if ([...doomed].some((d) => isActiveState(threads.get(d)?.state ?? "done"))) {
      return problem(
        res,
        409,
        "Conflict",
        "the thread is working: stop it, wait for it to end, then delete it",
        "thread_active",
      );
    }
    for (const other of threads.values()) {
      if (doomed.has(other.id)) continue;
      const row = railOf(other.id);
      // what was nested under a thread that goes takes its place, with its rank, its pin and its archive
      const parent =
        row.parent === undefined || !doomed.has(row.parent) ? undefined : rail.get(row.parent);
      if (parent) {
        row.parent = undefined;
        row.rank = parent.rank;
        row.pinned = parent.pinned;
        row.archivedAt = row.archivedAt ?? parent.archivedAt;
      }
      // a fork stands alone: it no longer says which thread it was made from
      if (other.forkedFrom?.threadId !== undefined && doomed.has(other.forkedFrom.threadId)) {
        other.forkedFrom = { seq: other.forkedFrom.seq, kind: other.forkedFrom.kind };
        links.delete(other.id);
      }
    }
    for (const gone of doomed) {
      clearTimeout(runs.get(gone)?.timer);
      for (const v of [...(viewers.get(gone) ?? [])]) closeViewer(v);
      viewers.delete(gone);
      writing.delete(gone);
      threads.delete(gone);
      events.delete(gone);
      shares.delete(gone);
      runs.delete(gone);
      gates.delete(gone);
      links.delete(gone);
      rail.delete(gone);
      sessions.forget(gone);
    }
    res.writeHead(204).end();
  }

  /**
   * `DELETE /api/accounts/{account}?confirm=` (`deleteAccount`, ADR 0098): erases everything the session holds of the
   * caller (their threads with the log, the files and the shares, their link, servers, prompts, schedules and teams) and
   * keeps the counts of their usage, without a name, for ninety days. The checks come first and touch nothing
   * (`account.ts`); a second call finds nothing left and is a 404.
   */
  function eraseAccount(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    accountKey: string,
    confirm: string | null,
  ) {
    const me = meOf(req);
    const registry = registryOf(sessionOf(req));
    const mine = [...threads.values()].filter((t) => t.owner === me.user);
    const refusal = refuseAccountErase(
      registry.account,
      {
        user: me.user,
        may: holds(me, "account.delete"),
        working: mine.filter((t) => isActiveState(t.state)).length,
        linked: registry.links.link !== null,
        githubDown: registry.links.config.githubDown,
      },
      accountKey,
      confirm,
    );
    if (refusal) return reply(res, refusal);
    const hadUsage = Object.keys(registry.myUsage).length > 0;
    const hadAny =
      mine.length > 0 ||
      hadUsage ||
      registry.links.link !== null ||
      registry.devices.items.some((d) => !d.foreign) ||
      registry.prompts.own.size > 0 ||
      registry.schedules.items.length > 0 ||
      registry.teams.items.length > 0 ||
      registry.userTools.servers.length > 0;
    if (!hadAny) return reply(res, nothingLeftOfAccount());
    const doomed = new Set(mine.map((t) => t.id));
    // what stood beside a thread of the caller's: forks of other people stand alone, as a delete of a thread leaves them
    for (const other of threads.values()) {
      if (doomed.has(other.id)) continue;
      if (other.forkedFrom?.threadId !== undefined && doomed.has(other.forkedFrom.threadId)) {
        other.forkedFrom = { seq: other.forkedFrom.seq, kind: other.forkedFrom.kind };
        links.delete(other.id);
      }
    }
    for (const gone of doomed) {
      clearTimeout(runs.get(gone)?.timer);
      for (const v of [...(viewers.get(gone) ?? [])]) closeViewer(v);
      viewers.delete(gone);
      writing.delete(gone);
      threads.delete(gone);
      events.delete(gone);
      shares.delete(gone);
      runs.delete(gone);
      gates.delete(gone);
      links.delete(gone);
      rail.delete(gone);
      sessions.forget(gone);
    }
    registry.links.link = null;
    registry.links.flows.clear();
    // the person's devices go with their sealed addresses; a device of "somebody else" stays
    registry.devices.items = registry.devices.items.filter((d) => d.foreign);
    // the person's own, and not what "somebody else" shared with them, nor the deployment's rules
    registry.prompts.own.clear();
    registry.schedules.items = [];
    registry.teams.items = [];
    registry.userTools.servers = [];
    registry.userTools.flows.clear();
    registry.myUsage = {};
    registry.myUsageBreakdown = {};
    return reply(res, accountErased(registry.account, doomed.size, hadUsage, Date.now()));
  }

  /** The thread `POST /__mock/team-thread` makes: the person's message, the team, the lead's hand-off and the block. */
  function seedTeamThread(
    owner: string,
    asked: Record<string, unknown>,
  ): { threadId: string; proposal: number; checkpoint?: number } | { error: string } {
    const members = Array.isArray(asked.members) ? asked.members : ["lead", "a", "b"];
    if (
      members.length < 2 ||
      members.length > 8 ||
      members.some((m) => typeof m !== "string" || !/^[A-Za-z0-9_-]{1,32}$/.test(m))
    ) {
      return { error: "members is two to eight member names" };
    }
    const names = members as string[];
    const lead = names[0] ?? "lead";
    const to = Array.isArray(asked.to) ? asked.to : names.slice(1, 3);
    if (
      to.length === 0 ||
      to.some((m) => typeof m !== "string" || m === lead || !names.includes(m))
    ) {
      return { error: "to is members of the team other than the lead" };
    }
    const now = Date.now();
    const created: Thread = {
      id: uuidv7(now),
      owner,
      title: "Build the parser and the command line",
      target: { agentId: "adam" },
      state: "queued",
      createdAt: new Date(now).toISOString(),
      updatedAt: new Date(now).toISOString(),
      lastSeq: 0,
    };
    addThread(created);
    events.set(created.id, []);
    const person: Actor = { type: "user", name: owner };
    const orchestrator: Actor = { type: "system", name: "orchestrator" };
    append(created.id, "user_message", person, {
      text: "build the parser and the command line",
      messageId: "team-1",
      runId: "team-run-1",
    });
    append(created.id, "team_formed", orchestrator, {
      lead,
      members: names.map((name) => ({
        name,
        agent: "adam",
        role: `the ${name}`,
      })),
    } as unknown as Event["data"]);
    append(created.id, "turn_started", orchestrator, { member: lead });
    // `{ said: "<words>" }`: the lead's turn says them before it hands off, so the thread draws the lead's turn with its member
    if (typeof asked.said === "string") {
      append(
        created.id,
        "agent_message",
        { type: "agent", name: "adam" },
        {
          messageId: "team-2",
          final: true,
          text: asked.said,
        },
      );
    }
    // `{ failed: "<reason>" }` ends the lead's turn as failed with the agent's reason (`null`: it sent none) and
    // settles the team as the orchestrator does, in place of the hand-off
    if (asked.failed !== undefined) {
      append(created.id, "turn_finished", { type: "agent", name: "adam" }, {
        member: lead,
        outcome: "failed",
        ...(typeof asked.failed === "string" ? { reason: asked.failed } : {}),
      } as unknown as Event["data"]);
      append(
        created.id,
        "agent_status",
        { type: "agent", name: "adam" },
        {
          status: "failed",
          detail: "A member of the team failed, and no other turn is running.",
        },
      );
      setState(created, "failed");
      append(created.id, "thread_state", orchestrator, { state: "failed" });
      return { threadId: created.id, proposal: 0 };
    }
    // `{ checkpoint: "<reason>" }` seeds a checkpoint of the lead that waits (ADR 0074 decision 11) in place of the hand-off
    if (typeof asked.checkpoint === "string") {
      append(created.id, "team_checkpoint", { type: "agent", name: "adam" }, {
        member: lead,
        reason: asked.checkpoint,
        checkpoint: 1,
      } as unknown as Event["data"]);
      setState(created, "blocked");
      append(created.id, "thread_state", orchestrator, { state: "blocked" });
      return { threadId: created.id, proposal: 0, checkpoint: 1 };
    }
    append(created.id, "handoff_proposed", { type: "agent", name: "adam" }, {
      from: lead,
      to,
      proposal: 1,
      ...(typeof asked.note === "string"
        ? { note: asked.note }
        : { note: "Take the parser and the command line, then report what you changed." }),
      ...(typeof asked.autoAfter === "number" ? { autoAfter: asked.autoAfter } : {}),
      expiresAfter: typeof asked.expiresAfter === "number" ? asked.expiresAfter : 1800,
    } as unknown as Event["data"]);
    setState(created, "blocked");
    append(created.id, "thread_state", orchestrator, { state: "blocked" });
    return { threadId: created.id, proposal: 1 };
  }

  /**
   * `POST /api/threads/{id}/handoffs/{n}` (`decideHandoff`, ADR 0074): the owner answers the hand-off that waits. The body and the
   * number are read first, as the route does, then the thread (another's is a 404), then the ledger the log gives (`handoffs.ts`).
   * An answer is `handoff_decided` by the caller, and `team_capped` by the orchestrator when a redirect goes over the cap.
   */
  async function answerHandoff(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    id: string,
    number: string,
  ) {
    if (!/^[0-9]{1,10}$/.test(number) || Number(number) > 0xffff_ffff) {
      return problem(res, 400, "Bad Request", "a hand-off number is a whole number", "bad_request");
    }
    const parsed = parseHandoffAnswer(await readBody(req));
    if ("refusal" in parsed) return reply(res, parsed.refusal);
    const thread = accessible(req, res, id, true);
    if (!thread) return;
    const taken = decideHandoff(events.get(thread.id) ?? [], Number(number), parsed);
    if ("refusal" in taken) return reply(res, taken.refusal);
    for (const e of taken.events) {
      append(
        thread.id,
        e.kind,
        e.by === "person"
          ? { type: "user", name: meOf(req).user }
          : { type: "system", name: "orchestrator" },
        e.data as Event["data"],
      );
    }
    // What the dispatcher slice will do, stood in for here so that a thread does not stay open for ever: the members that get the
    // hand-off start their turns and the thread works; a hand-off that does not go gives the floor back to the person.
    const orchestrator: Actor = { type: "system", name: "orchestrator" };
    if (taken.answer.to.length === 0) {
      // the floor is the person's and nothing ran to its end: the thread rests as `idle` (ADR 0074, 2026-12-15)
      setState(thread, "idle");
      append(thread.id, "thread_state", orchestrator, { state: "idle" });
    } else {
      for (const member of taken.answer.to) {
        append(thread.id, "turn_started", orchestrator, { member } as Event["data"]);
      }
      setState(thread, "working");
      append(thread.id, "thread_state", orchestrator, { state: "working" });
    }
    return reply(res, { status: 200, body: taken.answer });
  }

  /**
   * `POST /api/threads/{id}/checkpoints/{n}` (`decideCheckpoint`, ADR 0074): the owner continues the checkpoint that waits. The body
   * and the number are read first, as the route does, then the thread (another's is a 404), then the ledger the log gives
   * (`checkpoints.ts`). The answer is one `team_checkpoint` with a `decision`, by the caller, and it starts no turn: the floor is the
   * person's, so the thread is `idle`.
   */
  async function answerCheckpoint(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    id: string,
    number: string,
  ) {
    if (!/^[0-9]{1,10}$/.test(number) || Number(number) > 0xffff_ffff) {
      return problem(
        res,
        400,
        "Bad Request",
        "a checkpoint number is a whole number",
        "bad_request",
      );
    }
    const parsed = parseCheckpointAnswer(await readBody(req));
    if ("refusal" in parsed) return reply(res, parsed.refusal);
    const thread = accessible(req, res, id, true);
    if (!thread) return;
    const taken = decideCheckpoint(events.get(thread.id) ?? [], Number(number), parsed);
    if ("refusal" in taken) return reply(res, taken.refusal);
    for (const e of taken.events) {
      append(thread.id, e.kind, { type: "user", name: meOf(req).user }, e.data as Event["data"]);
    }
    if (thread.state === "blocked") {
      setState(thread, "idle");
      append(
        thread.id,
        "thread_state",
        { type: "system", name: "orchestrator" },
        { state: "idle" },
      );
    }
    return reply(res, { status: 200, body: taken.answer });
  }

  /** The 422 `child_thread`: what is never done to the thread of a helper session (a fork, a share). */
  const childThreadRefusal = (res: http.ServerResponse, what: string) =>
    problem(
      res,
      422,
      "Unprocessable",
      `the thread of a helper session is never ${what}: it is part of its parent's conversation`,
      "child_thread",
    );

  /**
   * `POST /api/threads/{id}/fork` (`forkThread`, ADR 0029): a new thread that begins as a copy of
   * this one. `{after}` copies to the end of the turn that holds that event (a finished job, `done`;
   * a turn that is still going on is a 409 `turn_open`), `{replace, text}` copies to just before a
   * message of the person and then holds the new message and the job it starts (an edit, a branch).
   * `target` says another agent; `id` makes a repeat of the request return the fork it made.
   */
  async function forkThread(req: http.IncomingMessage, res: http.ServerResponse, parent: Thread) {
    let body: unknown;
    try {
      body = await readJson(req);
    } catch {
      return problem(res, 400, "Bad Request", "the body is not JSON");
    }
    if (!isRecord(body)) return problem(res, 400, "Bad Request", "the body must be an object");
    const members = [
      "after",
      "replace",
      "text",
      "messageId",
      "target",
      "id",
      "tier",
      "networkTier",
    ];
    const extra = Object.keys(body).find((k) => !members.includes(k));
    if (extra !== undefined) return problem(res, 400, "Bad Request", `unknown member \`${extra}\``);
    const { after, replace, text, messageId, target, id } = body;
    // the access tier of the edit's message (ADR 0061), read as `forwardedProps["vymalo.tier"]` is
    const sentTier = readTierProp(body.tier);
    if ("detail" in sentTier) return problem(res, 400, "Bad Request", sentTier.detail);
    // and its network tier (ADR 0062), read as `forwardedProps["vymalo.networkTier"]` is
    const sentNetwork = readNetworkProp(body.networkTier);
    if ("detail" in sentNetwork) return problem(res, 400, "Bad Request", sentNetwork.detail);
    if ((after === undefined) === (replace === undefined)) {
      return problem(res, 400, "Bad Request", "exactly one of `after` and `replace`");
    }
    const point = after ?? replace;
    if (typeof point !== "number" || !Number.isInteger(point) || point < 1) {
      return problem(res, 400, "Bad Request", "`after` and `replace` are event numbers, from 1");
    }
    if (
      after !== undefined &&
      (text !== undefined ||
        messageId !== undefined ||
        sentTier.tier !== undefined ||
        sentNetwork.tier !== undefined)
    ) {
      return problem(
        res,
        400,
        "Bad Request",
        "`text`, `messageId`, `tier` and `networkTier` go with `replace`",
      );
    }
    if (replace !== undefined) {
      if (typeof text !== "string" || text === "") {
        return problem(res, 400, "Bad Request", "`replace` needs the new `text`");
      }
      if (text.length > 100_000) {
        return problem(res, 400, "Bad Request", "text must be 1 to 100000 characters");
      }
      if (messageId !== undefined && (typeof messageId !== "string" || messageId.length > 256)) {
        return problem(
          res,
          400,
          "Bad Request",
          "`messageId` is a string of at most 256 characters",
        );
      }
    }
    if (id !== undefined && (typeof id !== "string" || !UUID.test(id))) {
      return problem(res, 400, "Bad Request", "`id` must be a UUID");
    }
    // the thread of a helper session is one part of its parent's conversation, never forked (ADR 0072)
    if (parent.childOf !== undefined) return childThreadRefusal(res, "forked");

    let to: Thread["target"] = parent.target;
    if (target !== undefined) {
      if (!isRecord(target) || typeof target.agentId !== "string") {
        return problem(res, 400, "Bad Request", "`target` is {agentId, release?}");
      }
      const agent = findAgent(req, target.agentId);
      if (!agent) {
        if (registryOf(sessionOf(req)).down) {
          res.setHeader("Retry-After", "5");
          return problem(res, 503, "Service Unavailable", "the agent registry is unreachable");
        }
        return problem(res, 400, "Unknown agent", `No agent "${target.agentId}"`);
      }
      const release = target.release;
      if (release !== undefined) {
        if (typeof release !== "string" || !agent.releases) {
          return problem(res, 400, "Bad Request", `${agent.id} does not offer releases`);
        }
        const known =
          release in agent.releases.channels || (agent.releases.revisions ?? []).includes(release);
        if (!known) return problem(res, 400, "Unknown release", `No release "${release}"`);
      }
      to = { agentId: agent.id, ...(typeof release === "string" ? { release } : {}) };
    }

    if (!covers(meOf(req).agents.invoke, to.agentId)) {
      return forbid(res, "agent.invoke", to.agentId);
    }

    const forkId = typeof id === "string" ? id : randomUUID();
    const made = threads.get(forkId);
    if (made) {
      if (links.get(forkId)?.parent !== parent.id) {
        return problem(res, 409, "Conflict", "`id` is the id of another thread");
      }
      res.setHeader("Location", `/api/threads/${forkId}`);
      return sendJson(res, 200, viewOf(made));
    }

    const log = events.get(parent.id) ?? [];
    let cut: number;
    if (after !== undefined) {
      if (point > log.length) return problem(res, 422, "Unprocessable", "no such event");
      const next = log.find(
        (e) => e.seq > point && (e.kind === "user_message" || e.kind === "ui_action"),
      );
      if (next) cut = next.seq - 1;
      else if (isActiveState(parent.state)) {
        return problem(
          res,
          409,
          "Conflict",
          "the turn is still going on; try again when it has ended",
          "turn_open",
        );
      } else cut = log.length;
    } else {
      const replaced = log[point - 1];
      if (!replaced) return problem(res, 422, "Unprocessable", "no such event");
      if (replaced.kind !== "user_message") {
        return problem(res, 422, "Unprocessable", "that event is not a message of a person");
      }
      cut = point - 1;
    }

    // the edit's tier: the one it names, else the replaced message's, lowered to the cap and the card;
    // decided before anything is made
    let editTier: Tier | undefined;
    let editNetwork: NetworkTier | undefined;
    if (replace !== undefined) {
      const replacedTier = TIERS.find((t) => t === log[point - 1]?.data.tier);
      const resolved = tierOf(
        req,
        res,
        meOf(req),
        to.agentId,
        sentTier.tier,
        sentTier.tier === undefined ? replacedTier : undefined,
      );
      if (!resolved) return;
      editTier = resolved.tier;
      const replacedNetwork = NETWORK_TIERS.find((t) => t === log[point - 1]?.data.networkTier);
      const network = networkOf(
        req,
        res,
        meOf(req),
        to.agentId,
        sentNetwork.tier,
        sentNetwork.tier === undefined ? replacedNetwork : undefined,
      );
      if (!network) return;
      editNetwork = network.tier;
    }

    const kind = after !== undefined ? "fork" : "edit";
    const now = new Date().toISOString();
    const created: Thread = {
      id: forkId,
      owner: meOf(req).user,
      title: parent.title,
      ...(parent.description ? { description: parent.description } : {}),
      target: to,
      state: "done",
      createdAt: now,
      updatedAt: now,
      lastSeq: cut,
      forkedFrom: { threadId: parent.id, seq: cut, kind },
      // an edit or a fork of a temporary chat is one too (docs/api/temporary-chat-v1.md)
      ...(parent.temporary ? { temporary: true as const } : {}),
    };
    addThread(created, kind === "fork" ? railParentOfFork(parent) : undefined);
    events.set(
      forkId,
      log.slice(0, cut).map((e) => ({ ...e, threadId: forkId })),
    );
    links.set(forkId, { parent: parent.id, cut, kind });
    // the servers the copied log left attached stay (ADR 0024)
    const copied = [...attachedBy(events.get(forkId) ?? [])].sort();
    if (copied.length > 0) created.tools = copied;
    const gate = gates.get(parent.id);
    if (gate) gates.set(forkId, gate);
    const person: Actor = { type: "user", name: meOf(req).user };
    append(forkId, "thread_forked", person, {
      from: { threadId: parent.id, seq: cut },
      kind,
      title: parent.title,
      ...(parent.description ? { description: parent.description } : {}),
      target: to,
    });
    // ...minus those its agent may not use, which the fork's own log detaches, first
    const offered = new Set(offeredFor(req, to.agentId).map((t) => t.id));
    const kept = copied.filter((id) => offered.has(id));
    if (kept.length < copied.length) setTools(created, kept, person);
    // the same conversation with the same agent keeps its memory switch; one that goes to another agent is a new thread
    // (ADR 0091). The switch the copied log left is where it starts from.
    const switched = (events.get(forkId) ?? []).filter((e) => e.kind === "memory_switched").at(-1);
    if (switched?.data.on === true) created.memory = true;
    const memory =
      to.agentId === parent.target.agentId
        ? (parent.memory ?? false)
        : startsWithMemory(registryOf(sessionOf(req)).memory, to.agentId);
    setThreadMemory(created, memory && !created.temporary, {
      type: "system",
      name: "orchestrator",
    });
    if (kind === "edit" && typeof text === "string") {
      const message = append(forkId, "user_message", person, {
        text,
        messageId: typeof messageId === "string" ? messageId : `m-${randomUUID()}`,
        ...(editTier ? { tier: editTier } : {}),
        ...(editNetwork ? { networkTier: editNetwork } : {}),
      });
      const link = links.get(forkId);
      if (link) link.replacing = message.seq;
      const job = (events.get(forkId) ?? []).filter((e) => e.kind === "job_started").length + 2;
      append(forkId, "job_started", { type: "system", name: "orchestrator" }, { job });
      setState(created, "queued");
      const script = scriptFor(text);
      runs.set(forkId, { timer: undefined, pending: [], resume: script.resume });
      play(created, script.start);
    }
    res.setHeader("Location", `/api/threads/${forkId}`);
    return sendJson(res, 201, viewOf(created));
  }

  /**
   * `GET /api/threads/{id}/branches` (`listBranches`): the messages of this thread that have other
   * versions. The versions of a message are the thread that has the original and the threads made by
   * an edit of it, the edits of an edit included; everything of a thread up to its cut is its
   * parent's, and shows the parent's versions.
   */
  function listBranches(res: http.ServerResponse, thread: Thread) {
    /** The message of `t` at `s`, named by where it came from (the same name: the same message's versions). */
    const identity = (t: string, s: number): string => {
      const link = links.get(t);
      if (link?.kind === "edit") {
        if (s === link.replacing) return slot(t);
        if (s <= link.cut) return identity(link.parent, s);
      }
      return `${t}#${s}`;
    };
    /** The message an edit replaces, named like `identity`. */
    const slot = (t: string): string => {
      const link = links.get(t);
      return link ? identity(link.parent, link.cut + 1) : `${t}#0`;
    };
    /** The thread whose own message `s` of `t` is: `t`, or the ancestor it was copied from. */
    const owner = (t: string, s: number): string => {
      const link = links.get(t);
      return link?.kind === "edit" && s !== link.replacing && s <= link.cut
        ? owner(link.parent, s)
        : t;
    };
    const rootOf = (t: string): string => {
      const link = links.get(t);
      return link?.kind === "edit" ? rootOf(link.parent) : t;
    };
    const root = rootOf(thread.id);
    /** Every thread of the family (edits only), the root first, then in the order they were made. */
    const family = [...threads.keys()].filter((t) => rootOf(t) === root);
    /** The versions of the message `key` names: the original, then the edits in the order made. */
    const versions = (key: string) => {
      const out: { threadId: string; seq: number }[] = [];
      for (const t of family) {
        for (const e of events.get(t) ?? []) {
          if (e.kind === "user_message" && owner(t, e.seq) === t && identity(t, e.seq) === key) {
            out.push({ threadId: t, seq: e.seq });
          }
        }
      }
      return out;
    };
    const points = (events.get(thread.id) ?? []).flatMap((e) => {
      if (e.kind !== "user_message") return [];
      const siblings = versions(identity(thread.id, e.seq));
      if (siblings.length < 2) return [];
      const own = owner(thread.id, e.seq);
      return [
        {
          seq: e.seq,
          index: siblings.findIndex((v) => v.threadId === own),
          siblings: siblings.map((v) => ({
            threadId: v.threadId,
            seq: v.seq,
            title: threads.get(v.threadId)?.title ?? "",
          })),
        },
      ];
    });
    sendJson(res, 200, { root, points });
  }

  /**
   * The tier a message is written and sent under (ADR 0061, docs/api/access-tier-v1.md section 7): the
   * person's cap (`maxTier` of `GET /api/me`) and the live card of the agent that reads it decide, for a
   * tier the message names, one it continues (`inherited`) or none. Sends the problem (422, or 503 with
   * `Retry-After` when the card cannot be read) and returns undefined when one applies.
   */
  function tierOf(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    me: Me,
    agentId: string,
    named: Tier | undefined,
    inherited: Tier | undefined,
  ): { tier: Tier | undefined } | undefined {
    const resolved = resolveTier({
      agentId,
      cap: me.maxTier,
      card: registryOf(sessionOf(req)).tiers.get(agentId),
      named,
      inherited,
    });
    if ("status" in resolved) {
      if (resolved.status === 503) res.setHeader("Retry-After", "5");
      problem(
        res,
        resolved.status,
        resolved.status === 503 ? "Service Unavailable" : "Unprocessable",
        resolved.detail,
      );
      return undefined;
    }
    return { tier: resolved.tier };
  }

  /** The network tier a message is written and sent under (ADR 0062), decided as `tierOf` decides the other. */
  function networkOf(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    me: Me,
    agentId: string,
    named: NetworkTier | undefined,
    inherited: NetworkTier | undefined,
  ): { tier: NetworkTier | undefined } | undefined {
    const resolved = resolveNetworkTier({
      agentId,
      // a word of the contract: the schema has it as text (a name holds a hyphen)
      cap: NETWORK_TIERS.find((t) => t === me.maxNetworkTier),
      card: registryOf(sessionOf(req)).networkTiers.get(agentId),
      named,
      inherited,
    });
    if ("status" in resolved) {
      if (resolved.status === 503) res.setHeader("Retry-After", "5");
      const title = resolved.status === 503 ? "Service Unavailable" : "Unprocessable";
      problem(res, resolved.status, title, resolved.detail);
      return undefined;
    }
    return { tier: resolved.tier };
  }

  /** The network tier of the newest message of a person in the thread: the one its job is under. */
  function jobNetwork(threadId: string): NetworkTier | undefined {
    const last = [...(events.get(threadId) ?? [])].reverse().find((e) => e.kind === "user_message");
    const word = last?.data.networkTier;
    return NETWORK_TIERS.find((t) => t === word);
  }

  /** The tier of the newest message of a person in the thread: the tier its job is under. */
  function jobTier(threadId: string): Tier | undefined {
    const last = [...(events.get(threadId) ?? [])].reverse().find((e) => e.kind === "user_message");
    const word = last?.data.tier;
    return TIERS.find((t) => t === word);
  }

  /** The agent `agentId`, or the answer for one that is not listed: 503 while the registry is down. */
  function agentOrRefuse(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    agentId: string,
  ): Agent | undefined {
    const agent = findAgent(req, agentId);
    if (agent) return agent;
    if (registryOf(sessionOf(req)).down) {
      res.setHeader("Retry-After", "5");
      problem(res, 503, "Service Unavailable", "the agent registry is unreachable");
    } else {
      problem(res, 404, "Unknown agent", `No agent "${agentId}"`);
    }
    return undefined;
  }

  function capabilities(req: http.IncomingMessage, res: http.ServerResponse, agentId: string) {
    // the agents a person reads are the ones `agent.read` names: another is a 403, not a 404
    const me = meOf(req);
    if (!holds(me, "agent.read") || !covers(me.agents.read, agentId)) {
      return forbid(res, "agent.read", agentId);
    }
    const agent = agentOrRefuse(req, res, agentId);
    if (!agent) return;
    res.setHeader("Cache-Control", "no-store");
    // the card's tiers, only when well formed (a card that lists the extension badly does not list it),
    // with the person's cap on this agent beside them (the mock has one role: the same for every agent)
    const card = readOffer(registryOf(sessionOf(req)).tiers.get(agent.id));
    const offered = card && { ...card, ...(me.maxTier ? { maxTier: me.maxTier } : {}) };
    // the card's network tiers (ADR 0062), by the same rules
    const networks = readNetworkOffer(registryOf(sessionOf(req)).networkTiers.get(agent.id));
    const offeredNetworks = networks && {
      ...networks,
      ...(me.maxNetworkTier ? { maxNetworkTier: me.maxNetworkTier } : {}),
    };
    // the card's commands, only when well formed (a card that lists the extension badly does not list it)
    const commands = readCommands(registryOf(sessionOf(req)).commands.get(agent.id));
    // the helpers the agent runs as sessions, only when well formed (ADR 0072)
    const helpers = sessions.offerOf(req, agent.id);
    sendJson(res, 200, {
      identity: {
        name: agent.name,
        ...(agent.description ? { description: agent.description } : {}),
      },
      transport: { streaming: true, resumable: true },
      humanInTheLoop: { supported: true, interrupts: true },
      multiAgent: {
        supported: true,
        delegation: true,
        subagents: [
          { name: agent.id, ...(agent.description ? { description: agent.description } : {}) },
        ],
      },
      // the extensions of the orchestrator's own that the live card lists, by exact URI: the key is the signal
      ...(agent.releases ||
      THREAD_TOOLS_AGENTS.has(agent.id) ||
      STEER_AGENTS.has(agent.id) ||
      MENTIONS_AGENTS.has(agent.id) ||
      offered ||
      offeredNetworks ||
      helpers ||
      commands
        ? {
            custom: {
              ...(agent.releases ? { [RELEASE_CHANNELS_URI]: agent.releases } : {}),
              ...(offered ? { [TIER_URI]: offered } : {}),
              ...(offeredNetworks ? { [NETWORK_TIER_URI]: offeredNetworks } : {}),
              ...(commands ? { [COMMANDS_URI]: { commands } } : {}),
              ...(helpers ? { [CHILD_SESSIONS_URI]: helpers } : {}),
              ...(THREAD_TOOLS_AGENTS.has(agent.id) ? { [THREAD_TOOLS_URI]: {} } : {}),
              ...(STEER_AGENTS.has(agent.id) ? { [STEER_URI]: {} } : {}),
              ...(MENTIONS_AGENTS.has(agent.id) ? { [MENTIONS_URI]: {} } : {}),
            },
          }
        : {}),
    });
  }

  function connectThread(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    url: URL,
    threadId: string,
  ) {
    const thread = accessible(req, res, threadId, false);
    if (!thread) return;
    const mode = url.searchParams.get("mode");
    if (mode !== null && mode !== "run") {
      return problem(res, 400, "Invalid request", "mode must be run");
    }
    const header = req.headers["last-event-id"];
    const cursor = typeof header === "string" ? header : "";
    if (cursor !== "" && !/^\d+$/.test(cursor)) {
      return problem(res, 400, "Invalid request", "Last-Event-ID must be a non-negative integer");
    }
    startViewer(res, thread, {
      fromSeq: Number(cursor || 0),
      end: mode === "run" ? "after-replay" : "never",
    });
  }

  // ---- history (ADR 0059) -----------------------------------------------------------------

  /** A failure for the next `n` history requests of a thread, and a delay for each, as a test sets them. */
  const historyFails = new Map<string, { left: number; status: number }>();
  const historyDelays = new Map<string, number>();
  /** The query of every history request, newest last, per thread: what a test reads to see what the web asked for. */
  const historyCalls = new Map<string, string[]>();

  /** `GET /agui/threads/{id}/history`: the owner's page. */
  function historyOf(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    url: URL,
    threadId: string,
  ) {
    const thread = accessible(req, res, threadId, false);
    if (!thread) return;
    return servePage(req, res, url, thread, undefined);
  }

  /** The integer of 1 or more a query parameter holds; undefined when absent; null (after the 400) when it is not one. */
  function count(res: http.ServerResponse, url: URL, name: string): number | undefined | null {
    const raw = url.searchParams.get(name);
    if (raw === null) return undefined;
    const n = Number(raw);
    if (!/^\d+$/.test(raw.trim()) || !Number.isSafeInteger(n) || n < 1) {
      problem(res, 400, "Invalid request", `${name} must be an integer of 1 or more`);
      return null;
    }
    return n;
  }

  /** A page of the thread (docs/api/history.md): the owner's, or a reader's through the reader projection. */
  function servePage(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    url: URL,
    thread: Thread,
    reader: Reader | undefined,
  ) {
    const accept = req.headers.accept;
    if (
      typeof accept === "string" &&
      !accept
        .split(",")
        .some((r) =>
          ["application/json", "application/*", "*/*"].includes(r.split(";")[0]?.trim() ?? ""),
        )
    ) {
      return problem(res, 406, "Not Acceptable", "this endpoint answers application/json");
    }
    const config = registryOf(sessionOf(req)).history;
    const limits: HistoryLimits = config
      ? { maxTurns: config.maxTurns, maxPageBytes: config.maxPageBytes }
      : DEFAULT_LIMITS;
    const before = count(res, url, "before");
    const limit = count(res, url, "limit");
    const since = count(res, url, "since");
    const after = count(res, url, "after");
    if (before === null || limit === null || since === null || after === null) return;
    if ([limit, since, after].filter((n) => n !== undefined).length > 1) {
      return problem(
        res,
        400,
        "Invalid request",
        "limit, since and after exclude each other: ask for one",
      );
    }
    if (before !== undefined && after !== undefined) {
      return problem(
        res,
        400,
        "Invalid request",
        "before goes with limit and since, not with after",
      );
    }
    if (limit !== undefined && limit > limits.maxTurns) {
      return problem(
        res,
        400,
        "Invalid request",
        `limit must be between 1 and ${limits.maxTurns} (the most turns a page holds)`,
      );
    }
    const window: Window =
      after !== undefined
        ? { kind: "after", after }
        : since !== undefined
          ? { kind: "since", ...(before !== undefined ? { before } : {}), since }
          : {
              kind: "turns",
              ...(before !== undefined ? { before } : {}),
              turns: limit ?? Math.min(config?.pageTurns ?? 20, limits.maxTurns),
            };
    const calls = historyCalls.get(thread.id) ?? [];
    // in the order the page's arguments are named (the forwarder writes them in the schema's order, `before` first)
    const asked = ["limit", "before", "since", "after"].flatMap((name) =>
      url.searchParams.has(name) ? [`${name}=${url.searchParams.get(name)}`] : [],
    );
    calls.push(asked.join("&"));
    historyCalls.set(thread.id, calls);
    const answer = () => {
      const failing = historyFails.get(thread.id);
      if (failing && failing.left > 0) {
        failing.left--;
        return problem(res, failing.status, "Unavailable", "storage is unavailable");
      }
      const log = (events.get(thread.id) ?? []).map((e) => (reader ? readerEvent(e, reader) : e));
      const page = readPage(infoOf(thread), log, window, limits, thread.lastSeq);
      res.setHeader("Cache-Control", "no-store");
      return sendJson(res, 200, {
        threadId: thread.id,
        start: page.start,
        end: page.end,
        head: page.head,
        earlier: page.earlier,
        projection: PROJECTION_VERSION,
        frames: page.frames,
        ...(page.anchor ? { anchor: page.anchor } : {}),
        ...(page.carry ? { carry: page.carry } : {}),
      });
    };
    const delay = historyDelays.get(thread.id) ?? 0;
    if (delay > 0) setTimeout(answer, delay);
    else answer();
  }

  // ---- sharing (ADR 0040) ---------------------------------------------------------------

  /**
   * 32 bytes as 43 characters of unpadded base64url: the shape of a real token (`nonce || MAC`).
   *
   * Deterministic on purpose, and the one place the mock is: a screen of the share dialog is a committed still
   * (`e2e/screens.spec.ts`, "share dialog"), and a random token made that still differ on every run (ANR-1004). A
   * counter keeps two links apart — the contract needs a new link to differ from the old one — while the same run
   * draws the same bytes.
   */
  let shareTokens = 0;
  const newToken = (): string =>
    createHash("sha256").update(`mock-share-token-${++shareTokens}`).digest("base64url");

  /** `thread_shared`'s data: what the link is stored as, and the hash that tells one link from another. */
  const shareEventData = (threadId: string): Event["data"] => {
    const share = shares.get(threadId);
    return {
      visibility: share?.visibility ?? "internal",
      nonce_sha256: createHash("sha256")
        .update(share?.token ?? "")
        .digest("hex"),
    };
  };

  /**
   * A reader's stream ends when the link is taken down, replaced or narrowed below what it was
   * opened for (docs/api/agui/share/shared-thread.md): its reconnect then meets the 404.
   */
  function endStaleViewers(threadId: string) {
    for (const v of [...(viewers.get(threadId) ?? [])]) {
      if (v.reader && !v.reader.valid()) closeViewer(v);
    }
  }

  /** The thread of the caller's, or the 404 that is the answer for every other thread (ADR 0039). */
  function owned(req: http.IncomingMessage, res: http.ServerResponse, id: string) {
    const thread = threads.get(id);
    if (!thread || thread.owner !== meOf(req).user)
      return void problem(res, 404, "Thread not found");
    return thread;
  }

  /** What `shareThread` and `rotateThreadShare` need before they look at the thread: `thread.share`, and a cap above `disabled`. */
  function mayChangeShare(req: http.IncomingMessage, res: http.ServerResponse): boolean {
    if (!holds(meOf(req), "thread.share")) {
      forbid(res, "thread.share");
      return false;
    }
    if (capOf(req) === "disabled") {
      problem(
        res,
        403,
        "Forbidden",
        "sharing is turned off on this deployment",
        "sharing_disabled",
      );
      return false;
    }
    return true;
  }

  /** `PUT /api/threads/{id}/share` (`shareThread`): share, widen or narrow; the same level is the current link. */
  async function shareThread(req: http.IncomingMessage, res: http.ServerResponse, id: string) {
    if (!mayChangeShare(req, res)) return;
    const thread = owned(req, res, id);
    if (!thread) return;
    // shared with the thread it belongs to and never alone (ADR 0072)
    if (thread.childOf !== undefined) return childThreadRefusal(res, "shared");
    let body: unknown;
    try {
      body = await readJson(req);
    } catch {
      return problem(res, 400, "Bad Request", "the body is not JSON");
    }
    if (
      !isRecord(body) ||
      Object.keys(body).length !== 1 ||
      (body.visibility !== "internal" && body.visibility !== "public")
    ) {
      return problem(
        res,
        400,
        "Bad Request",
        "the body is `{visibility}`, internal or public (to stop sharing, DELETE)",
      );
    }
    const cap = capOf(req);
    const visibility = body.visibility;
    if (RANK[visibility] > RANK[cap]) {
      return problem(res, 409, "Conflict", `this deployment shares as ${cap} at most`, "over_cap");
    }
    const known = shares.get(thread.id);
    if (known?.visibility === visibility) return sendJson(res, 200, linkView(known, cap));
    const share: Share = {
      visibility,
      token: known?.token ?? newToken(),
      sharedAt: new Date().toISOString(),
    };
    shares.set(thread.id, share);
    append(
      thread.id,
      "thread_shared",
      { type: "user", name: thread.owner },
      shareEventData(thread.id),
    );
    endStaleViewers(thread.id);
    return sendJson(res, 200, linkView(share, cap));
  }

  /** `DELETE /api/threads/{id}/share` (`unshareThread`): needs only ownership; a private thread is left as it is. */
  function unshareThread(req: http.IncomingMessage, res: http.ServerResponse, id: string) {
    const thread = owned(req, res, id);
    if (!thread) return;
    if (shares.delete(thread.id)) {
      append(thread.id, "thread_unshared", { type: "user", name: thread.owner }, {});
      endStaleViewers(thread.id);
    }
    return void res.writeHead(204).end();
  }

  /** `POST /api/threads/{id}/share/rotate` (`rotateThreadShare`): a new link; the old one is a 404. */
  function rotateShare(req: http.IncomingMessage, res: http.ServerResponse, id: string) {
    if (!mayChangeShare(req, res)) return;
    const thread = owned(req, res, id);
    if (!thread) return;
    const known = shares.get(thread.id);
    if (!known) {
      return problem(
        res,
        409,
        "Conflict",
        "the thread is not shared: share it first",
        "not_shared",
      );
    }
    const share: Share = { ...known, token: newToken(), sharedAt: new Date().toISOString() };
    shares.set(thread.id, share);
    append(
      thread.id,
      "thread_shared",
      { type: "user", name: thread.owner },
      shareEventData(thread.id),
    );
    endStaleViewers(thread.id);
    return sendJson(res, 200, linkView(share, capOf(req)));
  }

  /**
   * Reading a link: `getSharedThread` and `getPublicSharedThread`, their files, and the connect
   * streams. **Every** way a link can fail is the one 404 with the one body: a token that cannot be
   * one, one nobody holds, a thread that is private again, a link that was replaced, a cap that was
   * lowered, an `internal` link asked for as anybody. The signed-in routes need `thread.read` (and
   * `artifact.read` for a file); the public ones need nothing and take no identity.
   */
  function readShared(
    req: http.IncomingMessage,
    res: http.ServerResponse,
    url: URL,
    ask: { reader: Reader; token: string; stream: boolean; history?: boolean; sha256?: string },
  ) {
    const me = meOf(req);
    const signedIn = ask.reader === "internal";
    if (signedIn && me.permissions.length === 0) {
      return problem(
        res,
        403,
        "Forbidden",
        "your roles do not grant access to this API",
        "no_access",
      );
    }
    if (signedIn && !holds(me, "thread.read")) return forbid(res, "thread.read");
    if (signedIn && ask.sha256 !== undefined && !holds(me, "artifact.read")) {
      return forbid(res, "artifact.read");
    }
    const gone = () => problem(res, 404, "Not found");
    const found = SHARE_TOKEN.test(ask.token)
      ? [...shares.entries()].find(([, share]) => share.token === ask.token)
      : undefined;
    const thread = found ? threads.get(found[0]) : undefined;
    if (!found || !thread) return gone();
    const serves = (): boolean => {
      const share = shares.get(thread.id);
      if (!share || share.token !== ask.token) return false;
      const level = effectiveOf(share, capOf(req));
      return ask.reader === "public" ? level === "public" : level !== "private";
    };
    if (!serves()) return gone();
    const level = effectiveOf(found[1], capOf(req));
    res.setHeader("X-Robots-Tag", "noindex, nofollow");

    if (ask.stream) {
      const mode = url.searchParams.get("mode");
      if (mode !== null && mode !== "run") {
        return problem(res, 400, "Invalid request", "mode must be run");
      }
      const header = req.headers["last-event-id"];
      const cursor = typeof header === "string" ? header : "";
      if (cursor !== "" && !/^\d+$/.test(cursor)) {
        return problem(res, 400, "Invalid request", "Last-Event-ID must be a non-negative integer");
      }
      return startViewer(res, thread, {
        fromSeq: Number(cursor || 0),
        end: mode === "run" ? "after-replay" : "never",
        reader: { kind: ask.reader, valid: serves },
      });
    }

    if (ask.history) {
      res.setHeader("Cache-Control", "no-store");
      return servePage(req, res, url, thread, ask.reader);
    }

    if (ask.sha256 !== undefined) {
      const file = FILES.get(ask.sha256);
      // the file must be one the thread's own log names, and a public reader has files only when the deployment says so
      const named = (events.get(thread.id) ?? []).some(
        (e) =>
          e.kind === "artifact" &&
          typeof e.data.file === "object" &&
          e.data.file !== null &&
          (e.data.file as { sha256?: unknown }).sha256 === ask.sha256,
      );
      if (!file || !named || ask.reader === "public") return gone();
      const download = url.searchParams.get("download");
      if (download !== null && !["0", "1", "true", "false"].includes(download)) {
        return problem(res, 400, "Bad Request", "download must be 1");
      }
      res.writeHead(200, {
        ...fileHeaders(file, download === "1" || download === "true"),
        "Cache-Control": "no-store",
      });
      return void res.end(file.bytes);
    }

    const job = viewOf(thread).job;
    const view: SharedThread = {
      id: thread.id,
      title: thread.title,
      ...(thread.description ? { description: thread.description } : {}),
      target: thread.target,
      state: thread.state,
      ...(job ? { job } : {}),
      lastSeq: thread.lastSeq,
      visibility: level === "public" ? "public" : "internal",
      isOwner: signedIn && thread.owner === me.user,
      createdAt: thread.createdAt,
      updatedAt: thread.updatedAt,
    };
    return sendJson(res, 200, view);
  }

  const messageText = (m: Record<string, unknown>): string | undefined => {
    if (typeof m.content === "string") return m.content;
    if (!Array.isArray(m.content)) return undefined;
    const parts = m.content.flatMap((p: unknown) => {
      const part = p as { type?: unknown; text?: unknown };
      return part.type === "text" && typeof part.text === "string" ? [part.text] : [];
    });
    return parts.length ? parts.join("\n") : undefined;
  };

  async function runAgent(req: http.IncomingMessage, res: http.ServerResponse, agentId: string) {
    let body: Record<string, unknown> | null;
    try {
      body = (await readJson(req)) as Record<string, unknown> | null;
    } catch {
      return problem(res, 400, "Invalid request", "the body is not JSON");
    }
    if (!body || typeof body !== "object") {
      return problem(res, 400, "Invalid request", "the body is not a RunAgentInput");
    }
    const { threadId, runId } = body;
    if (
      typeof threadId !== "string" ||
      typeof runId !== "string" ||
      !Array.isArray(body.messages)
    ) {
      return problem(res, 400, "Invalid request", "threadId, runId and messages are required");
    }
    if (!UUID.test(threadId))
      return problem(res, 400, "Invalid request", "threadId must be a UUID");
    // a run is a write of a thread, with an agent the roles name: a 403 whatever else is true of it
    const me = meOf(req);
    if (!holds(me, "thread.write")) return forbid(res, "thread.write");
    if (!covers(me.agents.invoke, agentId)) return forbid(res, "agent.invoke", agentId);
    const agent = agentOrRefuse(req, res, agentId);
    if (!agent) return;
    let catalog: CatalogSent | undefined;
    try {
      catalog = await readCatalog(body.forwardedProps);
    } catch (e) {
      if (!(e instanceof BadCatalog)) throw e;
      return problem(
        res,
        e.status,
        e.status === 413 ? "Payload too large" : "Invalid request",
        e.message,
      );
    }

    // how a message sent while a run is open is delivered (ADR 0036): read on every run
    const sendRaw = isRecord(body.forwardedProps) ? body.forwardedProps["vymalo.send"] : undefined;
    if (
      sendRaw !== undefined &&
      sendRaw !== null &&
      sendRaw !== "steer" &&
      sendRaw !== "interrupt"
    ) {
      return problem(
        res,
        400,
        "Invalid request",
        `forwardedProps["vymalo.send"] must be "steer" or "interrupt", got ${JSON.stringify(sendRaw)}`,
      );
    }
    const send = sendRaw === "steer" || sendRaw === "interrupt" ? sendRaw : undefined;

    // `forwardedProps["vymalo.tools"]` is read on every run: one that is not an array of strings is a
    // 400 before the stream. It is applied only by the run that creates the thread.
    let tools: string[] = [];
    const sentTools = isRecord(body.forwardedProps) ? body.forwardedProps[TOOLS_PROP] : undefined;
    if (sentTools !== undefined && sentTools !== null) {
      if (!Array.isArray(sentTools) || !sentTools.every((id) => typeof id === "string")) {
        return problem(res, 400, "Invalid request", "vymalo.tools must be an array of server ids");
      }
      tools = sentTools as string[];
    }

    // `forwardedProps["vymalo.temporary"]` is read on every run too: a value that is not a boolean is a 400
    // before the stream; it is applied only by the run that creates the thread and ignored by any other
    let temporary = false;
    const sentTemporary = isRecord(body.forwardedProps)
      ? body.forwardedProps[TEMPORARY_PROP]
      : undefined;
    if (sentTemporary !== undefined && sentTemporary !== null) {
      if (typeof sentTemporary !== "boolean") {
        return problem(res, 400, "Invalid request", "vymalo.temporary must be true or false");
      }
      temporary = sentTemporary;
    }

    const messages = body.messages as Record<string, unknown>[];
    const resume = Array.isArray(body.resume)
      ? (body.resume as {
          interruptId?: string;
          status?: string;
          payload?: unknown;
        }[])
      : [];
    // an existing thread is the person's to read (else it is not there for them) and to change
    // (else it is theirs to read only); a new id is theirs to make
    const thread = threads.has(threadId) ? accessible(req, res, threadId, true) : undefined;
    if (threads.has(threadId) && !thread) return;
    const log = events.get(threadId) ?? [];
    const known = new Set(log.map((e) => e.data.messageId).filter((v) => typeof v === "string"));
    const fresh = messages.filter(
      (m) => m.role === "user" && typeof m.id === "string" && !known.has(m.id),
    );
    if (messages.some((m) => m.role !== "user" && typeof m.id === "string" && !known.has(m.id))) {
      return problem(res, 422, "Unprocessable", "a new message that is not from the user");
    }

    // `forwardedProps["vymalo.mentions"]` (ADR 0026) is read on every run (400 for a bad shape) and checked
    // against the message it rides with before anything is written; on a run with no message it is ignored
    const sentMentions = readMentions(
      isRecord(body.forwardedProps) ? body.forwardedProps[MENTIONS_PROP] : undefined,
    );
    if (!Array.isArray(sentMentions)) {
      return problem(res, sentMentions.status, sentMentions.title, sentMentions.detail);
    }
    // a run on the thread of a helper session (ADR 0072): a closed one takes no message, and a helper cannot ask other agents
    if (thread && (fresh.length > 0 || resume.length > 0)) {
      const refused = sessions.guardRun(thread, {
        mentions: sentMentions.length > 0,
        message: fresh.length > 0,
        how: send,
      });
      if (refused) return problem(res, refused.status, refused.title, refused.detail, refused.code);
    }
    let mentions: MentionRef[] = [];
    const carrier =
      fresh.length === 1 ? messageText(fresh[0] as Record<string, unknown>) : undefined;
    if (sentMentions.length > 0 && carrier !== undefined) {
      const registry = registryOf(sessionOf(req));
      const refused =
        checkAgainstText(carrier, sentMentions) ??
        checkAgents(sentMentions, {
          own: thread?.target.agentId ?? agent.id,
          mayInvoke: (id) => covers(me.agents.invoke, id),
          card: (id) => {
            const configured = AGENTS.find((a) => a.id === id);
            if (configured) return configured.cardUrl ?? null;
            if (registry.down) return "unavailable";
            const listed = registry.agents.find((a) => a.id === id);
            return listed ? (listed.cardUrl ?? null) : undefined;
          },
        });
      if (refused) return problem(res, refused.status, refused.title, refused.detail);
      mentions = sentMentions;
    }

    // `forwardedProps["vymalo.tier"]` (ADR 0061, docs/api/access-tier-v1.md) is read on every run (400
    // unless it is one of the four words) and, for the run's message, checked against the person's
    // cap (422) and the live card of the thread's agent (422, or 503 when it cannot be read), all
    // before anything is written: a tier is never dropped
    const sentTier = readTierProp(
      isRecord(body.forwardedProps) ? body.forwardedProps[TIER_PROP] : undefined,
    );
    if ("detail" in sentTier) return problem(res, 400, "Invalid request", sentTier.detail);
    // `forwardedProps["vymalo.networkTier"]` (ADR 0062, docs/api/network-tier-v1.md), by the same rules
    const sentNetwork = readNetworkProp(
      isRecord(body.forwardedProps) ? body.forwardedProps[NETWORK_PROP] : undefined,
    );
    if ("detail" in sentNetwork) return problem(res, 400, "Invalid request", sentNetwork.detail);
    let tier: Tier | undefined;
    let networkTier: NetworkTier | undefined;
    const answering = resume.some((r) => r.status === "resolved");
    if (carrier !== undefined || answering) {
      // an answer to a blocked job continues the job's tier; any other message is its own
      const named = carrier !== undefined ? sentTier.tier : undefined;
      const continues = thread?.state === "blocked" && named === undefined;
      const resolved = tierOf(
        req,
        res,
        me,
        thread?.target.agentId ?? agent.id,
        named,
        continues && thread ? jobTier(thread.id) : undefined,
      );
      if (!resolved) return;
      tier = resolved.tier;
      const namedNetwork = carrier !== undefined ? sentNetwork.tier : undefined;
      const network = networkOf(
        req,
        res,
        me,
        thread?.target.agentId ?? agent.id,
        namedNetwork,
        thread?.state === "blocked" && namedNetwork === undefined
          ? jobNetwork(thread.id)
          : undefined,
      );
      if (!network) return;
      networkTier = network.tier;
    }

    if (!thread && isRecord(body.forwardedProps) && "a2uiAction" in body.forwardedProps) {
      // the thread has no surface: an action on it reaches nothing
      return problem(res, 422, "Unprocessable", "the thread has no such surface");
    }
    if (!thread) {
      const first = fresh[0];
      const text = first ? messageText(first) : undefined;
      if (fresh.length !== 1 || !first || typeof text !== "string" || text === "") {
        return problem(res, 422, "Unprocessable", "a new thread takes exactly one user message");
      }
      if (text.length > 100_000) {
        return problem(res, 400, "Invalid request", "text must be 1 to 100000 characters");
      }
      const props = (body.forwardedProps ?? {}) as Record<string, { release?: unknown }>;
      const release = props[RELEASE_CHANNELS_URI]?.release;
      if (release !== undefined) {
        if (typeof release !== "string" || !agent.releases) {
          return problem(res, 400, "Invalid request", `${agent.id} does not offer releases`);
        }
        const ok =
          release in agent.releases.channels || (agent.releases.revisions ?? []).includes(release);
        if (!ok) return problem(res, 400, "Unknown release", `No release "${release}"`);
      }
      const refused = refusedServers(req, tools, agent.id, new Set());
      if (refused !== undefined) {
        return problem(res, 422, "Unprocessable", refused.detail, refused.code);
      }
      // a team preset (ADR 0074): the thread is the lead's, and the team is formed in the commit of the first message
      const team = teamOf(body.forwardedProps, registryOf(sessionOf(req)).teams.items);
      if (team && "refusal" in team) {
        return problem(
          res,
          team.refusal.status,
          (team.refusal.body as { title: string }).title,
          (team.refusal.body as { detail: string }).detail,
        );
      }
      const now = new Date().toISOString();
      const created: Thread = {
        id: threadId,
        owner: me.user,
        title: text.slice(0, 60),
        target: team
          ? { agentId: team.agentId }
          : { agentId: agent.id, ...(typeof release === "string" ? { release } : {}) },
        state: "queued",
        createdAt: now,
        updatedAt: now,
        lastSeq: 0,
        ...(temporary ? { temporary: true as const } : {}),
      };
      addThread(created);
      events.set(created.id, []);
      recordCatalog(created.id, catalog);
      const script = scriptFor(text);
      if (script.newerCatalog !== undefined) {
        // a newer version of the app opened this thread before: its catalog is the one that counts
        const catalogId = catalog?.catalogId ?? OWN_CATALOG_ID;
        recordCatalog(created.id, {
          catalogId,
          version: script.newerCatalog,
          digest: `sha256:${"9".repeat(64)}`,
          catalog: { catalogId, components: {} },
        });
      }
      append(
        created.id,
        "user_message",
        { type: "user", name: me.user },
        {
          text,
          messageId: first.id as string,
          runId,
          ...(mentions.length > 0 ? { mentions } : {}),
          ...(tier ? { tier } : {}),
          ...(networkTier ? { networkTier } : {}),
        },
      );
      if (team) {
        append(
          created.id,
          "team_formed",
          { type: "system", name: "orchestrator" },
          team.formed as unknown as Event["data"],
        );
      }
      // the creation commit holds the message, then the servers attached with it (ADR 0024)
      setTools(created, tools, { type: "user", name: me.user });
      const memory = !temporary && startsWithMemory(registryOf(sessionOf(req)).memory, agent.id);
      setThreadMemory(created, memory, { type: "system", name: "orchestrator" });
      if (script.gate) gates.set(created.id, script.gate);
      runs.set(created.id, {
        timer: undefined,
        pending: [],
        resume: script.resume,
        steerable: script.steerable,
      });
      play(created, script.start);
      return startViewer(res, created, {
        fromSeq: 0,
        audience: { skipUserMessageIds: new Set([first.id as string]) },
        end: "first-close",
      });
    }

    if (thread.target.agentId !== agent.id) {
      return problem(res, 409, "Conflict", `the thread targets ${thread.target.agentId}`);
    }
    if (isRecord(body.forwardedProps) && "a2uiAction" in body.forwardedProps) {
      return runAction(
        me.user,
        res,
        thread,
        runId,
        body,
        fresh.length + resume.length > 0,
        catalog,
      );
    }
    // A retry of a run the log holds attaches to it.
    const recorded = log.find((e) => e.kind === "user_message" && e.data.runId === runId);
    if (recorded && fresh.length === 0 && resume.length === 0) {
      return startViewer(res, thread, {
        fromSeq: recorded.seq - 1,
        audience: { skipUserMessageIds: new Set(messages.map((m) => String(m.id))) },
        end: "first-close",
      });
    }
    if (thread.state === "done" || thread.state === "failed" || thread.state === "cancelled") {
      // A thread is a conversation (ADR 0020): a message on a finished thread starts its next
      // job, as a run of its own. Only that: nothing else is for a finished thread to take.
      if (fresh.length !== 1) {
        return problem(res, 422, "Unprocessable", "nothing to run, or more than one new message");
      }
      const next = messageText(fresh[0] as Record<string, unknown>);
      const nextId = fresh[0]?.id as string;
      if (typeof next !== "string" || next === "") {
        return problem(res, 422, "Unprocessable", "a message without text");
      }
      const from = lastSeq(thread.id);
      recordCatalog(thread.id, catalog);
      append(
        thread.id,
        "user_message",
        { type: "user", name: me.user },
        {
          text: next,
          messageId: nextId,
          runId,
          ...(mentions.length > 0 ? { mentions } : {}),
          ...(tier ? { tier } : {}),
          ...(networkTier ? { networkTier } : {}),
        },
      );
      const job = nextJob(thread.id);
      append(thread.id, "job_started", { type: "system", name: "orchestrator" }, { job });
      setState(thread, "queued");
      // the thread keeps its gate; the script of the new message plays as the new job (a helper session's next round, ADR 0072)
      const script = scriptOf(thread, next);
      runs.set(thread.id, {
        timer: undefined,
        pending: [],
        resume: script.resume,
        steerable: script.steerable,
      });
      play(thread, script.start);
      return startViewer(res, thread, {
        fromSeq: from,
        audience: { skipUserMessageIds: new Set([nextId]) },
        end: "first-close",
      });
    }
    if (thread.state === "queued" || thread.state === "working" || thread.state === "verifying") {
      // a message that says how it is delivered is served while a run is open (ADR 0036)
      if (!send || resume.length > 0) {
        return problem(
          res,
          409,
          "Conflict",
          'a run is already open on this thread; wait for it to finish, or send a message with forwardedProps["vymalo.send"] set to "steer" or "interrupt"',
        );
      }
      if (fresh.length !== 1) {
        return problem(res, 422, "Unprocessable", "nothing to run, or more than one new message");
      }
      if (log.some((e) => e.data.runId === runId)) {
        return problem(res, 422, "Unprocessable", "the run id was used before");
      }
      const sent = messageText(fresh[0] as Record<string, unknown>);
      const sentId = fresh[0]?.id as string;
      if (typeof sent !== "string" || sent === "") {
        return problem(res, 422, "Unprocessable", "a message without text");
      }
      return sendWhileRunning(
        me.user,
        res,
        thread,
        runId,
        sentId,
        sent,
        send,
        catalog,
        mentions,
        tier,
        networkTier,
      );
    }
    const answer = resume.find((r) => r.status === "resolved");
    let text: string | undefined;
    let messageId: string | undefined;
    if (answer) {
      if (fresh.length > 0) {
        return problem(res, 422, "Unprocessable", "a resume answer together with a new message");
      }
      // the answer to the interrupt's question set (`questions/v1`), checked before anything is written
      // (a wait with no set is asked as the interrupt's id: the interrupt the client names is the one it answers)
      const waiting = pendingSet(events.get(thread.id) ?? []);
      const set =
        waiting && /^int-\d+$/.test(waiting.askId) && answer.interruptId
          ? { ...waiting, askId: answer.interruptId }
          : waiting;
      const payload = answer.payload as Answers | undefined;
      if (!set || !payload || typeof payload !== "object" || !("askId" in payload)) {
        return problem(res, 422, "Unprocessable", "a resume payload with no answer");
      }
      const refused = refuseNext.get(thread.id) ?? checkAnswer(set, payload);
      if (refused) {
        refuseNext.delete(thread.id);
        return refusal(res, refused);
      }
      const only = set.questions.length === 1 && set.questions[0]?.id === "answer";
      const value = payload.answers?.[0]?.value;
      text = only && typeof value === "string" ? value : answerWords(set, payload);
    } else {
      if (fresh.length !== 1) {
        return problem(res, 422, "Unprocessable", "nothing to run, or more than one new message");
      }
      text = messageText(fresh[0] as Record<string, unknown>);
      messageId = fresh[0]?.id as string;
      if (typeof text !== "string" || text === "") {
        return problem(res, 422, "Unprocessable", "a message without text");
      }
    }
    const from = lastSeq(thread.id);
    recordCatalog(thread.id, catalog);
    append(
      thread.id,
      "user_message",
      { type: "user", name: me.user },
      {
        text,
        ...(messageId ? { messageId } : {}),
        runId,
        ...(tier ? { tier } : {}),
        ...(networkTier ? { networkTier } : {}),
      },
    );
    setState(thread, "queued");
    const resumeScript = runs.get(thread.id)?.resume;
    if (resumeScript) play(thread, resumeScript(text));
    return startViewer(res, thread, {
      fromSeq: from,
      audience: { skipUserMessageIds: new Set(messageId ? [messageId] : []) },
      end: "first-close",
    });
  }

  /**
   * A message sent while the agent works (ADR 0036): logged at once, with the `delivery` the core
   * writes (`steer` or `interrupt`; none while the work is verified, when nothing runs). The
   * response is the run the message opens. `steer` is read by the running task of an agent that
   * lists `steer/v1` (the `steerable` script), and reaches any other agent after its turn: the next
   * job starts when this one is done. `interrupt` cancels the
   * running task and starts the next job with the text, with no `thread_state` for the abandoned one.
   */
  function sendWhileRunning(
    who: string,
    res: http.ServerResponse,
    thread: Thread,
    runId: string,
    messageId: string,
    text: string,
    how: "steer" | "interrupt",
    catalog: CatalogSent | undefined,
    mentions: MentionRef[],
    tier: Tier | undefined,
    networkTier: NetworkTier | undefined,
  ) {
    const from = lastSeq(thread.id);
    recordCatalog(thread.id, catalog);
    const verifying = thread.state === "verifying";
    append(
      thread.id,
      "user_message",
      { type: "user", name: who },
      {
        text,
        messageId,
        runId,
        ...(verifying ? {} : { delivery: how }),
        ...(mentions.length > 0 ? { mentions } : {}),
        ...(tier ? { tier } : {}),
        ...(networkTier ? { networkTier } : {}),
      },
    );
    if (verifying) {
      // nothing runs: the message is a plain one, and the agent goes again (ADR 0036, row 4)
      setState(thread, "queued");
      const script = scriptFor(text);
      runs.set(thread.id, { timer: undefined, pending: [], resume: script.resume });
      play(thread, script.start);
    } else if (how === "steer") {
      const run = runs.get(thread.id);
      if (run?.steerable) {
        // the running task reads it at its next step and says what it read
        append(thread.id, "agent_message", agentActor(thread), {
          messageId: nextMessageId(),
          final: true,
          text: `steered: ${text}`,
        });
      } else if (run) run.held = [...(run.held ?? []), text];
    } else {
      const run = runs.get(thread.id);
      if (run) clearTimeout(run.timer);
      startNextJob(
        thread,
        text,
        [{ kind: "agent_status", data: { status: "canceled", detail: "canceled" } }],
        true,
      );
    }
    return startViewer(res, thread, {
      fromSeq: from,
      fromRun: runId,
      audience: { skipUserMessageIds: new Set([messageId]) },
      end: "first-close",
    });
  }

  /**
   * A user's action on an A2UI surface (`forwardedProps.a2uiAction.userAction`, docs/api/agui/a2ui/actions.md): a run with no message and no `resume`, accepted only while the thread waits for the
   * owner and only for a surface the thread has now. The scripted agent answers `ui-action <name>`.
   */
  function runAction(
    who: string,
    res: http.ServerResponse,
    thread: Thread,
    runId: string,
    body: Record<string, unknown>,
    withInput: boolean,
    catalog: CatalogSent | undefined,
  ) {
    const envelope = (body.forwardedProps as Record<string, unknown>).a2uiAction;
    const action = isRecord(envelope) ? envelope.userAction : undefined;
    if (!isRecord(action)) {
      return problem(res, 422, "Unprocessable", 'expected {"userAction": {...}}');
    }
    const strings: Record<string, string> = {};
    for (const key of ["surfaceId", "name", "sourceComponentId"]) {
      const value = action[key];
      if (typeof value !== "string") {
        return problem(res, 422, "Unprocessable", `${key} must be a string`);
      }
      if (Buffer.byteLength(value) > 256) {
        return problem(res, 413, "Payload too large", `${key} is over 256 bytes`);
      }
      strings[key] = value;
    }
    const context = action.context ?? {};
    if (!isRecord(context)) return problem(res, 422, "Unprocessable", "context must be an object");
    if (Buffer.byteLength(JSON.stringify(context)) > 16 * 1024) {
      return problem(res, 413, "Payload too large", "context is over 16 KiB");
    }
    if (withInput) {
      return problem(res, 422, "Unprocessable", "an action with a message, an answer or a cancel");
    }
    const log = events.get(thread.id) ?? [];
    const version = surfacesOf(log).get(strings.surfaceId as string);
    // A receipt answers a trusted card, which is not a surface (ADR 0083, trusted-components/v1 §5): the id the client
    // sends is the card's `messageId` (`trusted-<seq>`). **The orchestrator does not accept this yet** — its
    // `agui-projection/src/translate.rs` requires a surface of the thread (`InputError::UnknownSurface`) — so this is the
    // one place the mock is ahead of it, and the receipt path cannot work end to end until the orchestrator has it too.
    const card = trustedCardsOf(log).has(strings.surfaceId as string);
    if (version === undefined && !card) {
      return problem(res, 422, "Unprocessable", "the thread has no such surface");
    }
    if (log.some((e) => e.data.runId === runId)) {
      return problem(res, 422, "Unprocessable", "the run id was used before");
    }
    if (thread.state === "done" || thread.state === "failed" || thread.state === "cancelled") {
      return problem(
        res,
        409,
        "Conflict",
        `this card belongs to a finished request (${thread.state}); write a message to start the next one`,
      );
    }
    if (thread.state !== "blocked") {
      return problem(
        res,
        409,
        "Conflict",
        "a run is already open on this thread; wait for it to finish",
      );
    }
    const from = lastSeq(thread.id);
    recordCatalog(thread.id, catalog);
    append(
      thread.id,
      "ui_action",
      { type: "user", name: who },
      { ...strings, context, version: version ?? "1.0", runId },
    );
    setState(thread, "queued");
    const resumeScript = runs.get(thread.id)?.resume;
    if (resumeScript) {
      play(thread, resumeScript(`ui-action ${strings.name}${chosen(context)}`, context));
    }
    return startViewer(res, thread, {
      fromSeq: from,
      end: "first-close",
    });
  }

  function cancel(res: http.ServerResponse, thread: Thread) {
    const active =
      thread.state === "queued" ||
      thread.state === "working" ||
      thread.state === "verifying" ||
      thread.state === "blocked";
    if (active) {
      const run = runs.get(thread.id);
      if (run) clearTimeout(run.timer);
      // no agent task is open while the work is verified: the thread is cancelled and nothing else
      // (a helper session's round that is stopped says how the session goes on, ADR 0072)
      play(thread, [
        ...(thread.state === "verifying" ? cancelSteps.slice(1) : cancelSteps),
        ...(sessions.stopSteps(thread) ?? []),
      ]);
    }
    res.writeHead(202).end();
  }

  server.on("close", () => {
    clearInterval(refresher);
    reset();
  });
  return server;
}

async function main() {
  const port = Number(process.env.MOCK_PORT ?? 4010);
  const stepMs = process.env.MOCK_STEP_MS ? Number(process.env.MOCK_STEP_MS) : undefined;
  const lifetimeMs = process.env.MOCK_STREAM_LIFETIME_MS
    ? Number(process.env.MOCK_STREAM_LIFETIME_MS)
    : undefined;
  const origins = (
    process.env.MOCK_PUBLIC_ORIGINS ??
    "http://127.0.0.1:3000,http://127.0.0.1:3001,http://127.0.0.1:3002"
  ).split(",");
  const corsOrigins = process.env.MOCK_CORS_ORIGINS?.split(",").filter(Boolean);
  const server = createMockServer({
    ...(stepMs === undefined ? {} : { stepMs }),
    ...(lifetimeMs === undefined ? {} : { lifetimeMs }),
    ...(corsOrigins?.length ? { corsOrigins } : {}),
    // `MOCK_BROWSER_AUTH=1`: the mock is the issuer too and wants DPoP (mock/issuer.ts)
    ...(process.env.MOCK_BROWSER_AUTH
      ? {
          browserAuth: {
            origin: `http://127.0.0.1:${port}`,
            publicOrigins: origins,
            // `MOCK_LOOPBACK=1`: the desktop app's loopback redirect too (apps/tauri/README.md, "Tests")
            loopback: Boolean(process.env.MOCK_LOOPBACK),
          },
        }
      : {}),
  });
  server.listen(port, "127.0.0.1", () => {
    console.log(`mock orchestrator on http://127.0.0.1:${port}`);
  });
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  void main();
}
