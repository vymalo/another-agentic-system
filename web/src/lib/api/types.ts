import type * as M from "./generated/chat/src/models";
import type { JsonValue } from "./generated/chat/src/runtime";
import type { Actor, ChoicesQuestion, Mention } from "./log-types";

type JsonLike = string | number | boolean | null | JsonLike[] | { [key: string]: JsonLike };

/**
 * What the schema leaves free-form (`Json`, which the generated types say is any JSON value) and the app reads as a
 * shape, by the member's name: no other member of the schema has the name with another meaning.
 */
interface JsonMembers {
  languages: string[];
  channels: Record<string, string>;
  revisions: string[];
  models: { id: string; label: string }[];
  efforts: M.ReasoningEffort[];
  aliases: string[];
  tags: string[];
  agents: string[];
  scopes: string[];
  tools: string[];
  variables: ChoicesQuestion[];
  audience: string[];
  answers: { id?: string; values?: unknown[]; other?: string; text?: string }[];
  note: unknown;
  place: "top" | { before: string } | { after: string };
  metadata: Record<string, unknown>;
  subagents: { name: string; description?: string }[];
  custom: Record<string, unknown>;
  event: Record<string, unknown>;
  usage: unknown;
  files: unknown;
  after: unknown;
  handoffApproval: unknown;
}

/** A member the schema types as free-form JSON: any JSON value, or a list of them. */
type IsJson<V> = [NonNullable<V>] extends [JsonValue]
  ? [JsonValue[]] extends [NonNullable<V>]
    ? true
    : false
  : false;

type Member<K, V> =
  IsJson<V> extends true
    ? K extends keyof JsonMembers
      ? JsonMembers[K]
      : JsonValue
    : Absent<NonNullable<V>>;

/**
 * The members whose `null` is an answer, not an absent value: the usage's `currency` and `prices` and a line's `price` are
 * `null` when the deployment prices nothing (`ApiMyUsage`). `rpc.ts` leaves them, and the type says `T | null`.
 */
export const NULLABLE_MEMBERS: ReadonlySet<string> = new Set(["currency", "prices", "price"]);
type Nullable = "currency" | "prices" | "price";

/**
 * The type of an answer as the app reads it: an optional member is `x?: T`, never `T | null` (CrateStack writes an absent
 * optional as `null`, which `rpc.ts` takes out), and a free-form `Json` member has the shape the app reads it as.
 */
export type Absent<T> = T extends readonly (infer U)[]
  ? Absent<U>[]
  : T extends object
    ? T extends JsonLike
      ? T
      : {
          [K in keyof T as K extends Nullable
            ? K
            : undefined extends T[K]
              ? never
              : K]-?: K extends Nullable ? NonNullable<T[K]> | null : Member<K, T[K]>;
        } & {
          [K in keyof T as K extends Nullable
            ? never
            : undefined extends T[K]
              ? K
              : never]?: Member<K, T[K]>;
        }
    : T;

export type {
  Actor,
  ArtifactFile,
  Event,
  EventData,
  EventKind,
  Mention,
  ThreadExport,
} from "./log-types";

export type ApiThread = Absent<M.Thread>;
export type ApiBranches = Absent<M.Branches>;
export type ApiBranchPoint = ApiBranches["points"][number];
export type ApiAgent = Absent<M.Agent>;
export type ApiMention = Mention;
export type ApiMe = Absent<M.Me>;
export type ApiKeyView = Absent<M.ApiKeyView>;
/** What a person's link to GitHub is now (`listMyLinks`, ADR 0064). */
export type ApiAccountLink = Absent<M.AccountLinkView>;
export type ApiPermission = Absent<M.Permission>;
/** What erasing the caller's own account says it did and could not do (`deleteAccount`, ADR 0098). */
export type ApiAccountErased = Absent<M.AccountErased>;
/** What the caller used in a UTC month, priced (`getMyUsage`, ADR 0065); every amount is a string, never a number. */
export type ApiMyUsage = Absent<M.MyUsage>;
/** A month of the caller's usage cut by day, kind, conversation or agent (`getMyUsageBreakdown`, ADR 0065 amended 2026-12-11). */
export type ApiMyUsageBreakdown = Absent<M.MyUsageBreakdown>;
export type ApiUsageModelLine = Absent<M.UsageModelLine>;
export type ApiUsageSandboxLine = Absent<M.UsageSandboxLine>;
/** How the person's own list shows a thread (`arrangeThread`, ADR 0042): pin, archive, eject or place it. */
export type ApiArrangement = Absent<M.ThreadArrangement>;
/** A subagent (a helper session of an agent, ADR 0072): what a person starts it with, closes it with, and what a child thread says of itself. */
export type ApiChildSessionStart = Absent<M.ChildSessionStart>;
export type ApiChildSessionStartAccepted = Absent<M.ChildSessionStartAccepted>;
export type ApiChildSessionClose = Absent<M.ChildSessionClose>;
export type ApiChildSessionCloseAccepted = Absent<M.ChildSessionCloseAccepted>;
export type ApiChildOf = NonNullable<ApiThread["childOf"]>;
export type ApiToolServer = Absent<M.ToolServer>;
/** One of the person's own MCP servers, as `listUserToolServers` shows it (ADR 0046): no secret, only `hasCredential`. */
export type ApiUserToolServer = Absent<M.UserToolServer>;
export type ApiUserToolServers = Absent<M.UserToolServers>;
export type ApiUserToolAuth = Absent<M.UserToolAuth>;
export type ApiUserToolAuthorization = Absent<M.UserToolAuthorization>;
export type ApiCreateUserToolServer = Absent<M.CreateUserToolServerRequest>;
export type ApiUpdateUserToolServer = Absent<M.UpdateUserToolServerRequest>;
/** What a person's own server is to them now (`status`), and why it is not `ready` (`reason`). */
export type ApiUserToolStatus = M.ToolServerStatus;
export type ApiUserToolReason = M.ToolServerReason;
/** A person's prompt library (ADR 0070, docs/api/prompts-v1.md): a prompt, its summary and the list of summaries. */
export type ApiPrompt = Absent<M.Prompt>;
export type ApiPromptSummary = Absent<M.PromptSummary>;
export type ApiPromptList = Absent<M.PromptList>;
/** A question of the UI catalog's `Choices`, as a prompt's variable. */
export type ApiChoicesQuestion = ChoicesQuestion;
/** The generated type of `variables` is `Record<string, never>[]`, which no question fits: the questions are written here. */
export type ApiCreatePrompt = Omit<Absent<M.CreatePromptRequest>, "variables"> & {
  variables?: ApiChoicesQuestion[];
};
export type ApiUpdatePrompt = Omit<Absent<M.UpdatePromptRequest>, "variables"> & {
  variables?: ApiChoicesQuestion[];
};
/** A person's schedules (issue #414, docs/api/schedules-v1.md): a prompt sent to an agent at chosen times. */
export type ApiSchedule = Absent<M.Schedule>;
export type ApiScheduleList = Absent<M.ScheduleList>;
export type ApiScheduleTimetable = Absent<M.ScheduleTimetable>;
export type ApiCreateSchedule = Absent<M.CreateScheduleRequest>;
/** A person's team presets (ADR 0074, docs/api/teams-v1.md): a saved team, and the summary the list gives. */
export type ApiTeamSummary = Absent<M.TeamSummary>;
export type ApiTeamList = Absent<M.TeamList>;
export type ApiTeam = Absent<M.Team>;
export type ApiTeamInput = Absent<M.TeamInput>;
export type ApiTeamMember = Absent<M.TeamMember>;
/** `searchThreads` (ADR 0068, docs/api/thread-search-v1.md): a person's own threads found by their words. */
export type ApiThreadSearchPage = Absent<M.ThreadSearchPage>;
export type ApiThreadHit = Absent<M.ThreadHit>;
export type ApiSearchHit = Absent<M.SearchHit>;
export type ApiSearchSnippet = Absent<M.SearchSnippet>;
export type ApiActor = Actor;
/** The share a thread has (`share` of `getThread` and of the list's items): who, and what is served now. */
export type ApiShare = Absent<M.ThreadShare>;
/** What the owner is told after sharing, widening, narrowing or making a new link. */
export type ApiShareLink = Absent<M.ThreadShareLink>;
/** A shared thread as a reader is given it: no owner, no tools, no share (ADR 0040). */
export type ApiSharedThread = Absent<M.SharedThread>;
/** What a deployment lets a person share their threads as: the cap, or `disabled`. */
export type Sharing = NonNullable<ApiMe["sharing"]>;
export type ApiReleases = NonNullable<ApiAgent["releases"]>;
export type ApiHistoryPage = Absent<M.HistoryPage>;
export type ThreadState = M.ThreadState;

export const THREAD_STATES = [
  "queued",
  "working",
  "verifying",
  "blocked",
  "idle",
  "done",
  "failed",
  "cancelled",
] as const satisfies readonly ThreadState[];
type AllStatesListed =
  Exclude<ThreadState, (typeof THREAD_STATES)[number]> extends never ? true : never;
export const allStatesListed: AllStatesListed = true;

/** Mirrors A2A TaskState: the `status` of a `vymalo.status` activity (docs/api/agui.md). */
export const AGENT_STATUSES = [
  "submitted",
  "working",
  "input_required",
  "auth_required",
  "completed",
  "failed",
  "canceled",
] as const;
export type AgentStatus = (typeof AGENT_STATUSES)[number];

/**
 * The job is over and a message starts the next one. `idle` is a team that was stopped, whose
 * hand-off expired or whose checkpoint was continued: over for now, not finished.
 */
export const TERMINAL_STATES: readonly ThreadState[] = ["idle", "done", "failed", "cancelled"];
export const isTerminal = (s: ThreadState | undefined): boolean =>
  s !== undefined && TERMINAL_STATES.includes(s);
/** A run is open while the thread is queued, working or (under a gate) being verified. */
export const isActive = (s: ThreadState | undefined): boolean =>
  s === "queued" || s === "working" || s === "verifying";
