/**
 * The mock's copy of the orchestrator's projection of the event log to AG-UI
 * (docs/api/agui.md, `orch-agui-projection`): the same frames, ids and resume points, for the
 * event kinds the mock's scripts emit. `golden.test.ts` replays every scenario of
 * docs/api/examples through the mock and requires the frames of `agui/<name>.agui.json`, so this
 * cannot drift from the real one unnoticed.
 */

import { previewOf } from "./files";
import { type QuestionSet, responseSchema, setMetadata, textAsk } from "./questions";
import type { components } from "./schema-types";
import { UsageFold } from "./usage";

type Event = components["schemas"]["Event"];
type ThreadState = components["schemas"]["ThreadState"];
type CheckSource = components["schemas"]["CheckSource"];
type ArtifactFile = components["schemas"]["ArtifactFile"];

type Ev = Record<string, unknown> & { type: string };

/** The events of a helper session (ADR 0072): they say a card and move neither the thread's state nor its invocation. */
const SESSION_KINDS: readonly string[] = [
  "child_session_opened",
  "child_session_reported",
  "child_session_closed",
  "child_session_start_asked",
  "child_session_start_ended",
  "child_session_close_asked",
  "child_session_state",
];
const isSessionKind = (kind: string): boolean => SESSION_KINDS.includes(kind);
export type Frame = { id?: number; event: Ev };

/** The seven kinds of a team's log (ADR 0074) that say no frame of their own: the hand-off's two, the checkpoint's and the members' (`vymalo.team`) are the projection's. A `turn_finished` that failed with a `reason` is said too. */
const TEAM_QUIET: ReadonlySet<string> = new Set([
  "team_formed",
  "team_member_added",
  "team_member_removed",
  "turn_started",
  "turn_finished",
  "fan_in",
  "team_capped",
]);

/** What a hand-off's card says, as the last event left it. */
type HandoffCard = {
  proposal: number;
  from: string;
  to: string[];
  note?: string;
  autoAfter?: number;
  expiresAfter?: number;
};

/** What a checkpoint's card says (ADR 0074 decision 11, amended 2026-12-13). */
type CheckpointCard = { checkpoint: number; member: string; reason: string };

/** The verification gate a thread's job runs under (ADR 0018): `require` is in the order of the sources. */
export type GateInfo = {
  require: CheckSource[];
  maxAttempts: number;
  /** The agent that verifies, when `verifier` is required (`meta.gate.verifier` of the real projection). */
  verifier?: string;
};

export type ThreadInfo = {
  threadId: string;
  title: string;
  /** The description the thread has (ADR 0035); absent when it has none. Part of every snapshot that has one. */
  description?: string;
  target: { agentId: string; release?: string };
  /** Absent: no gate, so no `job` and a run that ends at the agent's `completed`. */
  gate?: GateInfo;
  /**
   * The helper session this thread is, when it is a child thread (ADR 0072): the child's own
   * `vymalo.session` card says it. Absent for any other thread.
   */
  child?: { agent: string; keepOpen: boolean };
};

/** What `Thread.job` and the `job` of a `STATE_SNAPSHOT` say (`orchestrator/schema/chat`, `ThreadJob`). */
export type Job = components["schemas"]["ThreadJob"];

/** Which UI catalog (ADR 0023), without its contents: `thread.uiCatalog` of the state snapshot. */
export type CatalogRef = { catalogId: string; version: number; digest: string };

/**
 * What a thread knows of the catalogs its screens sent: the digests recorded and the current
 * one, the highest version (the rule of `UiCatalogLedger::observe` of the real core). A digest the
 * thread knows changes nothing; an unseen one is recorded and becomes current when the thread had
 * none, or its version is at least the current one's (the same version with another digest: the
 * later wins). An older version is recorded, never current.
 */
export class CatalogLedger {
  current: CatalogRef | undefined;
  private readonly seen = new Set<string>();

  knows(digest: string): boolean {
    return this.seen.has(digest);
  }

  observe(ref: CatalogRef): { recorded: boolean; becameCurrent: boolean } {
    if (this.seen.has(ref.digest)) return { recorded: false, becameCurrent: false };
    this.seen.add(ref.digest);
    const becameCurrent = this.current === undefined || ref.version >= this.current.version;
    if (becameCurrent) this.current = ref;
    return { recorded: true, becameCurrent };
  }
}

/** The reference a `ui_catalog` event's data names, when it is well formed. */
export function catalogRefOf(data: unknown): CatalogRef | undefined {
  if (typeof data !== "object" || data === null) return undefined;
  const { catalogId, version, digest } = data as Record<string, unknown>;
  if (typeof catalogId !== "string" || typeof digest !== "string") return undefined;
  if (typeof version !== "number" || !Number.isInteger(version)) return undefined;
  return { catalogId, version, digest };
}

/** The requester of a run already holds the user messages its own request carried. */
export type Audience = { skipUserMessageIds?: ReadonlySet<string> };

export const actorMetaOf = (actor: Event["actor"]) => ({
  "vymalo.actor": {
    type: actor.type,
    name: actor.name,
    ...(actor.revision ? { revision: actor.revision } : {}),
  },
});
const actorMeta = (e: Event) => actorMetaOf(e.actor);

const str = (v: unknown): string | undefined => (typeof v === "string" ? v : undefined);

type Invocation = { id: string; event: Event; member?: string };

/** One member of a team thread (ADR 0074): a name, the agent behind it and its role. */
type TeamMember = { name: string; agent: string; role: string };

/** The members of a team thread and the turns that run (`vymalo.team`, slice T8b). */
type Roster = { lead?: string; members: TeamMember[]; running: Set<string> };

const teamMemberOf = (v: unknown): TeamMember | null => {
  if (typeof v !== "object" || v === null) return null;
  const m = v as Record<string, unknown>;
  if (typeof m.name !== "string" || typeof m.agent !== "string") return null;
  return { name: m.name, agent: m.agent, role: typeof m.role === "string" ? m.role : "" };
};

/**
 * A step of the agent's work that has not ended (ADR 0025): what the projection says about it, so
 * that every later event of the step says it again as the same activity (the real projection's
 * `StepView`).
 */
type StepView = {
  /** The seq of the step's first event: `step-<seq>` is its activity and `sub-step-<seq>` its subagent. */
  seq: number;
  data: Record<string, unknown>;
  startedAt: string;
  actor: Event["actor"];
  path: string[];
  /** Its subagent, for a sub-agent step, and the subagent it was started in. */
  sub?: string;
  parent?: string;
  /** Its `SUBAGENT_STARTED` is open in the run that is open. */
  subOpen: boolean;
};
/**
 * An agent the thread's agent asked that has not answered yet (ADR 0026): what the projection says
 * about it, so its end says it again as the same activity (the real projection's `AskView`).
 */
type AskView = {
  /** The ask as `ask_started` said it: `ask`, `agent`, `by`, `depth`, `text`, `stepId`, `parentStepId?`. */
  data: Record<string, unknown>;
  startedAt: string;
  /** The asked agent: the actor of its subagent, and of its end. */
  actor: Event["actor"];
  /** Its subagent, `sub-ask-<n>`, and the subagent that asked. */
  sub: string;
  parent?: string;
  /** Its `SUBAGENT_STARTED` is open in the run that is open. */
  subOpen: boolean;
};
/**
 * A helper session of the thread (ADR 0072): a subagent of the agent's invocation while a round runs
 * and a `vymalo.session` card for as long as the thread lives (the real projection's `SessionView`).
 * Its subagent id and card id come from the seq of its `child_session_opened`.
 */
type SessionView = {
  /** `seq` of the `child_session_opened`. */
  seq: number;
  session: string;
  /** The child thread that holds the session's log. */
  thread: string;
  agent: string;
  description: string;
  keepOpen: boolean;
  /** Who said the session (the thread's agent): the actor of its subagent. */
  actor: Event["actor"];
  state: "working" | "idle" | "closed";
  round?: number;
  report?: string;
  /** The round and outcome last projected: a report that says the same, or an earlier round, is said already. */
  last?: { round: number; report: string };
  closed: boolean;
  /** Its subagent is open in the run that is open. */
  subOpen: boolean;
  /** `sub-session-<opened seq>`, then `sub-session-<opened seq>-<seq of the report>` for each later start. */
  sub: string;
  /** The invocation open when the subagent was last started: none when none was. */
  parent?: string;
  startedAt: string;
  by?: string;
};
/** A start a person asked for (ADR 0072), kept to say its outcome on the same card. */
type StartView = { agent: string; description: string; keepOpen: boolean };
type Open = { runId: string };

/** How the verifier's subagent ends: with its verdict, or without one (the round ended elsewhere). */
type VerifierClose = { passed: boolean } | "abandoned";

const SURFACE_OPS = ["createSurface", "updateComponents", "updateDataModel", "deleteSurface"];

/** The surface an A2UI message is about, and what it does: null for anything that is not a message. */
export function inspectOperation(
  op: unknown,
): { surfaceId: string; op: string; version: string } | null {
  if (typeof op !== "object" || op === null || Array.isArray(op)) return null;
  const rec = op as Record<string, unknown>;
  const keys = Object.keys(rec).filter((k) => k !== "version");
  const key = keys[0];
  if (typeof rec.version !== "string" || keys.length !== 1 || !key || !SURFACE_OPS.includes(key)) {
    return null;
  }
  const body = rec[key];
  const id =
    typeof body === "object" && body !== null
      ? (body as Record<string, unknown>).surfaceId
      : undefined;
  return typeof id === "string" ? { surfaceId: id, op: key, version: rec.version } : null;
}

/** The surfaces a log has now, with the version each speaks (deleted ones are gone). */
export function surfacesOf(log: readonly Event[]): Map<string, string> {
  const out = new Map<string, string>();
  for (const e of log) {
    if (e.kind !== "ui_surface" || !Array.isArray(e.data.operations)) continue;
    for (const op of e.data.operations) {
      const info = inspectOperation(op);
      if (!info) continue;
      if (info.op === "deleteSurface") out.delete(info.surfaceId);
      else if (!out.has(info.surfaceId)) out.set(info.surfaceId, info.version);
    }
  }
  return out;
}

/**
 * The trusted cards a log has (ADR 0083): the `messageId` of every `trusted_request` (`trusted-<seq>`). A receipt is a
 * `ui_action` whose `surfaceId` names the card the person answered, and a card is not a surface.
 */
export function trustedCardsOf(log: readonly Event[]): Set<string> {
  const out = new Set<string>();
  for (const e of log) if (e.kind === "trusted_request") out.add(`trusted-${e.seq}`);
  return out;
}

type Surface = { messageId: string; operations: unknown[] };

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

// ---- the core's `recognise_artifact`, ported (orch-core `gate.rs`) ---------------------------

/** A full commit hash: 40 or 64 lower-case hex digits (`is_commit_hash`). */
const isCommitHash = (s: string) => /^(?:[0-9a-f]{40}|[0-9a-f]{64})$/.test(s);

const utf8Length = (s: string) => new TextEncoder().encode(s).length;

/** Whether git accepts `name` as a branch name (`is_branch_name`). */
export function isBranchName(name: string): boolean {
  if (
    name === "" ||
    utf8Length(name) > 255 ||
    name === "@" ||
    name.startsWith("-") ||
    name.endsWith(".") ||
    name.includes("..") ||
    name.includes("@{") ||
    name.includes("//")
  ) {
    return false;
  }
  // biome-ignore lint/suspicious/noControlCharactersInRegex: git refuses control characters
  if (/[\s\u0000-\u001f\u007f`~^:?*[\\]/.test(name)) return false;
  return name
    .split("/")
    .every((part) => part !== "" && !part.startsWith(".") && !part.endsWith(".lock"));
}

function scpToPath(rest: string): string {
  const slash = rest.indexOf("/");
  const [authority, path] = slash < 0 ? [rest, ""] : [rest.slice(0, slash), rest.slice(slash + 1)];
  const colon = authority.indexOf(":");
  if (colon < 0) return rest;
  const host = authority.slice(0, colon);
  const after = authority.slice(colon + 1);
  if (after === "" || /^\d+$/.test(after)) return rest;
  return `${host}/${path === "" ? after : `${after}/${path}`}`;
}

/** The `host/owner/name` key of a repository address (`repo_key`): lower case, no `.git`. */
export function repoKey(raw: string): string | undefined {
  const lowered = raw.trim().toLowerCase();
  // biome-ignore lint/suspicious/noControlCharactersInRegex: an address has no control characters
  if (/[\s\u0000-\u001f\u007f]/.test(lowered)) return undefined;
  const sep = lowered.indexOf("://");
  const scheme = sep < 0 ? undefined : lowered.slice(0, sep);
  let rest = sep < 0 ? lowered : lowered.slice(sep + 3);
  rest = rest.split(/[?#]/)[0] ?? "";
  if (scheme === undefined) rest = scpToPath(rest);
  const parts = rest.split("/");
  let host = (parts[0] ?? "").split("@").pop() ?? "";
  const port =
    scheme === "https" ? ":443" : scheme === "http" ? ":80" : scheme === "ssh" ? ":22" : "";
  if (port && host.endsWith(port)) host = host.slice(0, -port.length);
  if (host === "") return undefined;
  const segments = parts.slice(1).filter((s) => s !== "");
  if (segments.some((s) => s === "." || s === "..")) return undefined;
  const last = segments.length - 1;
  if (last < 0) return undefined;
  const lastSegment = segments[last] ?? "";
  if (lastSegment.endsWith(".git")) segments[last] = lastSegment.slice(0, -4);
  if (segments.length < 2 || segments.some((s) => s === "")) return undefined;
  return `${host}/${segments.join("/")}`;
}

const parseObject = (text: unknown): Record<string, unknown> | undefined => {
  if (typeof text !== "string") return undefined;
  try {
    const value: unknown = JSON.parse(text);
    return isRecord(value) ? value : undefined;
  } catch {
    return undefined;
  }
};

/** The URL of a pull request artifact, when it is one and its URL is usable (`pull_request_url`). */
export function pullRequestUrl(name: string, uri: unknown, text: unknown): string | undefined {
  if (name.replace(/[_-]/g, " ").toLowerCase().trim() !== "pull request") return undefined;
  const payload = parseObject(text);
  const url =
    typeof uri === "string" ? uri : (str(payload?.url) ?? str(payload?.html_url) ?? undefined);
  if (url === undefined) return undefined;
  const authority = url.startsWith("https://")
    ? url.slice("https://".length).split(/[/?#]/)[0]
    : undefined;
  const plausible =
    utf8Length(url) <= 2048 &&
    authority !== undefined &&
    authority !== "" &&
    !authority.includes("@") &&
    // biome-ignore lint/suspicious/noControlCharactersInRegex: a link has no control characters
    !/[\s\u0000-\u001f\u007f-\u009f\\]/.test(url);
  return plausible ? url : undefined;
}

/** The repository and number a pull request URL names (`pull_request_location`), else nothing. */
function pullRequestLocation(url: string): { repository: string; number: number } | undefined {
  const path = url.split(/[?#]/)[0] ?? "";
  for (const marker of ["/-/merge_requests/", "/merge_requests/", "/pulls/", "/pull/"]) {
    const at = path.lastIndexOf(marker);
    if (at < 0) continue;
    const digits = path.slice(at + marker.length).split("/")[0] ?? "";
    const repository = repoKey(path.slice(0, at));
    if (!/^\d+$/.test(digits) || repository === undefined) return undefined;
    return { repository, number: Number(digits) };
  }
  return undefined;
}

/**
 * What a `vymalo.artifact` adds to the artifact as sent: its `kind` and the fields a card needs
 * (the real projection's `typed_artifact`). A `branch` or `checks` artifact that cannot be used is
 * a `file`.
 */
export function typedArtifact(
  name: unknown,
  uri: unknown,
  text: unknown,
  file?: ArtifactFile,
  mimeType?: unknown,
  threadId?: string,
): Record<string, unknown> {
  // a file the artifact store keeps (ADR 0032): where to fetch it, how big, what a preview is
  if (file !== undefined && threadId !== undefined) {
    return {
      kind: "file",
      href: `/api/threads/${threadId}/artifacts/${file.sha256}`,
      sha256: file.sha256,
      size: file.size,
      ...(file.filename !== undefined ? { filename: file.filename } : {}),
      preview: previewOf(typeof mimeType === "string" ? mimeType : undefined),
    };
  }
  const n = typeof name === "string" ? name : "";
  const url = pullRequestUrl(n, uri, text);
  if (url !== undefined) {
    const payload = parseObject(text);
    // where the link goes is what the URL says: never the payload's repository and number
    const location = pullRequestLocation(url);
    const number = location?.number;
    const repository = location?.repository;
    const branch = str(payload?.branch)?.trim();
    return {
      kind: "pull_request",
      url,
      ...(number !== undefined ? { number } : {}),
      ...(repository !== undefined ? { repository } : {}),
      ...(branch !== undefined && isBranchName(branch) ? { branch } : {}),
    };
  }
  const payload = n === "branch" || n === "checks" ? parseObject(text) : undefined;
  const commit = str(payload?.commit)?.toLowerCase();
  if (payload && commit !== undefined && isCommitHash(commit)) {
    if (n === "branch") {
      const repository =
        typeof payload.repository === "string" ? repoKey(payload.repository) : undefined;
      const branch = str(payload.branch)?.trim();
      if (repository !== undefined && branch && isBranchName(branch)) {
        return { kind: "branch", repository, branch, shortSha: commit.slice(0, 7), sha: commit };
      }
    } else if (
      typeof payload.passed === "boolean" &&
      (payload.findings === undefined ||
        payload.findings === null ||
        Array.isArray(payload.findings))
    ) {
      return { kind: "checks", passed: payload.passed, shortSha: commit.slice(0, 7), sha: commit };
    }
  }
  return { kind: "file" };
}

/** The commit of a `branch` artifact (what `job.sha` needs of `recognise_artifact`). */
function pushedCommit(name: unknown, uri: unknown, text: unknown): string | undefined {
  const typed = typedArtifact(name, uri, text);
  return typed.kind === "branch" ? (typed.sha as string) : undefined;
}

/** What a logged reasoning says when the log did not keep all of it (the real projection's `REASONING_CUT_NOTE`). */
export const REASONING_CUT_NOTE = "[the rest of the reasoning was not kept]";

export class Projector {
  private state: ThreadState | undefined;
  private run: Open | null = null;
  private invocation: Invocation | null = null;
  /** The verifier's invocation, while a verification waits for its verdict (ADR 0018). */
  private verifier: Invocation | null = null;
  /** A suspended invocation continues under the same id when the thread does. */
  private suspended: Invocation | null = null;
  private interrupt: {
    id: string;
    reason: string;
    message?: string;
    sub: string;
    questions?: QuestionSet;
    /** A hand-off's interrupt (ADR 0074): answered by `decideHandoff`, so it has no questions and no schema. */
    handoff?: true;
    /** A checkpoint's interrupt (ADR 0074): answered by `decideCheckpoint`, so it too has no questions and no schema. */
    checkpoint?: true;
  } | null = null;
  /** The members of the team and the turns that run (ADR 0074, `vymalo.team`). */
  private roster: Roster = { members: [], running: new Set() };
  /** The team's hand-off that waits for the person (ADR 0074): what its card said last. */
  private handoff: HandoffCard | null = null;
  /** How many `handoff_proposed` events the log has had: the number of a proposal written before numbers. */
  private handoffsSeen = 0;
  /** The team's checkpoint that waits for the person (ADR 0074): what its card said last. */
  private checkpoint: CheckpointCard | null = null;
  /** How many checkpoints the log has had: the number of one written before numbers. */
  private checkpointsSeen = 0;
  private failure: { message: string; code: string } | null = null;
  private lastWasError = false;
  private openText: { id: string; said: string } | null = null;
  /** The ids of the reasoning the log has said (ADR 0044): live reasoning for one is late. */
  private readonly reasoningIds = new Set<string>();
  private readonly said = new Set<string>();
  /** The operations received so far per live surface: every snapshot carries the whole surface. */
  private readonly surfaces = new Map<string, Surface>();
  /** The UI catalogs the log recorded, and which is current (ADR 0023); a fork starts with none. */
  private catalog = new CatalogLedger();
  /** Where the thread was forked from, once its `thread_forked` is read: every snapshot says so (ADR 0029). */
  private forkedFrom: { threadId: string; seq: number; kind: string } | undefined;
  /**
   * The MCP servers attached to the thread now (ADR 0024), by id: folded from `tools_attached` and
   * `tools_detached`. They belong to the conversation, so a new job keeps them; every snapshot
   * says them as `thread.tools` (sorted, no member when there are none).
   */
  private readonly tools = new Set<string>();
  /** The thread's memory switch (ADR 0091), folded from `memory_switched`: `thread.memory` while it is on. */
  private memory = false;
  /** Which job of the thread the log is in (from 1; `job_started` moves it, ADR 0020). */
  private jobNumber = 1;
  /** The attempt the agent is on, and the commit it pushed in it (`job` of the snapshot). */
  private attempt = 1;
  private sha: string | undefined;
  /** How many verifications have started: the agent's `completed` under a gate starts one. */
  private verification = 0;
  /** A source failed and nothing has answered it yet: an `error` that follows is the gate out of attempts. */
  private checksFailed = false;
  /**
   * A message stopped the job (`user_message` with `delivery: interrupt`, ADR 0036) and the job has
   * not been replaced yet: the core judges nothing of it, so no verification starts at the stopped
   * task's `completed`, and a task that asks is logged with no interrupt. Cleared by `job_started`,
   * by any `thread_state` and by an `error` of the orchestrator's that cannot be retried.
   */
  private stopping = false;
  /** The actor of the agent's last event: a rework starts the next attempt's invocation as it. */
  private lastAgent: Event["actor"] | undefined;
  /** The open invocation's last final agent message: a status with the same words says nothing more. */
  private lastFinal: string | undefined;
  /** The steps that have not ended, by id (ADR 0025). */
  private readonly steps = new Map<string, StepView>();
  /** The asks that have not ended, by number (ADR 0026): each one a subagent of its own. */
  private readonly asks = new Map<number, AskView>();
  /** The helper sessions the log has opened, by the agent's id (ADR 0072): they belong to the thread, not to a job. */
  private readonly sessions = new Map<string, SessionView>();
  /** The starts a person asked for that have not ended, by request. */
  private readonly starts = new Map<string, StartView>();
  /** A child thread's own session, as the log says it now (`session-self`). */
  private ownSession: {
    state?: "working" | "idle" | "closed";
    closing: boolean;
    closeAsked: boolean;
  } = { closing: false, closeAsked: false };
  /** The time of the event being applied, for the frames that close what is open. */
  private now = "";
  /** The thread's token usage (ADR 0056), folded for the run's accounting (`usage` of its end). */
  private readonly usage = new UsageFold();

  constructor(private info: ThreadInfo) {}

  get runOpen(): boolean {
    return this.run !== null;
  }

  /**
   * The agent's invocation, while one is open: its subagent run id, its name and its actor. What
   * the live words of a reply are attributed to (the real projection's `open_invocation`).
   */
  openInvocation(): { id: string; name: string; actor: Event["actor"] } | undefined {
    return this.invocation
      ? {
          id: this.invocation.id,
          name: this.invocation.event.actor.name,
          actor: this.invocation.event.actor,
        }
      : undefined;
  }

  /** Whether the log has said an agent message with this id: live text for it is late. */
  hasMessage(id: string): boolean {
    if (this.openText?.id === id) return true;
    for (const key of this.said) if (key.startsWith(`${id}\0`)) return true;
    return false;
  }

  /** Whether the log has said the reasoning with this id (ADR 0044): live reasoning for it is late. */
  hasReasoning(id: string): boolean {
    return this.reasoningIds.has(id);
  }

  /** Where the job stands, when the thread has a gate. */
  job(): Job | undefined {
    const gate = this.info.gate;
    if (!gate || gate.require.length === 0) return undefined;
    return {
      ...(this.jobNumber > 1 ? { number: this.jobNumber } : {}),
      attempt: this.attempt,
      maxAttempts: gate.maxAttempts,
      gate: [...gate.require],
      ...(this.sha !== undefined ? { sha: this.sha } : {}),
    };
  }

  /**
   * The thread's next job starts (ADR 0020): the finished one is forgotten (attempt 1, nothing
   * pushed, no surface to act on). The verification count goes on, as the core's does.
   */
  private beginJob(number: number) {
    this.jobNumber = number;
    this.state = "queued";
    this.forgetJob();
  }

  /** What a finished job leaves behind and the next must not inherit (the real projection's `forget_job`). */
  private forgetJob() {
    this.stopping = false;
    this.attempt = 1;
    this.sha = undefined;
    this.checksFailed = false;
    this.interrupt = null;
    this.failure = null;
    this.suspended = null;
    this.surfaces.clear();
    this.steps.clear();
    this.asks.clear();
  }

  /**
   * The thread began as a copy of another (the real projection's `on_thread_forked`, ADR 0029): a
   * run the copy left open is closed as cancelled, the finished job and the UI catalog are
   * forgotten, the title is the parent's and every snapshot from here on says where the thread
   * came from; a run of its own holds the marker `vymalo.fork` and ends in success.
   */
  private onThreadForked(e: Event, out: Ev[]) {
    const d = e.data as {
      from: { threadId: string; seq: number };
      kind: string;
      title: string;
      description?: string;
      target: { agentId: string; release?: string };
    };
    this.state = "done";
    // the fork has its parent's title and description as they were when it was made
    this.info = { ...this.info, title: d.title, description: d.description || undefined };
    this.forkedFrom = { threadId: d.from.threadId, seq: d.from.seq, kind: d.kind };
    const threadId = this.info.threadId;
    if (this.run) {
      if (this.openText) {
        out.push({ type: "TEXT_MESSAGE_END", messageId: this.openText.id });
        this.openText = null;
      }
      this.closeVerifier("abandoned", out);
      if (this.invocation) {
        this.closeSteps("canceled", out);
        out.push(Projector.canceledSubagent(this.invocation.id));
      }
      this.suspendSessions(undefined, out);
      out.push(this.snapshot());
      out.push(
        this.withUsage({
          type: "RUN_FINISHED",
          threadId,
          runId: this.run.runId,
          outcome: { type: "cancelled" },
        }),
      );
      this.run = null;
      this.invocation = null;
    }
    this.forgetJob();
    this.catalog = new CatalogLedger();
    this.lastFinal = undefined;
    this.lastWasError = false;
    const runId = `run-${e.seq}`;
    out.push({ type: "RUN_STARTED", threadId, runId, protocolVersion: "1.0" });
    out.push({
      type: "ACTIVITY_SNAPSHOT",
      messageId: `fork-${e.seq}`,
      activityType: "vymalo.fork",
      content: {
        from: { threadId: d.from.threadId, seq: d.from.seq },
        kind: d.kind,
        title: d.title,
        target: d.target,
        at: e.at,
      },
      metadata: actorMeta(e),
    });
    // the fork has no sessions of its own (ADR 0072): the cards it copied are closed in it
    const copied = [...this.sessions.values()]
      .filter((v) => !v.closed)
      .sort((a, b) => a.seq - b.seq);
    this.sessions.clear();
    for (const view of copied) out.push(this.sessionCard({ ...view, state: "closed" }, e));
    out.push(this.snapshot());
    out.push(
      this.withUsage({ type: "RUN_FINISHED", threadId, runId, outcome: { type: "success" } }),
    );
  }

  /**
   * An imported conversation (the real projection's `on_thread_imported`, `thread-import/v1`): a run of its own that says each
   * turn as a text message, a person's as `user` and an agent's as `assistant`, with the metadata `imported: true`, then the
   * snapshot and `RUN_FINISHED`. The words are plain text. The thread is done, and its next message starts the first job.
   */
  private onThreadImported(e: Event, out: Ev[]) {
    const d = e.data as {
      title?: string;
      turns?: { role: string; name?: string; text: string; at?: string }[];
    };
    this.state = "done";
    if (typeof d.title === "string") this.info = { ...this.info, title: d.title };
    if (this.run) {
      if (this.openText) {
        out.push({ type: "TEXT_MESSAGE_END", messageId: this.openText.id });
        this.openText = null;
      }
      out.push(this.snapshot());
      out.push(
        this.withUsage({
          type: "RUN_FINISHED",
          threadId: this.info.threadId,
          runId: this.run.runId,
          outcome: { type: "cancelled" },
        }),
      );
      this.run = null;
      this.invocation = null;
    }
    this.forgetJob();
    this.lastFinal = undefined;
    const threadId = this.info.threadId;
    const runId = `run-${e.seq}`;
    out.push({ type: "RUN_STARTED", threadId, runId, protocolVersion: "1.0" });
    (d.turns ?? []).forEach((turn, n) => {
      const messageId = `imported-${e.seq}-${n}`;
      out.push({
        type: "TEXT_MESSAGE_START",
        messageId,
        role: turn.role === "agent" ? "assistant" : "user",
        metadata: {
          imported: true,
          ...(turn.name ? { name: turn.name } : {}),
          ...(turn.at ? { at: turn.at } : {}),
        },
      });
      out.push({ type: "TEXT_MESSAGE_CONTENT", messageId, delta: turn.text });
      out.push({ type: "TEXT_MESSAGE_END", messageId });
    });
    out.push(this.snapshot());
    out.push(
      this.withUsage({ type: "RUN_FINISHED", threadId, runId, outcome: { type: "success" } }),
    );
  }

  /**
   * MCP servers were attached to the thread, or detached from it (the real projection's `on_tools`,
   * ADR 0024). Inside a run: the new `STATE_SNAPSHOT`, then the `vymalo.tools` card. Outside any
   * run, with the thread active: the run opens (its own snapshot says the new set), then the card.
   * With the thread finished or waiting: a run of its own, the card, the snapshot and the run's
   * close by the state the thread is in, which the web drops as material-less. Ids only.
   */
  private onTools(e: Event, out: Ev[]) {
    const ids = Array.isArray(e.data.servers)
      ? e.data.servers.filter((s): s is string => typeof s === "string")
      : [];
    const attached = e.kind === "tools_attached";
    for (const id of ids) {
      if (attached) this.tools.add(id);
      else this.tools.delete(id);
    }
    const card = this.activity(e, "vymalo.tools", { [attached ? "attached" : "detached"]: ids });
    const active =
      this.state === "queued" || this.state === "working" || this.state === "verifying";
    const threadId = this.info.threadId;
    if (this.run) {
      out.push(this.snapshot());
      out.push(card);
      return;
    }
    const runId = `run-${e.seq}`;
    out.push({ type: "RUN_STARTED", threadId, runId, protocolVersion: "1.0" });
    this.run = { runId };
    if (active) {
      out.push(this.snapshot());
      out.push(card);
      return;
    }
    out.push(card);
    this.suspendSessions(undefined, out);
    out.push(this.snapshot());
    out.push(this.runEnd());
    this.run = null;
    this.invocation = null;
  }

  private snapshot(): Ev {
    const job = this.job();
    return {
      type: "STATE_SNAPSHOT",
      snapshot: {
        ...(job ? { job } : {}),
        thread: {
          ...(this.jobNumber > 1 ? { jobNumber: this.jobNumber } : {}),
          ...(this.catalog.current ? { uiCatalog: this.catalog.current } : {}),
          ...(this.forkedFrom ? { forkedFrom: this.forkedFrom } : {}),
          ...(this.tools.size > 0 ? { tools: [...this.tools].sort() } : {}),
          ...(this.memory ? { memory: true } : {}),
          state: this.state,
          title: this.info.title,
          ...(this.info.description ? { description: this.info.description } : {}),
          target: {
            agentId: this.info.target.agentId,
            ...(this.info.target.release ? { release: this.info.target.release } : {}),
          },
        },
      },
    };
  }

  /** What a cursor inside an open run starts with: the run, its invocation and the thread state. */
  preamble(): Frame[] {
    if (!this.run) return [];
    const out: Ev[] = [
      {
        type: "RUN_STARTED",
        threadId: this.info.threadId,
        runId: this.run.runId,
        protocolVersion: "1.0",
      },
    ];
    if (this.invocation) out.push(this.startedEvent(this.invocation));
    if (this.verifier) out.push(this.startedEvent(this.verifier));
    // the step subagents that are open, parents first: what a step says next is attributed to one
    for (const id of this.openStepSubagents(true)) {
      const step = this.steps.get(id);
      if (step) out.push(this.stepStarted(step));
    }
    // and the asks that are open, parents first: what the asked agent's steps say next is
    // attributed to one of them
    for (const n of this.openAskSubagents(true)) {
      const ask = this.asks.get(n);
      if (ask) out.push(this.askStarted(ask));
    }
    // and the sessions whose round runs
    for (const view of [...this.sessions.values()]
      .filter((v) => v.subOpen)
      .sort((a, b) => a.seq - b.seq)) {
      out.push(this.sessionStarted(view));
    }
    out.push(this.snapshot());
    return out.map((event) => ({ event }));
  }

  // ---- token usage (ADR 0056, the real projection's `on_model_usage`) -------------------------

  /**
   * One call's tokens (`model_usage`) or a task's totals (`model_usage_total`): folded for the run's
   * accounting and, inside a run, a `CUSTOM` `vymalo.usage` or `vymalo.usage_total` whose value is the
   * event's data with `by` and `at`, attributed to the subagent the path names while it is open,
   * else the invocation. Usage opens no run of its own: a thread that waits or is finished folds it
   * and says nothing; an active thread with no run open opens it.
   */
  private onUsage(e: Event, out: Ev[]) {
    const active =
      this.state === "queued" || this.state === "working" || this.state === "verifying";
    if (!this.run && active) this.openRun(e, out);
    const inRun = this.run !== null;
    const d = e.data as Record<string, unknown>;
    const total = e.kind === "model_usage_total";
    if (total) this.usage.total(d, inRun);
    else this.usage.call(d, inRun);
    if (!inRun) return;
    const path = Array.isArray(d.path)
      ? d.path.filter((p): p is string => typeof p === "string")
      : [];
    const sub = this.enclosingRun(path);
    out.push({
      type: "CUSTOM",
      name: total ? "vymalo.usage_total" : "vymalo.usage",
      value: { ...d, by: this.usageBy(String(d.agent), path), at: e.at },
      ...(sub ? { subagentRunId: sub } : {}),
      metadata: actorMeta(e),
    });
  }

  /** Who spent the tokens of a path: the nearest ask, else the nearest open sub-agent step, else the agent. */
  private usageBy(agent: string, path: readonly string[]): { kind: string; name: string } {
    for (const id of [...path].reverse()) {
      if (/^ask-\d+$/.test(id)) return { kind: "ask", name: agent };
      const step = this.steps.get(id);
      if (step && step.data.kind === "subagent")
        return { kind: "subagent", name: String(step.data.label) };
    }
    return { kind: "agent", name: agent };
  }

  // ---- steps (ADR 0025, the real projection's `on_agent_step`) -------------------------------

  /** The subagent a step with `path` is attributed to: the nearest ancestor whose subagent is open, else the invocation. */
  private enclosingRun(path: readonly string[]): string | undefined {
    for (const id of [...path].reverse()) {
      const run = this.runOf(id);
      if (run) return run;
    }
    return this.invocation?.id;
  }

  /** The subagent of the step or ask `id`, while it is open: a sub-agent step's, or an ask's (`ask-<n>`). */
  private runOf(id: string): string | undefined {
    const step = this.steps.get(id);
    if (step) return step.subOpen ? step.sub : undefined;
    const n = /^ask-(\d+)$/.exec(id)?.[1];
    const ask = n === undefined ? undefined : this.asks.get(Number(n));
    return ask?.subOpen ? ask.sub : undefined;
  }

  /** The `vymalo.step` snapshot of the step `id` as it stands, at the time of the event being applied. */
  private stepActivity(id: string): Ev | undefined {
    const step = this.steps.get(id);
    if (!step) return undefined;
    const subagentRunId = this.enclosingRun(step.path);
    return {
      type: "ACTIVITY_SNAPSHOT",
      messageId: `step-${step.seq}`,
      activityType: "vymalo.step",
      content: { ...step.data, startedAt: step.startedAt, at: this.now },
      replace: true,
      ...(subagentRunId ? { subagentRunId } : {}),
      metadata: actorMetaOf(step.actor),
    };
  }

  /** `SUBAGENT_STARTED` of a step's subagent, in the subagent it was started in. */
  private stepStarted(step: StepView): Ev {
    return {
      type: "SUBAGENT_STARTED",
      subagentRunId: step.sub,
      name: step.data.label,
      ...(step.parent ? { parentSubagentRunId: step.parent } : {}),
      metadata: actorMetaOf(step.actor),
    };
  }

  /** The ids of the steps whose subagent is open: outermost first, or deepest first. */
  private openStepSubagents(parentsFirst: boolean): string[] {
    const open = [...this.steps.values()]
      .filter((s) => s.subOpen)
      .sort((a, b) => a.path.length - b.path.length || a.seq - b.seq);
    if (!parentsFirst) open.reverse();
    return open.map((s) => String(s.data.id));
  }

  /** A subagent that was cut short (the 1.0 outcome union has no cancelled member). */
  private static canceledSubagent(id: string | undefined): Ev {
    return { type: "SUBAGENT_FINISHED", subagentRunId: id, result: { status: "canceled" } };
  }

  /**
   * The invocation is closing: what it still has open ends first, deepest first. When it suspends,
   * the step subagents suspend with it (and are not started again); otherwise every step that has
   * not ended is canceled, as a snapshot (no spinner stays) and, for a sub-agent step, as the end
   * of its subagent.
   */
  private closeSteps(how: "suspended" | "canceled", out: Ev[]) {
    this.closeStepsOnly(how, out);
    this.closeAsks(how, out);
    // the sessions whose round runs under the invocation that is closing go on without it
    if (this.invocation) this.suspendSessions(this.invocation.id, out);
  }

  private closeStepsOnly(how: "suspended" | "canceled", out: Ev[]) {
    if (how === "suspended") {
      for (const id of this.openStepSubagents(false)) {
        const step = this.steps.get(id);
        if (!step) continue;
        step.subOpen = false;
        out.push({
          type: "SUBAGENT_FINISHED",
          subagentRunId: step.sub,
          outcome: { type: "suspended" },
        });
      }
      return;
    }
    const deepestFirst = [...this.steps.values()]
      .sort((a, b) => a.path.length - b.path.length || a.seq - b.seq)
      .reverse()
      .map((s) => String(s.data.id));
    for (const id of deepestFirst) {
      const step = this.steps.get(id);
      if (!step) continue;
      step.data = { ...step.data, state: "canceled" };
      const snap = this.stepActivity(id);
      if (snap) out.push(snap);
      if (step.subOpen) out.push(Projector.canceledSubagent(step.sub));
      step.subOpen = false;
    }
    this.steps.clear();
  }

  // ---- asks (ADR 0026, the real projection's `on_ask_started` and `on_ask_finished`) ---------

  /** Whether `id` names a subagent that is open now: the invocation, an ask or a sub-agent step. */
  private runIsOpen(id: string | undefined): boolean {
    if (id === undefined) return false;
    return (
      this.invocation?.id === id ||
      [...this.asks.values()].some((a) => a.subOpen && a.sub === id) ||
      [...this.steps.values()].some((s) => s.subOpen && s.sub === id)
    );
  }

  /** `SUBAGENT_STARTED` of an ask's subagent, under the subagent that asked. */
  private askStarted(ask: AskView): Ev {
    return {
      type: "SUBAGENT_STARTED",
      subagentRunId: ask.sub,
      name: String(ask.data.agent),
      ...(ask.parent ? { parentSubagentRunId: ask.parent } : {}),
      metadata: actorMetaOf(ask.actor),
    };
  }

  /**
   * The `vymalo.ask` snapshot of an ask: what was asked and how it stands, with what it ended with
   * when `end` says. Attributed to the subagent that asked while that is open; `actor` is who said it.
   */
  private askActivity(
    ask: AskView,
    actor: Event["actor"],
    state: string,
    end?: Record<string, unknown>,
  ): Ev {
    const d = ask.data;
    const stepId = String(d.stepId);
    const subagentRunId = this.runIsOpen(ask.parent) ? ask.parent : undefined;
    return {
      type: "ACTIVITY_SNAPSHOT",
      messageId: stepId,
      activityType: "vymalo.ask",
      content: {
        ask: d.ask,
        agent: d.agent,
        by: d.by,
        depth: d.depth,
        text: d.text,
        stepId,
        ...(d.parentStepId !== undefined ? { parentStepId: d.parentStepId } : {}),
        state,
        ...(end?.text !== undefined ? { answer: end.text } : {}),
        ...(end?.question !== undefined ? { question: end.question } : {}),
        ...(Array.isArray(end?.artifacts) && end.artifacts.length > 0
          ? { artifacts: end.artifacts }
          : {}),
        ...(end?.error !== undefined ? { error: end.error } : {}),
        startedAt: ask.startedAt,
        at: this.now,
      },
      replace: true,
      ...(subagentRunId ? { subagentRunId } : {}),
      metadata: actorMetaOf(actor),
    };
  }

  /** The numbers of the asks whose subagent is open: outermost first, or deepest first. */
  private openAskSubagents(parentsFirst: boolean): number[] {
    const open = [...this.asks.values()]
      .filter((a) => a.subOpen)
      .sort(
        (a, b) =>
          Number(a.data.depth) - Number(b.data.depth) || Number(a.data.ask) - Number(b.data.ask),
      );
    if (!parentsFirst) open.reverse();
    return open.map((a) => Number(a.data.ask));
  }

  /**
   * An agent the thread's agent asked: a subagent named after it, `sub-ask-<n>`, under the subagent
   * that asked, and a `vymalo.ask` activity that says what was asked and that it runs. The ask moves
   * nothing else: the thread's state is the agent's.
   */
  private onAskStarted(e: Event, wasOpen: boolean, out: Ev[]) {
    const d = e.data;
    const n = Number(d.ask);
    const by = String(d.by);
    // every ask hangs from the invocation of the thread's agent, which a log that says an ask before
    // anything else it did opens under its name; an ask of an asked agent, in a run that came after
    // its asker's, reopens it under the thread's agent, not the asker
    if (by === "main") this.ensureInvocation(e, out);
    else {
      const agent = this.lastAgent ?? { type: "agent", name: this.info.target.agentId };
      this.ensureInvocation({ ...e, actor: agent } as Event, out);
    }
    const above = /^ask:(\d+)$/.exec(by)?.[1];
    const parentStep =
      typeof d.parentStepId === "string" ? this.steps.get(d.parentStepId) : undefined;
    const asker = above === undefined ? undefined : this.asks.get(Number(above));
    const parent =
      (above === undefined
        ? parentStep?.subOpen
          ? parentStep.sub
          : undefined
        : asker?.subOpen
          ? asker.sub
          : undefined) ?? this.invocation?.id;
    const ask: AskView = {
      data: d,
      startedAt: e.at,
      actor: { type: "agent", name: String(d.agent) } as Event["actor"],
      sub: `sub-ask-${n}`,
      parent,
      subOpen: true,
    };
    out.push(this.askStarted(ask));
    out.push(this.askActivity(ask, e.actor, "running"));
    this.asks.set(n, ask);
    if (!wasOpen) this.settle(out);
  }

  /**
   * An ask ended (once): its activity says how, then its subagent ends: finished for an answer, a
   * question back or a cancel; an error for a task that failed or was refused and for a deadline.
   */
  private onAskFinished(e: Event, wasOpen: boolean, out: Ev[]) {
    const d = e.data;
    const n = Number(d.ask);
    const ask = this.asks.get(n);
    // a log held from the middle has no ask to end: nothing was said of it, so nothing is said now
    if (ask) {
      this.asks.delete(n);
      const state = String(d.state);
      if (ask.subOpen) this.endAskChildren(n, out);
      out.push(this.askActivity(ask, e.actor, state, d));
      if (ask.subOpen) {
        if (state === "failed" || state === "rejected") {
          out.push({
            type: "SUBAGENT_ERROR",
            subagentRunId: ask.sub,
            message: str(d.error) ?? `${String(ask.data.agent)} failed`,
            code: "ask_failed",
          });
        } else if (state === "timed_out") {
          out.push({
            type: "SUBAGENT_ERROR",
            subagentRunId: ask.sub,
            message: str(d.error) ?? "the asked agent did not answer in time",
            code: "ask_timed_out",
          });
        } else {
          out.push({ type: "SUBAGENT_FINISHED", subagentRunId: ask.sub, result: { state } });
        }
      }
    }
    if (!wasOpen) this.settle(out);
  }

  /**
   * The subagents that run under ask `n` (the asks it asked, a sub-agent step of the asked agent)
   * end as canceled, deepest first: what they ran for is over.
   */
  private endAskChildren(n: number, out: Ev[]) {
    const under = `ask-${n}`;
    for (const id of this.openStepSubagents(false)) {
      const child = this.steps.get(id);
      if (!child?.path.includes(under)) continue;
      child.subOpen = false;
      out.push(Projector.canceledSubagent(child.sub));
    }
    // children are numbered after their parent: those under `n`, and those under them
    const ended = [n];
    const below: number[] = [];
    for (const ask of this.asks.values()) {
      const above = /^ask:(\d+)$/.exec(String(ask.data.by))?.[1];
      if (above !== undefined && ended.includes(Number(above)) && ask.subOpen) {
        ended.push(Number(ask.data.ask));
        below.push(Number(ask.data.ask));
      }
    }
    for (const child of below.reverse()) {
      const ask = this.asks.get(child);
      if (!ask) continue;
      ask.subOpen = false;
      out.push(Projector.canceledSubagent(ask.sub));
    }
  }

  /**
   * The invocation is closing: what the asks have open ends with it, deepest first. When it
   * suspends, the asks' subagents suspend with it (and are not started again); otherwise every ask
   * that has not ended is canceled, as a snapshot (no spinner stays) and as the end of its subagent.
   */
  private closeAsks(how: "suspended" | "canceled", out: Ev[]) {
    if (how === "suspended") {
      for (const n of this.openAskSubagents(false)) {
        const ask = this.asks.get(n);
        if (!ask) continue;
        ask.subOpen = false;
        out.push({
          type: "SUBAGENT_FINISHED",
          subagentRunId: ask.sub,
          outcome: { type: "suspended" },
        });
      }
      return;
    }
    const views = [...this.asks.values()]
      .sort(
        (a, b) =>
          Number(a.data.depth) - Number(b.data.depth) || Number(a.data.ask) - Number(b.data.ask),
      )
      .reverse();
    this.asks.clear();
    for (const ask of views) {
      out.push(this.askActivity(ask, ask.actor, "canceled", { error: "the asking task ended" }));
      if (ask.subOpen) out.push(Projector.canceledSubagent(ask.sub));
    }
  }

  /**
   * A team's checkpoint waits for the person (ADR 0074 decision 11, `vymalo.checkpoint`): its card, `state: "pending"`, and the
   * interrupt the run ends in, with reason `checkpoint` and the core's words (a member name, never the reason, which is the
   * member's text). A later checkpoint, or a hand-off, takes the floor from one that waited: the earlier card says `superseded`.
   */
  private onCheckpointAsked(e: Event, out: Ev[]) {
    this.checkpointsSeen += 1;
    const opened = this.ensureRun(e, out);
    const d = e.data as unknown as Record<string, unknown>;
    if (this.checkpoint) out.push(this.checkpointCard(this.checkpoint, "superseded", e));
    const open: CheckpointCard = {
      checkpoint:
        typeof d.checkpoint === "number" && d.checkpoint > 0 ? d.checkpoint : this.checkpointsSeen,
      member: String(d.member),
      reason: typeof d.reason === "string" ? d.reason : "",
    };
    out.push(this.checkpointCard(open, "pending", e));
    this.interrupt = {
      id: `int-${e.seq}`,
      reason: "checkpoint",
      message: `@${open.member} asked for a checkpoint`,
      sub: "",
      checkpoint: true,
    };
    this.checkpoint = open;
    if (opened) this.settle(out);
  }

  /** The person continued the checkpoint that waited: the same card again, and the interrupt gone. */
  private onCheckpointAnswered(e: Event, out: Ev[]) {
    const open = this.checkpoint;
    if (!open) return;
    this.checkpoint = null;
    if (this.interrupt?.reason === "checkpoint") this.interrupt = null;
    // the thread leaves `blocked` as it does when the person answers; the run stays open until the
    // `thread_state` that follows (`done`: the answer starts no turn)
    if (this.state === "blocked") this.state = "queued";
    const opened = this.ensureRun(e, out);
    out.push(
      this.checkpointCard(
        open,
        "continued",
        e,
        e.data.decision as unknown as Record<string, unknown>,
      ),
    );
    if (opened) this.settle(out);
  }

  /** The `vymalo.checkpoint` card of a checkpoint in a state: one id for its whole life. */
  private checkpointCard(
    open: CheckpointCard,
    state: string,
    e: Event,
    decision?: Record<string, unknown>,
  ): Ev {
    return this.card(e, `checkpoint-${open.checkpoint}`, "vymalo.checkpoint", {
      checkpoint: open.checkpoint,
      member: open.member,
      reason: open.reason,
      state,
      ...(decision !== undefined ? { decision } : {}),
    });
  }

  /**
   * A team's hand-off waits for the person (ADR 0074, `vymalo.handoff`): its card, `state: "pending"`, and the interrupt the run
   * ends in, with reason `handoff` and the core's words (member names, never the note, which is the member's text).
   */
  private onHandoffProposed(e: Event, out: Ev[]) {
    this.handoffsSeen += 1;
    const opened = this.ensureRun(e, out);
    const d = e.data as unknown as Record<string, unknown>;
    const proposal =
      typeof d.proposal === "number" && d.proposal > 0 ? d.proposal : this.handoffsSeen;
    const to = Array.isArray(d.to) ? (d.to as string[]) : [];
    const open: HandoffCard = {
      proposal,
      from: String(d.from),
      to,
      ...(typeof d.note === "string" ? { note: d.note } : {}),
      ...(typeof d.autoAfter === "number" ? { autoAfter: d.autoAfter } : {}),
      ...(typeof d.expiresAfter === "number" ? { expiresAfter: d.expiresAfter } : {}),
    };
    // a hand-off takes the floor from a checkpoint that waited (the ledger keeps one wait)
    if (this.checkpoint) {
      out.push(this.checkpointCard(this.checkpoint, "superseded", e));
      this.checkpoint = null;
    }
    out.push(this.handoffCard(open, "pending", e));
    this.interrupt = {
      id: `int-${e.seq}`,
      reason: "handoff",
      message: `@${open.from} hands off to ${to.map((n) => `@${n}`).join(", ")}`,
      sub: "",
      handoff: true,
    };
    this.handoff = open;
    if (opened) this.settle(out);
  }

  /** The hand-off that waited was answered, by the person or a timer: the same card again, and the interrupt gone. */
  private onHandoffDecided(e: Event, out: Ev[]) {
    const open = this.handoff;
    if (!open) return;
    this.handoff = null;
    if (this.interrupt?.reason === "handoff") this.interrupt = null;
    // the thread leaves `blocked` as it does when the person answers; the run stays open until the
    // `thread_state` of what the decision started
    if (this.state === "blocked") this.state = "queued";
    const opened = this.ensureRun(e, out);
    const decision = (e.data as unknown as { decision: Record<string, unknown> }).decision;
    const kind = String(decision.kind);
    const word: Record<string, string> = {
      approve: "approved",
      edit: "edited",
      redirect: "redirected",
      stop: "stopped",
      auto: "auto",
      expired: "expired",
    };
    const next: HandoffCard = { ...open };
    if (kind === "redirect" && Array.isArray(decision.to)) next.to = decision.to as string[];
    if (kind === "edit" && typeof decision.note === "string") next.note = decision.note;
    out.push(this.handoffCard(next, word[kind] ?? kind, e, decision));
    if (opened) this.settle(out);
  }

  /**
   * Folds a team event into the roster. Returns whether the list of members changed: the moment the
   * `vymalo.team` card is said again.
   */
  private foldRoster(e: Event): boolean {
    const r = this.roster;
    const d = e.data as unknown as Record<string, unknown>;
    switch (e.kind) {
      case "team_formed": {
        const members = (Array.isArray(d.members) ? d.members : [])
          .map(teamMemberOf)
          .filter((m): m is TeamMember => m !== null);
        if (members.length === 0) return false;
        r.members = members;
        r.lead = typeof d.lead === "string" ? d.lead : undefined;
        return true;
      }
      case "team_member_added": {
        const m = teamMemberOf(d.member);
        if (!m) return false;
        r.members = [...r.members.filter((x) => x.name !== m.name), m];
        return true;
      }
      case "team_member_removed":
        r.members = r.members.filter((x) => x.name !== d.name);
        r.running.delete(String(d.name));
        return true;
      case "turn_started":
        r.running.add(String(d.member));
        return false;
      case "turn_finished":
        r.running.delete(String(d.member));
        return false;
      default:
        return false;
    }
  }

  /** The member an agent's words are: its one member, or the one of its members whose turn runs. */
  private memberOf(actor: Event["actor"]): string | undefined {
    if (actor.type !== "agent") return undefined;
    const of = this.roster.members.filter((m) => m.agent === actor.name);
    if (of.length === 1) return of[0]?.name;
    const running = of.filter((m) => this.roster.running.has(m.name));
    return running.length === 1 ? running[0]?.name : undefined;
  }

  /** The members changed: the `vymalo.team` card again, one id (`team`) that replaces. */
  private onTeamRoster(e: Event, out: Ev[]) {
    const opened = this.ensureRun(e, out);
    const r = this.roster;
    out.push(
      this.card(e, "team", "vymalo.team", {
        ...(r.lead !== undefined ? { lead: r.lead } : {}),
        members: r.members.map(({ name, agent, role }) => ({ name, agent, role })),
      }),
    );
    if (opened) this.settle(out);
  }

  private onMemberFailed(e: Event, reason: string, out: Ev[]) {
    const opened = this.ensureRun(e, out);
    const member = String((e.data as unknown as { member: unknown }).member);
    const own = this.invocation?.member === member ? this.invocation : null;
    if (own && this.openText) {
      out.push({ type: "TEXT_MESSAGE_END", messageId: this.openText.id, subagentRunId: own.id });
      this.openText = null;
    }
    out.push(
      this.activity(e, "vymalo.status", { status: "failed", detail: reason, member }, own?.id),
    );
    if (opened) this.settle(out);
  }

  /** The `vymalo.handoff` card of a hand-off in a state: one id for its whole life. */
  private handoffCard(
    open: HandoffCard,
    state: string,
    e: Event,
    decision?: Record<string, unknown>,
  ): Ev {
    return this.card(e, `handoff-${open.proposal}`, "vymalo.handoff", {
      proposal: open.proposal,
      from: open.from,
      to: open.to,
      ...(open.note !== undefined ? { note: open.note } : {}),
      state,
      ...(open.autoAfter !== undefined ? { autoAfter: open.autoAfter } : {}),
      ...(open.expiresAfter !== undefined ? { expiresAfter: open.expiresAfter } : {}),
      ...(decision !== undefined ? { decision } : {}),
    });
  }

  /**
   * The invocation that is still open when the thread's state ends the run (the real projection's `close_run`): it is
   * suspended when the run ends in an interrupt (it will reappear under its own id), cancelled, failed, or finished.
   */
  private closeOpenInvocation(out: Ev[]) {
    const inv = this.invocation;
    if (this.openText) {
      out.push({
        type: "TEXT_MESSAGE_END",
        messageId: this.openText.id,
        ...(inv ? { subagentRunId: inv.id } : {}),
      });
      this.openText = null;
    }
    if (!inv) return;
    if (this.state === "blocked" && this.interrupt) {
      this.closeSteps("suspended", out);
      out.push({
        type: "SUBAGENT_FINISHED",
        subagentRunId: inv.id,
        outcome: { type: "suspended", interruptIds: [this.interrupt.id] },
      });
      this.suspended = inv;
    } else if (this.state === "failed" || this.state === "blocked") {
      const message = this.failure?.message ?? "the agent failed";
      this.closeSteps("canceled", out);
      out.push({
        type: "SUBAGENT_ERROR",
        subagentRunId: inv.id,
        message,
        code: this.failure?.code ?? "agent_failed",
      });
    } else if (this.state === "cancelled") {
      this.closeSteps("canceled", out);
      out.push({
        type: "SUBAGENT_FINISHED",
        subagentRunId: inv.id,
        result: { status: "canceled" },
      });
    } else {
      this.closeSteps("canceled", out);
      out.push({ type: "SUBAGENT_FINISHED", subagentRunId: inv.id });
    }
    this.invocation = null;
  }

  /** Closes a run an ask event opened at once, by the state the thread is in: nothing follows it. */
  private settle(out: Ev[]) {
    if (this.state === "queued" || this.state === "working" || this.state === "verifying") return;
    this.suspendSessions(undefined, out);
    out.push(this.snapshot());
    out.push(this.runEnd());
    this.run = null;
    this.invocation = null;
  }

  // ---- helper sessions (ADR 0072, the real projection's `on_session_*`) ---------------------

  /** Opens a producer-initiated run if none is open (the real projection's `ensure_run`); whether it did. */
  private ensureRun(e: Event, out: Ev[]): boolean {
    if (this.run) return false;
    this.openRun(e, out);
    return true;
  }

  /** `SUBAGENT_STARTED` of a session's subagent: named after the helper, with the child thread and the session in its metadata. */
  private sessionStarted(view: SessionView): Ev {
    return {
      type: "SUBAGENT_STARTED",
      subagentRunId: view.sub,
      name: view.agent,
      ...(view.description ? { description: view.description } : {}),
      ...(view.parent ? { parentSubagentRunId: view.parent } : {}),
      metadata: {
        ...actorMetaOf(view.actor),
        "vymalo.at": view.startedAt,
        "vymalo.childThread": view.thread,
        "vymalo.session": view.session,
      },
    };
  }

  /** A card said again with `replace`: its id is its own, the event's `at` is in its content. */
  private card(
    e: Event,
    messageId: string,
    activityType: string,
    content: Record<string, unknown>,
  ) {
    return {
      type: "ACTIVITY_SNAPSHOT",
      messageId,
      activityType,
      content: { ...content, at: e.at },
      replace: true,
      metadata: actorMeta(e),
    } as Ev;
  }

  /** The `vymalo.session` card as the session stands. */
  private sessionCard(view: SessionView, e: Event): Ev {
    return this.card(e, `session-${view.seq}`, "vymalo.session", {
      session: view.session,
      threadId: view.thread,
      agent: view.agent,
      description: view.description,
      keepOpen: view.keepOpen,
      state: view.state,
      // only a person's start says who started it: an agent's sessions are what they were
      ...(view.by === "person" ? { by: "person" } : {}),
      ...(view.round !== undefined ? { round: view.round } : {}),
      ...(view.report !== undefined ? { report: view.report } : {}),
    });
  }

  /**
   * A session was opened: a subagent named after the helper, under the agent's invocation (when one
   * is open: a session event never opens one), and its card. One the log opened already says nothing.
   */
  private onSessionOpened(e: Event, out: Ev[]) {
    const d = e.data;
    const session = String(d.session);
    if (this.sessions.has(session)) return;
    const opened = this.ensureRun(e, out);
    const round = typeof d.round === "number" ? d.round : undefined;
    const view: SessionView = {
      seq: e.seq,
      session,
      thread: String(d.thread),
      agent: String(d.agent),
      description: str(d.description) ?? "",
      keepOpen: d.keepOpen === true,
      actor: e.actor,
      // a session opened with a round is at work; with none it waits (a close may follow)
      state: round !== undefined ? "working" : "idle",
      ...(round !== undefined ? { round } : {}),
      closed: false,
      subOpen: true,
      sub: `sub-session-${e.seq}`,
      ...(this.invocation ? { parent: this.invocation.id } : {}),
      startedAt: e.at,
      ...(d.by === "person" || d.by === "agent" ? { by: d.by } : {}),
    };
    out.push(this.sessionStarted(view));
    out.push(this.sessionCard(view, e));
    this.sessions.set(session, view);
    if (opened) this.settle(out);
  }

  /**
   * A round of a session ended: the card says the round and how it ended, then the subagent
   * finishes (`suspended` for a blocked round, which goes on once the person answers) or errors for
   * a failed one. A report after the end of the subagent opens it again first, under an id of its
   * own. The core reports a round twice on purpose (blocked, then how it ended), so a report is said
   * when its round is newer than the last said or says another outcome of it.
   */
  private onSessionReported(e: Event, out: Ev[]) {
    const d = e.data;
    const found = this.sessions.get(String(d.session));
    // a log held from the middle has no session to report: nothing was said of it
    if (!found) return;
    const round = Number(d.round);
    const report = String(d.report);
    if (found.last && round < found.last.round) return;
    if (found.last && round === found.last.round && report === found.last.report) return;
    const opened = this.ensureRun(e, out);
    const view = found;
    if (!view.subOpen) {
      view.sub = `sub-session-${view.seq}-${e.seq}`;
      if (this.invocation) view.parent = this.invocation.id;
      else view.parent = undefined;
      view.startedAt = e.at;
      out.push(this.sessionStarted(view));
    }
    view.round = round;
    view.report = report;
    view.last = { round, report };
    if (!view.closed) view.state = report === "blocked" ? "working" : "idle";
    out.push(this.sessionCard(view, e));
    view.subOpen = false;
    if (report === "failed") {
      out.push({
        type: "SUBAGENT_ERROR",
        subagentRunId: view.sub,
        message: `${view.agent} failed round ${round}`,
        code: "session_failed",
      });
    } else if (report === "blocked") {
      out.push({
        type: "SUBAGENT_FINISHED",
        subagentRunId: view.sub,
        outcome: { type: "suspended" },
        result: { round, report },
      });
    } else {
      out.push({ type: "SUBAGENT_FINISHED", subagentRunId: view.sub, result: { round, report } });
    }
    if (opened) this.settle(out);
  }

  /** A session was closed (once): the card says so, and the subagent finishes if a round still held it open. */
  private onSessionClosed(e: Event, out: Ev[]) {
    const view = this.sessions.get(String(e.data.session));
    if (!view || view.closed) return;
    const opened = this.ensureRun(e, out);
    view.closed = true;
    view.state = "closed";
    out.push(this.sessionCard(view, e));
    if (view.subOpen) {
      view.subOpen = false;
      out.push({ type: "SUBAGENT_FINISHED", subagentRunId: view.sub, result: { state: "closed" } });
    }
    if (opened) this.settle(out);
  }

  /**
   * The subagents of the sessions whose round still runs end as suspended, because the helper's work
   * goes on (its report, later, opens them again; the card keeps saying `working`): those under the
   * invocation that is closing (`under`), or all of them when the run closes (`undefined`).
   */
  private suspendSessions(under: string | undefined, out: Ev[]) {
    const open = [...this.sessions.values()]
      .filter((v) => v.subOpen && (under === undefined || v.parent === under))
      .sort((a, b) => a.seq - b.seq);
    for (const view of open.reverse()) {
      view.subOpen = false;
      out.push({
        type: "SUBAGENT_FINISHED",
        subagentRunId: view.sub,
        outcome: { type: "suspended" },
      });
    }
  }

  // ---- what a person asks of a session -------------------------------------------------------

  /** A person asked to start a session: the `vymalo.sessionStart` card, `starting`. A request the log asked already says nothing. */
  private onStartAsked(e: Event, out: Ev[]) {
    const d = e.data;
    const request = String(d.request);
    if (this.starts.has(request)) return;
    const opened = this.ensureRun(e, out);
    const view: StartView = {
      agent: String(d.agent),
      description: str(d.description) ?? "",
      keepOpen: d.keepOpen === true,
    };
    out.push(this.startCard(request, view, "starting", undefined, e));
    this.starts.set(request, view);
    if (opened) this.settle(out);
  }

  /** The start ended: the same card, `opened` with the child thread and the session, or `failed` with the agent's words. */
  private onStartEnded(e: Event, out: Ev[]) {
    const d = e.data;
    const request = String(d.request);
    const view = this.starts.get(request);
    if (!view) return;
    this.starts.delete(request);
    const opened = this.ensureRun(e, out);
    out.push(this.startCard(request, view, d.outcome === "opened" ? "opened" : "failed", d, e));
    if (opened) this.settle(out);
  }

  private startCard(
    request: string,
    view: StartView,
    state: string,
    ended: Record<string, unknown> | undefined,
    e: Event,
  ): Ev {
    return this.card(e, `session-start-${request}`, "vymalo.sessionStart", {
      request,
      agent: view.agent,
      description: view.description,
      keepOpen: view.keepOpen,
      state,
      ...(typeof ended?.thread === "string" ? { threadId: ended.thread } : {}),
      ...(typeof ended?.session === "string" ? { session: ended.session } : {}),
      ...(typeof ended?.reason === "string" ? { reason: ended.reason } : {}),
    });
  }

  /** A person asked to close the session this thread is: its own card, saying so. Only a child thread has one. */
  private onCloseAsked(e: Event, out: Ev[]) {
    if (!this.info.child) return;
    const opened = this.ensureRun(e, out);
    this.ownSession.closeAsked = true;
    out.push(this.ownSessionCard(String(e.data.session), e));
    if (opened) this.settle(out);
  }

  /** The session this thread is changed state, or began closing: its own card again. */
  private onSessionState(e: Event, out: Ev[]) {
    if (!this.info.child) return;
    const d = e.data;
    const opened = this.ensureRun(e, out);
    this.ownSession = {
      state:
        d.state === "working" || d.state === "idle" || d.state === "closed" ? d.state : undefined,
      closing: d.closing === true,
      closeAsked: d.closeAsked === true,
    };
    out.push(this.ownSessionCard(String(d.session), e));
    if (opened) this.settle(out);
  }

  /** The child's own `vymalo.session` card: what a composer reads (`session-self`). */
  private ownSessionCard(session: string, e: Event): Ev {
    const own = this.ownSession;
    const terminal =
      this.state === "idle" ||
      this.state === "done" ||
      this.state === "failed" ||
      this.state === "cancelled";
    return this.card(e, "session-self", "vymalo.session", {
      session,
      agent: this.info.child?.agent ?? "",
      keepOpen: this.info.child?.keepOpen ?? false,
      state: own.state ?? (terminal ? "idle" : "working"),
      closing: own.closing,
      closeAsked: own.closeAsked,
    });
  }

  /** A step of the agent's work: its `vymalo.step` activity and, for a sub-agent step, a subagent of its own. */
  private onAgentStep(e: Event, wasOpen: boolean, out: Ev[]) {
    const d = e.data;
    const id = str(d.id) ?? "";
    const phase = str(d.phase);
    const state = str(d.state) ?? "running";
    const ended = state === "completed" || state === "failed" || state === "canceled";
    const path = Array.isArray(d.path) ? d.path.map(String) : [];
    // a step is the sign that the agent works
    const movedToWorking = this.state !== "working";
    this.state = "working";
    this.ensureInvocation(e, out);
    const known = this.steps.get(id);
    if (known && phase !== "start") {
      // the icon is what the step first said when a later report leaves it out, and so is the input
      // (ADR 0030: logged once, with the start; the end says it again with the output)
      const input = d.input !== undefined ? d.input : known.data.input;
      known.data = {
        id,
        path,
        kind: d.kind,
        label: d.label,
        state,
        ...(d.icon !== undefined
          ? { icon: d.icon }
          : known.data.icon
            ? { icon: known.data.icon }
            : {}),
        ...(d.detail !== undefined ? { detail: d.detail } : {}),
        ...(input !== undefined ? { input } : {}),
        ...(d.output !== undefined ? { output: d.output } : {}),
        ...(d.ioDropped || known.data.ioDropped ? { ioDropped: true } : {}),
      };
      known.actor = e.actor;
    } else {
      // a step that starts again, or one the projection never saw start: a new run of it
      if (known?.subOpen) out.push(Projector.canceledSubagent(known.sub));
      this.steps.delete(id);
      const step: StepView = {
        seq: e.seq,
        data: {
          id,
          path,
          kind: d.kind,
          label: d.label,
          state,
          ...(d.icon !== undefined ? { icon: d.icon } : {}),
          ...(d.detail !== undefined ? { detail: d.detail } : {}),
          ...(d.input !== undefined ? { input: d.input } : {}),
          ...(d.output !== undefined ? { output: d.output } : {}),
          ...(d.ioDropped ? { ioDropped: true } : {}),
        },
        startedAt: e.at,
        actor: e.actor,
        path,
        subOpen: false,
      };
      if (d.kind === "subagent" && !ended) {
        step.sub = `sub-step-${e.seq}`;
        step.parent = this.enclosingRun(path);
        out.push(this.stepStarted(step));
        step.subOpen = true;
      }
      this.steps.set(id, step);
    }
    const snap = this.stepActivity(id);
    if (snap) out.push(snap);
    const step = this.steps.get(id);
    if (ended && step) {
      if (step.subOpen) {
        // whatever still runs under it ends first, deepest first: nesting stays whole
        for (const other of this.openStepSubagents(false)) {
          const child = this.steps.get(other);
          if (!child || other === id || !child.path.includes(id)) continue;
          child.subOpen = false;
          out.push(Projector.canceledSubagent(child.sub));
        }
        if (state === "failed") {
          out.push({
            type: "SUBAGENT_ERROR",
            subagentRunId: step.sub,
            message: str(d.detail) ?? `${String(d.label)} failed`,
            code: "step_failed",
          });
        } else if (state === "canceled") {
          out.push(Projector.canceledSubagent(step.sub));
        } else {
          out.push({ type: "SUBAGENT_FINISHED", subagentRunId: step.sub });
        }
      }
      this.steps.delete(id);
    }
    if (movedToWorking && wasOpen) out.push(this.snapshot());
  }

  /**
   * The verifier starts: a subagent named after the verifier agent, with an id derived from the
   * verification (`sub-verify-<n>`), open from its `pending` card until its verdict.
   */
  private openVerifier(e: Event, out: Ev[]) {
    if (this.verifier) return;
    const name = this.info.gate?.verifier ?? "verifier";
    const inv: Invocation = {
      id: `sub-verify-${Math.max(1, this.verification)}`,
      event: { ...e, actor: { type: "agent", name } },
    };
    this.verifier = inv;
    out.push(this.startedEvent(inv));
  }

  /** The verifier's invocation ends, when one is open. */
  private closeVerifier(how: VerifierClose, out: Ev[]) {
    const inv = this.verifier;
    if (!inv) return;
    this.verifier = null;
    out.push({
      type: "SUBAGENT_FINISHED",
      subagentRunId: inv.id,
      result: how === "abandoned" ? { status: "canceled" } : { passed: how.passed },
    });
  }

  private startedEvent(inv: Invocation): Ev {
    return {
      type: "SUBAGENT_STARTED",
      subagentRunId: inv.id,
      name: inv.event.actor.name,
      // when the invocation began, in the log (`vymalo.at`): a reader dates the turn by it
      metadata: {
        ...actorMeta(inv.event),
        "vymalo.at": inv.event.at,
        ...(inv.member !== undefined ? { "vymalo.member": inv.member } : {}),
      },
    };
  }

  private openRun(e: Event, out: Ev[], superseding = false, snapshot = true) {
    const runId = str(e.data.runId) ?? `run-${e.seq}`;
    this.run = { runId };
    // a rename (or a description) says what the thread is in and changes none of it, and neither
    // does a message that ends the run it arrived in: the agent is still at work (ADR 0036)
    if (
      e.kind !== "thread_titled" &&
      e.kind !== "thread_described" &&
      e.kind !== "memory_switched" &&
      // the suggestions are a card, not the thread's state: a run of their own changes nothing
      e.kind !== "thread_suggested" &&
      e.kind !== "ask_started" &&
      e.kind !== "ask_finished" &&
      e.kind !== "model_usage" &&
      e.kind !== "model_usage_total" &&
      e.kind !== "handoff_proposed" &&
      e.kind !== "handoff_decided" &&
      e.kind !== "team_checkpoint" &&
      !isSessionKind(e.kind)
    ) {
      this.interrupt = null;
      this.failure = null;
      if (!superseding) {
        this.state =
          e.kind === "agent_step" || (e.kind === "agent_status" && e.data.status === "working")
            ? "working"
            : "queued";
      }
    }
    out.push({
      type: "RUN_STARTED",
      threadId: this.info.threadId,
      runId,
      protocolVersion: "1.0",
    });
    if (snapshot) out.push(this.snapshot());
  }

  private ensureInvocation(e: Event, out: Ev[]): Invocation {
    if (this.invocation) return this.invocation;
    const inv: Invocation = {
      id: this.suspended ? this.suspended.id : `sub-${e.seq}`,
      event: e,
      ...(this.memberOf(e.actor) !== undefined ? { member: this.memberOf(e.actor) } : {}),
    };
    this.suspended = null;
    this.invocation = inv;
    this.lastFinal = undefined;
    if (e.actor.type === "agent") this.lastAgent = e.actor;
    out.push(this.startedEvent(inv));
    return inv;
  }

  private activity(
    e: Event,
    activityType: string,
    content: Record<string, unknown>,
    sub?: string,
  ): Ev {
    return {
      type: "ACTIVITY_SNAPSHOT",
      messageId: `evt-${e.seq}`,
      activityType,
      // every `vymalo.*` activity says when its event happened
      content: { ...content, at: e.at },
      ...(sub ? { subagentRunId: sub } : {}),
      metadata: actorMeta(e),
    };
  }

  private textTriad(
    e: Event,
    messageId: string,
    text: string,
    role: "user" | "assistant",
    sub?: string,
    /** What an agent's words are for, when the log says (ADR 0031): members of the START's metadata. */
    purpose?: { purpose?: string; via?: string; stopped?: boolean },
    /** How a user message reached an agent that was working, when the log says (ADR 0036). */
    delivery?: string,
    /** The agents a user message mentions (ADR 0026): `vymalo.mentions` of the START's metadata. */
    mentions?: unknown[],
    /** The access tier a user message named (ADR 0061): `vymalo.tier` of the START's metadata. */
    tier?: string,
    /** The network tier it named (ADR 0062): `vymalo.networkTier` of the START's metadata. */
    networkTier?: string,
    /** How a user message came to be, when it was not typed (issue #414): `vymalo.origin` of the START's metadata. */
    origin?: string,
  ): Ev[] {
    const attr = sub ? { subagentRunId: sub } : {};
    return [
      {
        type: "TEXT_MESSAGE_START",
        messageId,
        role,
        ...(role === "assistant" ? { name: e.actor.name } : {}),
        ...attr,
        metadata: {
          ...actorMeta(e),
          // the team member that spoke (`vymalo.member`), when the log says which
          ...(role === "assistant" && this.memberOf(e.actor) !== undefined
            ? { "vymalo.member": this.memberOf(e.actor) }
            : {}),
          // when a person's message was sent, in the log (`vymalo.at`): a reader dates it by this
          ...(role === "user" ? { "vymalo.at": e.at } : {}),
          ...(purpose?.purpose ? { "vymalo.purpose": purpose.purpose } : {}),
          ...(purpose?.via ? { "vymalo.via": purpose.via } : {}),
          ...(purpose?.stopped ? { "vymalo.stopped": true } : {}),
          ...(delivery ? { "vymalo.delivery": delivery } : {}),
          ...(mentions?.length ? { "vymalo.mentions": mentions } : {}),
          ...(tier ? { "vymalo.tier": tier } : {}),
          ...(networkTier ? { "vymalo.networkTier": networkTier } : {}),
          ...(origin === "schedule" ? { "vymalo.origin": origin } : {}),
        },
      },
      { type: "TEXT_MESSAGE_CONTENT", messageId, delta: text, ...attr },
      { type: "TEXT_MESSAGE_END", messageId, ...attr },
    ];
  }

  /**
   * A message arrived inside the open run (ADR 0036, the real projection's `RunClose::Superseded`):
   * the run ends and the message opens its own. An open text message ends, the invocation is
   * suspended with no interrupt (nobody is asked, the agent is at work), the snapshot says the
   * thread as it is, and the run finishes with `success`: the run is over, the thread is not.
   */
  private supersedeRun(out: Ev[]) {
    const inv = this.invocation;
    if (this.openText) {
      out.push({
        type: "TEXT_MESSAGE_END",
        messageId: this.openText.id,
        ...(inv ? { subagentRunId: inv.id } : {}),
      });
      this.openText = null;
    }
    if (inv) {
      this.closeSteps("suspended", out);
      out.push({
        type: "SUBAGENT_FINISHED",
        subagentRunId: inv.id,
        outcome: { type: "suspended" },
      });
      this.suspended = inv;
      this.invocation = null;
    }
    this.suspendSessions(undefined, out);
    out.push(this.snapshot());
    out.push(
      this.withUsage({
        type: "RUN_FINISHED",
        threadId: this.info.threadId,
        runId: this.run?.runId ?? "",
        outcome: { type: "success" },
      }),
    );
    this.run = null;
  }

  /**
   * The event that ends the open run, by the state the thread stands in: the wait again, the
   * failure, cancelled or success (the real projection's `close_run`). `thread_state` ends the
   * run with it, and so does a rename that opened a run of its own.
   */
  private runEnd(): Ev {
    return this.withUsage(this.runEndOutcome());
  }

  /**
   * AG-UI's run accounting on the event that ends the run (ADR 0056): what the run's tasks of the
   * thread's agent spent in it; no member when it touched none.
   */
  private withUsage(end: Ev): Ev {
    const usage = this.usage.closeRun();
    return usage ? { ...end, usage } : end;
  }

  private runEndOutcome(): Ev {
    const threadId = this.info.threadId;
    const runId = this.run?.runId ?? "";
    if (this.state === "blocked" && this.interrupt && !this.lastWasError) {
      const i = this.interrupt;
      // a team's hand-off is answered by a procedure: no questions, no schema (ADR 0074)
      if (i.handoff || i.checkpoint) {
        return {
          type: "RUN_FINISHED",
          threadId,
          runId,
          outcome: {
            type: "interrupt",
            interrupts: [
              {
                id: i.id,
                reason: i.reason,
                ...(i.message !== undefined ? { message: i.message } : {}),
              },
            ],
          },
        };
      }
      // the agent's own set, or the one `text` question of a wait with none
      const set = i.questions ?? (textAsk(i.id, i.message) as QuestionSet);
      return {
        type: "RUN_FINISHED",
        threadId,
        runId,
        outcome: {
          type: "interrupt",
          interrupts: [
            {
              id: i.id,
              reason: i.reason,
              ...(i.message !== undefined ? { message: i.message } : {}),
              metadata: setMetadata(set),
              subagentRunId: i.sub,
              responseSchema: responseSchema(set),
            },
          ],
        },
      };
    }
    if (this.state === "blocked" || this.state === "failed") {
      const f = this.failure ?? { message: "the agent failed", code: "agent_failed" };
      return {
        type: "RUN_ERROR",
        message: f.message,
        code: f.code,
        metadata: {
          "vymalo.problem": {
            type: "about:blank",
            title:
              f.code === "agent_failed"
                ? "Agent failed"
                : f.code === "delivery_failed"
                  ? "Delivery failed"
                  : f.code === "checks_failed"
                    ? "Checks failed"
                    : "Error",
            detail: f.message,
          },
        },
      };
    }
    if (this.state === "cancelled") {
      return { type: "RUN_FINISHED", threadId, runId, outcome: { type: "cancelled" } };
    }
    return { type: "RUN_FINISHED", threadId, runId, outcome: { type: "success" } };
  }

  /** Frames of one log event. `id` (the seq) goes on the last frame, unless a message is open. */
  apply(e: Event, audience: Audience = {}): Frame[] {
    // The UI's catalog is not part of the transcript: the ledger moves and nothing is said (no
    // frame, so no resume point), whether or not a run is open.
    if (e.kind === "ui_catalog") {
      const ref = catalogRefOf(e.data);
      if (ref) this.catalog.observe(ref);
      return [];
    }
    // The rest of a team's log (ADR 0074) says no frame yet, and opens no run (`vymalo.team` comes
    // with the web slice).
    if (TEAM_QUIET.has(e.kind)) {
      const roster = this.foldRoster(e);
      // a turn that failed and whose agent said why says it as that member's own failed status
      const reason =
        e.kind === "turn_finished" && e.data.outcome === "failed" ? str(e.data.reason) : undefined;
      if (!roster && reason === undefined) return [];
      const said: Ev[] = [];
      this.now = e.at;
      if (reason === undefined) this.onTeamRoster(e, said);
      else this.onMemberFailed(e, reason, said);
      return said.map((event, i) => (i === said.length - 1 ? { id: e.seq, event } : { event }));
    }
    // Who may read the thread is not part of the transcript (ADR 0040): the log moves, nothing is said
    // (no frame, so no resume point). A reader's copy of an event it may not see is such an event.
    if (e.kind === "thread_shared" || e.kind === "thread_unshared") return [];
    const out: Ev[] = [];
    this.now = e.at;
    // token usage is not the transcript (ADR 0056): a `CUSTOM` inside a run, and folded for its accounting
    if (e.kind === "model_usage" || e.kind === "model_usage_total") {
      this.onUsage(e, out);
      return out.map((event, i) =>
        i === out.length - 1 && !this.openText ? { id: e.seq, event } : { event },
      );
    }
    if (e.kind === "thread_imported") {
      this.onThreadImported(e, out);
      return out.map((event, i) => (i === out.length - 1 ? { id: e.seq, event } : { event }));
    }
    if (e.kind === "thread_forked") {
      this.onThreadForked(e, out);
      return out.map((event, i) => (i === out.length - 1 ? { id: e.seq, event } : { event }));
    }
    // the set of MCP servers is part of every snapshot, and a change is a card of its own
    if (e.kind === "tools_attached" || e.kind === "tools_detached") {
      this.onTools(e, out);
      return out.map((event, i) => (i === out.length - 1 ? { id: e.seq, event } : { event }));
    }
    // the title is part of every snapshot: a rename's own say it
    if (e.kind === "thread_titled")
      this.info = { ...this.info, title: str(e.data.title) ?? this.info.title };
    // and so is the description (ADR 0035); an empty one is a person clearing it
    if (e.kind === "thread_described")
      this.info = { ...this.info, description: str(e.data.description) || undefined };
    // and the memory switch (ADR 0091)
    if (e.kind === "memory_switched") this.memory = e.data.on === true;
    // a message on a finished thread starts the next job; so does a bare `job_started` (a
    // message redelivered to the agent), whose run it opens
    const finished =
      this.state === "idle" ||
      this.state === "done" ||
      this.state === "failed" ||
      this.state === "cancelled";
    const jobStart = e.kind === "job_started" ? Number(e.data.job) : undefined;
    // a job boundary ends the invocation a stopped task left open (ADR 0036)
    if (e.kind === "job_started" && this.invocation) {
      this.closeSteps("canceled", out);
      out.push(Projector.canceledSubagent(this.invocation.id));
      this.invocation = null;
    }
    const begunByMessage = jobStart !== undefined && jobStart === this.jobNumber;
    if (!this.run && finished && e.kind === "user_message") this.beginJob(this.jobNumber + 1);
    if (jobStart !== undefined && jobStart !== this.jobNumber) this.beginJob(jobStart);
    const wasOpen = this.run !== null;
    // (a session event opens a run only when it says something: `ensureRun`, in its own handler;
    // the suggestions open their run themselves, with the snapshot where the real projection says it)
    if (
      !this.run &&
      e.kind !== "user_message" &&
      e.kind !== "thread_state" &&
      e.kind !== "thread_suggested" &&
      e.kind !== "handoff_proposed" &&
      e.kind !== "handoff_decided" &&
      e.kind !== "team_checkpoint" &&
      !isSessionKind(e.kind)
    ) {
      this.openRun(e, out);
    }
    switch (e.kind) {
      case "job_started": {
        out.push({
          type: "ACTIVITY_SNAPSHOT",
          messageId: `job-${jobStart}`,
          activityType: "vymalo.job",
          content: {
            job: jobStart,
            // a child thread's job follows a round of its session (ADR 0072)
            ...(isRecord(e.data.round) ? { round: e.data.round } : {}),
            at: e.at,
          },
          metadata: actorMeta(e),
        });
        if (!begunByMessage && wasOpen) out.push(this.snapshot());
        break;
      }
      case "user_message": {
        // a message during a verification abandons it
        this.closeVerifier("abandoned", out);
        if (this.state === "verifying") this.state = "queued";
        this.checksFailed = false;
        this.lastWasError = false;
        // a message inside an open run ends it and opens its own (ADR 0036)
        const superseding = this.run !== null;
        if (superseding) this.supersedeRun(out);
        const delivery = str(e.data.delivery);
        if (delivery === "interrupt") this.stopping = true;
        this.openRun(e, out, superseding);
        // a person's message ends a hand-off that waited (ADR 0074 decision 4): its card says so
        if (this.handoff) {
          out.push(this.handoffCard(this.handoff, "superseded", e));
          this.handoff = null;
        }
        if (this.checkpoint) {
          out.push(this.checkpointCard(this.checkpoint, "superseded", e));
          this.checkpoint = null;
        }
        const messageId = str(e.data.messageId) ?? `evt-${e.seq}`;
        if (!audience.skipUserMessageIds?.has(messageId)) {
          // the references as the log stores them, none when the message mentions nobody (ADR 0026)
          const mentions = Array.isArray(e.data.mentions) ? e.data.mentions : undefined;
          out.push(
            ...this.textTriad(
              e,
              messageId,
              str(e.data.text) ?? "",
              "user",
              undefined,
              undefined,
              delivery,
              mentions,
              str(e.data.tier),
              str(e.data.networkTier),
              str(e.data.origin),
            ),
          );
        }
        break;
      }
      case "agent_message": {
        const inv = this.ensureInvocation(e, out);
        const id = str(e.data.messageId) ?? `evt-${e.seq}`;
        const text = str(e.data.text) ?? "";
        const final = e.data.final === true;
        if (final) this.lastFinal = text;
        const attr = { subagentRunId: inv.id };
        // what the words are for, when the log says; no member when it does not (ADR 0031)
        const purpose = {
          ...(e.data.purpose === "working" || e.data.purpose === "answer"
            ? { purpose: e.data.purpose }
            : {}),
          ...(e.data.via === "turn_output" ? { via: e.data.via } : {}),
          ...(e.data.stopped === true ? { stopped: true } : {}),
        };
        if (this.openText && text.startsWith(this.openText.said) && this.openText.id === id) {
          const suffix = text.slice(this.openText.said.length);
          if (suffix)
            out.push({ type: "TEXT_MESSAGE_CONTENT", messageId: id, delta: suffix, ...attr });
          this.openText.said = text;
        } else if (this.openText) {
          out.push({ type: "TEXT_MESSAGE_END", messageId: this.openText.id, ...attr });
          this.openText = null;
        }
        if (!this.openText && !(final && this.said.has(`${id}\0${text}`))) {
          if (final) {
            out.push(...this.textTriad(e, id, text, "assistant", inv.id, purpose));
            this.said.add(`${id}\0${text}`);
          } else {
            const [start, content] = this.textTriad(e, id, text, "assistant", inv.id, purpose);
            out.push(start as Ev, content as Ev);
            this.openText = { id, said: text };
          }
        } else if (final && this.openText) {
          out.push({ type: "TEXT_MESSAGE_END", messageId: this.openText.id, ...attr });
          this.said.add(`${this.openText.id}\0${text}`);
          this.openText = null;
        }
        break;
      }
      // what the agent's model thought before its turn (ADR 0044): one reasoning span, the five events of
      // AG-UI's reasoning group, in the open invocation, before the turn's words; not the agent's words, so
      // never `lastFinal`. An open partial text is closed first: a reasoning span never opens inside one.
      case "agent_reasoning": {
        const inv = this.ensureInvocation(e, out);
        const id = str(e.data.messageId) ?? `evt-${e.seq}`;
        if (this.openText) {
          out.push({
            type: "TEXT_MESSAGE_END",
            messageId: this.openText.id,
            subagentRunId: inv.id,
          });
          this.openText = null;
        }
        if (this.reasoningIds.has(id)) break;
        this.reasoningIds.add(id);
        const attr = { subagentRunId: inv.id };
        const text = str(e.data.text) ?? "";
        out.push({ type: "REASONING_START", messageId: id, ...attr, metadata: actorMeta(e) });
        out.push({ type: "REASONING_MESSAGE_START", messageId: id, role: "reasoning", ...attr });
        out.push({
          type: "REASONING_MESSAGE_CONTENT",
          messageId: id,
          delta: e.data.truncated === true ? `${text.trimEnd()}\n\n${REASONING_CUT_NOTE}` : text,
          ...attr,
        });
        out.push({ type: "REASONING_MESSAGE_END", messageId: id, ...attr });
        out.push({ type: "REASONING_END", messageId: id, ...attr });
        break;
      }
      case "agent_step": {
        this.onAgentStep(e, wasOpen, out);
        break;
      }
      case "ask_started": {
        this.onAskStarted(e, wasOpen, out);
        break;
      }
      case "ask_finished": {
        this.onAskFinished(e, wasOpen, out);
        break;
      }
      case "child_session_opened": {
        this.onSessionOpened(e, out);
        break;
      }
      case "child_session_reported": {
        this.onSessionReported(e, out);
        break;
      }
      case "child_session_closed": {
        this.onSessionClosed(e, out);
        break;
      }
      case "child_session_start_asked": {
        this.onStartAsked(e, out);
        break;
      }
      case "child_session_start_ended": {
        this.onStartEnded(e, out);
        break;
      }
      case "child_session_close_asked": {
        this.onCloseAsked(e, out);
        break;
      }
      case "child_session_state": {
        this.onSessionState(e, out);
        break;
      }
      case "agent_status": {
        const inv = this.ensureInvocation(e, out);
        const status = str(e.data.status) ?? "working";
        const detail = str(e.data.detail);
        // what the agent says when it finishes or asks is its answer: an assistant message
        // (`st-<seq>`), not a detail of the status, unless it said exactly that already
        const speaks =
          status === "completed" || status === "input_required" || status === "auth_required";
        if (
          speaks &&
          detail !== undefined &&
          detail.trim() !== "" &&
          this.lastFinal?.trim() !== detail.trim()
        ) {
          if (this.openText) {
            out.push({
              type: "TEXT_MESSAGE_END",
              messageId: this.openText.id,
              subagentRunId: inv.id,
            });
            this.openText = null;
          }
          out.push(...this.textTriad(e, `st-${e.seq}`, detail, "assistant", inv.id));
        }
        out.push(
          this.activity(
            e,
            "vymalo.status",
            { status, ...(detail !== undefined && !speaks ? { detail } : {}) },
            inv.id,
          ),
        );
        if (status === "working" && this.state === "queued") {
          this.state = "working";
          out.push(this.snapshot());
        } else if ((status === "input_required" || status === "auth_required") && !this.stopping) {
          const id = `int-${e.seq}`;
          this.interrupt = {
            id,
            reason: status,
            ...(detail !== undefined ? { message: detail } : {}),
            sub: inv.id,
            ...(typeof e.data.questions === "object" && e.data.questions !== null
              ? { questions: e.data.questions as QuestionSet }
              : {}),
          };
          this.closeSteps("suspended", out);
          out.push({
            type: "SUBAGENT_FINISHED",
            subagentRunId: inv.id,
            outcome: { type: "suspended", interruptIds: [id] },
          });
          this.suspended = inv;
          this.invocation = null;
        } else if (status === "completed") {
          this.closeSteps("canceled", out);
          out.push({ type: "SUBAGENT_FINISHED", subagentRunId: inv.id });
          this.invocation = null;
          // under a gate the agent finishing is not the end: the work is verified, the run stays open
          if (this.job() && !this.stopping) {
            this.verification += 1;
            this.state = "verifying";
            out.push(this.snapshot());
          }
        } else if (status === "failed") {
          const message = detail ?? "the agent failed";
          this.closeSteps("canceled", out);
          out.push({
            type: "SUBAGENT_ERROR",
            subagentRunId: inv.id,
            message,
            code: "agent_failed",
          });
          this.failure = { message, code: "agent_failed" };
          this.invocation = null;
        } else if (status === "canceled") {
          this.closeSteps("canceled", out);
          out.push({
            type: "SUBAGENT_FINISHED",
            subagentRunId: inv.id,
            result: { status: "canceled" },
          });
          this.invocation = null;
        }
        break;
      }
      case "artifact": {
        const inv = this.ensureInvocation(e, out);
        const { name, mimeType, uri, text, file } = e.data;
        // what is verified is what the agent had pushed when it finished
        const pushed = pushedCommit(name, uri, text);
        if (this.job() && this.state !== "verifying" && pushed !== undefined) this.sha = pushed;
        out.push(
          this.activity(
            e,
            "vymalo.artifact",
            {
              ...typedArtifact(name, uri, text, file, mimeType, this.info.threadId),
              name,
              ...(mimeType !== undefined ? { mimeType } : {}),
              ...(uri !== undefined ? { uri } : {}),
              ...(text !== undefined ? { text } : {}),
            },
            inv.id,
          ),
        );
        break;
      }
      case "ui_surface": {
        const inv = this.ensureInvocation(e, out);
        const touched: string[] = [];
        const snapshot = (s: Surface): Ev => ({
          type: "ACTIVITY_SNAPSHOT",
          messageId: s.messageId,
          activityType: "a2ui-surface",
          content: { a2ui_operations: [...s.operations] },
          replace: true,
          subagentRunId: inv.id,
          metadata: actorMeta(e),
        });
        for (const op of Array.isArray(e.data.operations) ? e.data.operations : []) {
          const info = inspectOperation(op);
          if (!info) continue;
          const surface = this.surfaces.get(info.surfaceId) ?? {
            messageId: `a2ui-${e.seq}`,
            operations: [],
          };
          this.surfaces.set(info.surfaceId, surface);
          // a `createSurface` for a surface that exists starts it over: what came before is dead
          // and is no longer replayed (the orchestrator's projector does the same)
          if (info.op === "createSurface") surface.operations = [];
          surface.operations.push(op);
          if (!touched.includes(info.surfaceId)) touched.push(info.surfaceId);
          if (info.op === "deleteSurface") {
            touched.splice(touched.indexOf(info.surfaceId), 1);
            this.surfaces.delete(info.surfaceId);
            out.push(snapshot(surface));
          }
        }
        for (const id of touched) {
          const surface = this.surfaces.get(id);
          if (surface) out.push(snapshot(surface));
        }
        break;
      }
      case "ui_action": {
        // like a user message it answers a blocked thread; unlike one it says nothing in the
        // transcript but a `vymalo.action` activity, and no invocation is open for it
        this.closeVerifier("abandoned", out);
        if (this.state === "blocked" || this.state === "verifying") this.state = "queued";
        this.interrupt = null;
        this.failure = null;
        const { surfaceId, name, sourceComponentId, context } = e.data;
        out.push(
          this.activity(e, "vymalo.action", { surfaceId, name, sourceComponentId, context }),
        );
        break;
      }
      case "check_result": {
        // one card per source in one verification of one attempt, replaced by its later answers; a stale answer is a
        // card of its own and changes nothing else
        const stale = e.data.stale === true;
        const attempt = Number(e.data.attempt) || 1;
        let messageId = `evt-${e.seq}`;
        if (!stale) {
          this.attempt = Math.max(1, attempt);
          // `job.sha` is what the agent pushed (its `branch` artifact), not the commit a check ran on
          if (e.data.status === "failed") this.checksFailed = true;
          if (this.state !== "verifying" && this.state !== "done" && this.state !== "failed") {
            this.state = "verifying";
            out.push(this.snapshot());
          }
          messageId = `check-${attempt}-${Math.max(1, this.verification)}-${String(e.data.source)}`;
        }
        // the verifier is a subagent of its own for as long as its answer is awaited: it starts
        // with its pending card and ends with its verdict
        const verifier = !stale && e.data.source === "verifier";
        if (verifier && e.data.status === "pending") this.openVerifier(e, out);
        out.push({
          type: "ACTIVITY_SNAPSHOT",
          messageId,
          activityType: "vymalo.check",
          content: { ...e.data, at: e.at },
          replace: true,
          metadata: actorMeta(e),
        });
        if (verifier && e.data.status === "passed") this.closeVerifier({ passed: true }, out);
        if (verifier && e.data.status === "failed") this.closeVerifier({ passed: false }, out);
        break;
      }
      case "ci_result": {
        // a CI system reported a check on a commit: a card of its own for every report, never
        // replacing another (the id ends in the report's place in the log); the `check_result` that
        // follows, when the report counts, is what changes the state
        const d = e.data;
        const sha = String(d.sha ?? "");
        const link = typeof d.url === "string" && /^https?:\/\//i.test(d.url) ? d.url : undefined;
        const content: Record<string, unknown> = {
          name: d.name,
          conclusion: d.conclusion,
          passed: ["success", "neutral", "skipped"].includes(String(d.conclusion)),
          sha,
          shortSha: sha.slice(0, 7),
          provider: d.provider,
          repository: d.repository,
        };
        if (typeof d.branch === "string") content.branch = d.branch;
        if (link) content.url = link;
        if (typeof d.summary === "string") content.summary = d.summary;
        content.at = e.at;
        out.push({
          type: "ACTIVITY_SNAPSHOT",
          messageId: `ci-${String(d.provider)}-${sha}-${String(d.name)}-${e.seq}`,
          activityType: "vymalo.ci",
          content,
          replace: false,
          metadata: actorMeta(e),
        });
        break;
      }
      case "trusted_request": {
        // an agent asked the client to draw a trusted component (ADR 0083, trusted-components/v1): a
        // card of its own for every request, never replacing another (`trusted-<seq>`); the client
        // draws the interface, its frame and the sentence the agent cannot cross, and the card holds
        // no secret. The thread's state does not move
        out.push({
          type: "ACTIVITY_SNAPSHOT",
          messageId: `trusted-${e.seq}`,
          activityType: "vymalo.trustedRequest",
          content: {
            component: e.data.component,
            hints: isRecord(e.data.hints) ? e.data.hints : {},
            at: e.at,
          },
          replace: false,
          metadata: actorMeta(e),
        });
        break;
      }
      case "handoff_proposed": {
        this.onHandoffProposed(e, out);
        break;
      }
      case "handoff_decided": {
        this.onHandoffDecided(e, out);
        break;
      }
      case "team_checkpoint": {
        if (isRecord(e.data.decision)) this.onCheckpointAnswered(e, out);
        else this.onCheckpointAsked(e, out);
        break;
      }
      case "rework": {
        // the gate failed and the agent is sent back: the divider, then the next attempt's
        // invocation (the delegation is already on its way, so the run shows it working)
        this.closeVerifier("abandoned", out);
        this.attempt = Number(e.data.attempt) || this.attempt + 1;
        this.sha = undefined;
        this.checksFailed = false;
        this.state = "queued";
        out.push({
          type: "ACTIVITY_SNAPSHOT",
          messageId:
            this.jobNumber > 1
              ? `rework-j${this.jobNumber}-${this.attempt}`
              : `rework-${this.attempt}`,
          activityType: "vymalo.rework",
          content: { ...e.data, at: e.at },
          replace: true,
          metadata: actorMeta(e),
        });
        if (!this.invocation) {
          const actor = this.lastAgent ?? {
            type: "agent" as const,
            name: this.info.target.agentId,
          };
          this.invocation = { id: `sub-${e.seq}`, event: { ...e, actor } };
          this.lastFinal = undefined;
          out.push(this.startedEvent(this.invocation));
        }
        out.push(this.snapshot());
        break;
      }
      case "error": {
        const message = str(e.data.message) ?? "";
        // the orchestrator's own error that cannot be retried, while a stop is on its way, is the
        // agent that could not be stopped: the job goes on and is judged again (ADR 0036, row 7)
        if (this.stopping && e.data.retryable !== true && e.actor.type === "system") {
          this.stopping = false;
        }
        out.push(
          this.activity(
            e,
            "vymalo.error",
            { message, retryable: e.data.retryable === true },
            this.invocation?.id,
          ),
        );
        if (this.invocation) {
          this.closeSteps("canceled", out);
          out.push({
            type: "SUBAGENT_ERROR",
            subagentRunId: this.invocation.id,
            message,
            code: "delivery_failed",
          });
          this.invocation = null;
        }
        // an error right after a failed check is the gate out of attempts; any other is a delivery
        const code =
          this.checksFailed && e.data.retryable !== true ? "checks_failed" : "delivery_failed";
        this.failure = { message, code };
        this.lastWasError = true;
        break;
      }
      // The suggestions under a job's final answer (ADR 0035, amended 2026-11-28; the real
      // projection's `on_thread_suggested`): a card of their own, `suggestions-<job>`, which fills
      // the message box and never sends (ADR 0013, rule 7). Inside a run: the card. Outside any run
      // with the thread active: the run opens (with the snapshot) and holds it. Otherwise a
      // producer-initiated run of its own holds the card and closes at once, which the web drops
      // when it has nothing else to show for it.
      case "thread_suggested": {
        const active =
          this.state === "queued" || this.state === "working" || this.state === "verifying";
        // the real `open_run(.., snapshot = active)`: an active thread's run opens with the
        // snapshot, and one that is over closes at once with the snapshot after the card
        if (!this.run) this.openRun(e, out, false, active);
        const job = Number(e.data.job);
        out.push({
          type: "ACTIVITY_SNAPSHOT",
          messageId: `suggestions-${job}`,
          activityType: "vymalo.suggestions",
          content: {
            job,
            suggestions: Array.isArray(e.data.suggestions)
              ? e.data.suggestions.filter((s): s is string => typeof s === "string")
              : [],
            at: e.at,
          },
          metadata: actorMeta(e),
        });
        if (!wasOpen) this.settle(out);
        break;
      }
      // A person renamed the thread (the real projection's `on_thread_titled`), or the thread was
      // described (`on_thread_described`, ADR 0035): inside a run a snapshot with the new title or
      // description; outside any, a run of its own that holds the snapshot (said by `openRun`) and
      // ends as the thread's state ends a run, which the web drops as material-less
      case "thread_titled":
      case "thread_described":
      case "memory_switched": {
        if (wasOpen) out.push(this.snapshot());
        else if (
          this.state !== "queued" &&
          this.state !== "working" &&
          this.state !== "verifying"
        ) {
          this.suspendSessions(undefined, out);
          out.push(this.runEnd());
          this.run = null;
          this.invocation = null;
        }
        break;
      }
      case "thread_state": {
        if (!this.run) this.openRun(e, out);
        this.state = e.data.state as ThreadState;
        this.stopping = false;
        // a verifier still waited for when the run ends never answered (a timeout, a cancel, or
        // another source decided the round); the run's success is its pass
        this.closeVerifier(this.state === "done" ? { passed: true } : "abandoned", out);
        this.closeOpenInvocation(out);
        this.suspendSessions(undefined, out);
        out.push(this.snapshot());
        out.push(this.runEnd());
        this.run = null;
        this.invocation = null;
        // a thread that waits or failed says it again when a rename closes a run of its own
        this.interrupt = this.state === "blocked" ? this.interrupt : null;
        this.failure = this.state === "blocked" || this.state === "failed" ? this.failure : null;
        break;
      }
    }
    return out.map((event, i) => {
      const last = i === out.length - 1;
      return last && !this.openText ? { id: e.seq, event } : { event };
    });
  }
}
