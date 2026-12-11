import type { TeamsLimits } from "@/features/chat/hooks/use-ui-config";
import type { ApiTeam, ApiTeamInput } from "@/lib/api/types";

/*
 * The editor of a team preset (ADR 0074, docs/api/teams-v1.md): the form's model, how it becomes the request, and what each
 * refusal says and where. **The orchestrator judges every value.** The form checks only that a number field holds a whole
 * number, because nothing else can be sent for it; ranges, names, agents and the rest are the server's, and its answer is shown
 * beside the field its `at` names. A problem never quotes a value, so no word here is one the person did not type.
 */

export type History = "agent-keeps" | "orchestrator-sends";
export type Approval = "ask" | "auto" | "after";

export type MemberFields = {
  /** Stable across renames and moves; the lead and the checkpoint rules point at it, not at the name. */
  key: string;
  name: string;
  /** Once the person types a name, it no longer follows the agent. */
  nameTouched: boolean;
  agentId: string;
  /** Empty is the agent's default release. */
  release: string;
  role: string;
  history: History;
};

export type TeamFields = {
  title: string;
  name: string;
  members: MemberFields[];
  /** The key of a member. */
  lead: string;
  charter: string;
  maxHandoffs: string;
  approval: Approval;
  afterSeconds: string;
  /** Keys of members: pause after each of them. */
  pauseAfter: string[];
  pauseBeforePullRequest: boolean;
  pushTokens: string;
  summary: boolean;
};

export const DEFAULT_AFTER_SECONDS = "30";

let counter = 0;
const nextKey = () => `m${++counter}`;

/** A member name that no other member holds: `base`, then `base-2`, `base-3`. */
export function freeName(base: string, others: readonly string[]): string {
  const taken = new Set(others);
  if (!taken.has(base)) return base;
  for (let n = 2; ; n++) {
    const candidate = `${base}-${n}`;
    if (!taken.has(candidate)) return candidate;
  }
}

export function blankMember(): MemberFields {
  return {
    key: nextKey(),
    name: "",
    nameTouched: false,
    agentId: "",
    release: "",
    role: "",
    history: "agent-keeps",
  };
}

export function blankTeam(limits: TeamsLimits): TeamFields {
  const members = Array.from({ length: limits.minMembers }, blankMember);
  return {
    title: "",
    name: "",
    members,
    lead: members[0]?.key ?? "",
    charter: "",
    maxHandoffs: String(limits.defaultMaxHandoffs),
    approval: "ask",
    afterSeconds: DEFAULT_AFTER_SECONDS,
    pauseAfter: [],
    pauseBeforePullRequest: false,
    pushTokens: String(limits.defaultPushTokens),
    summary: false,
  };
}

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/** What a saved preset's approval is, for the form; anything not understood is the default, `ask`. */
function approvalOf(value: unknown): { approval: Approval; seconds: string } {
  if (value === "auto") return { approval: "auto", seconds: DEFAULT_AFTER_SECONDS };
  if (isRecord(value) && isRecord(value.after) && typeof value.after.seconds === "number") {
    return { approval: "after", seconds: String(value.after.seconds) };
  }
  return { approval: "ask", seconds: DEFAULT_AFTER_SECONDS };
}

/** The form for a preset read from the server. */
export function fieldsOf(team: ApiTeam): TeamFields {
  const members: MemberFields[] = team.members.map((m) => ({
    key: nextKey(),
    name: m.name,
    nameTouched: true,
    agentId: m.target.agentId,
    release: m.target.release ?? "",
    role: m.role,
    history: m.history === "orchestrator-sends" ? "orchestrator-sends" : "agent-keeps",
  }));
  const keyOf = (name: string) => members.find((m) => m.name === name)?.key;
  const after = team.checkpoints?.after;
  const approval = approvalOf(team.handoffApproval);
  return {
    title: team.title,
    name: team.name,
    members,
    lead: keyOf(team.lead) ?? members[0]?.key ?? "",
    charter: team.charter,
    maxHandoffs: String(team.maxHandoffs),
    approval: approval.approval,
    afterSeconds: approval.seconds,
    pauseAfter: Array.isArray(after)
      ? after.flatMap((n) => (typeof n === "string" ? (keyOf(n) ?? []) : []))
      : [],
    pauseBeforePullRequest: team.checkpoints?.beforePullRequest === true,
    pushTokens: String(team.pushTokens),
    summary: team.summary === true,
  };
}

/** The form without one member: a lead that pointed at it moves to the first member, a pause rule for it is dropped. */
export function withoutMember(fields: TeamFields, key: string): TeamFields {
  const members = fields.members.filter((m) => m.key !== key);
  return {
    ...fields,
    members,
    lead: fields.lead === key ? (members[0]?.key ?? "") : fields.lead,
    pauseAfter: fields.pauseAfter.filter((k) => k !== key),
  };
}

// ------------------------------------------------------------------------------------------------ where a refusal points

export type MemberPart = "name" | "agentId" | "release" | "role";

export type Target =
  | {
      field:
        | "title"
        | "name"
        | "charter"
        | "members"
        | "lead"
        | "maxHandoffs"
        | "handoffApproval"
        | "checkpoints"
        | "pushTokens"
        | "form";
    }
  /** `part` is null when the problem names the member and no part of it (`members.<i>`). */
  | { field: "member"; index: number; part: MemberPart | null };

const TOP = [
  "title",
  "name",
  "charter",
  "members",
  "lead",
  "maxHandoffs",
  "handoffApproval",
  "pushTokens",
] as const;
const PARTS: readonly string[] = ["name", "agentId", "release", "role"];

/** Where a save was refused, from `at`; anything this does not understand is the form as a whole. */
export function parseAt(at: string | undefined): Target {
  if (at === undefined) return { field: "form" };
  if ((TOP as readonly string[]).includes(at)) return { field: at as (typeof TOP)[number] };
  if (at === "checkpoints" || at.startsWith("checkpoints.")) return { field: "checkpoints" };
  const m = /^members\.(0|[1-9][0-9]?)(?:\.([A-Za-z]+))?$/.exec(at);
  if (!m) return { field: "form" };
  const part = m[2];
  if (part !== undefined && !PARTS.includes(part)) return { field: "form" };
  return { field: "member", index: Number(m[1]), part: (part as MemberPart | undefined) ?? null };
}

// ------------------------------------------------------------------------------------------------ the request

export type Problem = { status: number; code?: string | undefined; at?: string | undefined };

export type Failure = {
  message: string;
  target: Target;
  /** The outcome is not what the person asked for or is not known: the list must be read again. */
  reread: boolean;
  /** The preset changed since it was opened: the form keeps what was typed and offers the current version. */
  stale?: boolean;
  /** 404: the preset is not there any more (or is not the person's): there is nothing left to write. */
  gone?: boolean;
};

const FORM: Target = { field: "form" };

/** A field that must hold a whole number, said before anything is sent. */
function whole(text: string, target: Target, label: string): number | Failure {
  const trimmed = text.trim();
  if (!/^[0-9]{1,9}$/.test(trimmed)) {
    return { message: `${label} is a whole number.`, target, reread: false };
  }
  return Number(trimmed);
}

export type Built = { ok: true; input: ApiTeamInput } | { ok: false; failure: Failure };

/** The request for a form. Names are sent as typed but for the edge spaces; the server judges them. */
export function buildInput(fields: TeamFields): Built {
  const maxHandoffs = whole(fields.maxHandoffs, { field: "maxHandoffs" }, "The most hand-offs");
  if (typeof maxHandoffs !== "number") return { ok: false, failure: maxHandoffs };
  const pushTokens = whole(fields.pushTokens, { field: "pushTokens" }, "The history budget");
  if (typeof pushTokens !== "number") return { ok: false, failure: pushTokens };
  let handoffApproval: ApiTeamInput["handoffApproval"] = "ask";
  if (fields.approval === "auto") handoffApproval = "auto";
  if (fields.approval === "after") {
    const seconds = whole(fields.afterSeconds, { field: "handoffApproval" }, "The wait");
    if (typeof seconds !== "number") return { ok: false, failure: seconds };
    handoffApproval = { after: { seconds } };
  }
  const nameOf = (key: string) => fields.members.find((m) => m.key === key)?.name.trim() ?? "";
  const after = fields.pauseAfter.map(nameOf);
  const checkpoints =
    after.length > 0 || fields.pauseBeforePullRequest
      ? {
          ...(after.length > 0 ? { after } : {}),
          ...(fields.pauseBeforePullRequest ? { beforePullRequest: true } : {}),
        }
      : undefined;
  return {
    ok: true,
    input: {
      name: fields.name.trim(),
      title: fields.title.trim(),
      lead: nameOf(fields.lead),
      members: fields.members.map((m) => {
        const release = m.release.trim();
        return {
          name: m.name.trim(),
          target: { agentId: m.agentId.trim(), ...(release ? { release } : {}) },
          role: m.role,
          history: m.history,
        };
      }),
      charter: fields.charter,
      maxHandoffs,
      handoffApproval,
      ...(checkpoints ? { checkpoints } : {}),
      pushTokens,
      summary: fields.summary,
    },
  };
}

// ------------------------------------------------------------------------------------------------ the words

/** What the form's words may name: the numbers the deployment enforces. */
export type Context = Pick<
  TeamsLimits,
  | "limit"
  | "minMembers"
  | "maxMembers"
  | "maxCharterBytes"
  | "minMaxHandoffs"
  | "maxMaxHandoffs"
  | "minPushTokens"
  | "maxPushTokens"
> & {
  /** The name as sent, for "You already have a team named x". */
  name: string;
};

const STALE =
  "This team was changed elsewhere since you opened it. Your changes are still here: copy what you want to keep, then press Load the current version to start again from it.";
const LOST =
  "Your team could not be saved just now, and the change may or may not have been made. The list was read again: check it.";

const num = (n: number) => n.toLocaleString("en-US");

export function failureOf(problem: Problem, ctx: Context): Failure {
  const { status, code, at } = problem;
  const target = parseAt(at);
  const say = (
    message: string,
    extra: Omit<Failure, "message" | "target" | "reread"> & {
      reread?: boolean;
      target?: Target;
    } = {},
  ): Failure => {
    const { reread = false, target: t = target, ...rest } = extra;
    return { message, target: t, reread, ...rest };
  };
  const n = target.field === "member" ? target.index + 1 : 0;
  switch (code) {
    case "bad_name":
      return say(
        "A name is 1 to 32 lowercase letters, digits or hyphens, and starts with a letter or a digit.",
        { target: { field: "name" } },
      );
    case "bad_title":
      return say("A title is 1 to 120 characters on one line, with no space at either end.", {
        target: { field: "title" },
      });
    case "bad_charter":
      return say(
        `The charter is at most ${num(ctx.maxCharterBytes)} bytes of text with no control characters.`,
        { target: { field: "charter" } },
      );
    case "bad_members":
      return say(
        `A team has ${ctx.minMembers} to ${ctx.maxMembers} members, and no two of them share a name.`,
        { target: { field: "members" } },
      );
    case "bad_member_name":
      return say(
        `Member ${n}: a name is 1 to 32 letters, digits, hyphens or underscores, and no two members share one.`,
        { target: target.field === "member" ? { ...target, part: "name" } : target },
      );
    case "bad_member_agent":
      return say(`Member ${n}: choose the agent this member is.`, {
        target: target.field === "member" ? { ...target, part: "agentId" } : target,
      });
    case "bad_member_release":
      return say(`Member ${n}: a release is 1 to 64 characters with no spaces.`, {
        target: target.field === "member" ? { ...target, part: "release" } : target,
      });
    case "bad_member_role":
      return say(`Member ${n}: a role is at most 280 characters of plain text.`, {
        target: target.field === "member" ? { ...target, part: "role" } : target,
      });
    case "member_agent_refused":
      return say(
        `Member ${n}: you may not use this agent. Choose another one, or ask whoever runs this deployment for access.`,
        { target: target.field === "member" ? { ...target, part: "agentId" } : target },
      );
    case "bad_lead":
      return say("The lead is one of the members.", { target: { field: "lead" } });
    case "bad_max_handoffs":
      return say(
        `The most hand-offs for one message is ${ctx.minMaxHandoffs} to ${ctx.maxMaxHandoffs}.`,
        { target: { field: "maxHandoffs" } },
      );
    case "bad_handoff_approval":
      return say("Approval is Ask me, Never ask, or Ask me, then go on after 5 to 600 seconds.", {
        target: { field: "handoffApproval" },
      });
    case "bad_checkpoint":
      return say("A pause rule names a member that is not on the team.", {
        target: { field: "checkpoints" },
      });
    case "bad_push_tokens":
      return say(
        `The history budget is ${num(ctx.minPushTokens)} to ${num(ctx.maxPushTokens)} tokens.`,
        { target: { field: "pushTokens" } },
      );
    case "name_taken":
      return say(`You already have a team named ${ctx.name}. Choose another name.`, {
        target: { field: "name" },
      });
    case "too_many_teams":
      return say(
        `You have ${ctx.limit} teams, the most one person can have. Delete one to add another.`,
        { target: FORM, reread: true },
      );
    case "stale_revision":
      return say(STALE, { target: FORM, reread: true, stale: true });
    case "no_access":
      return say("Your roles grant no access to this app.", { target: FORM });
    default:
  }
  if (status === 404)
    return say("This team no longer exists.", { target: FORM, reread: true, gone: true });
  if (status === 400 || status === 415) {
    return say("The app sent something the server could not read. Reload the page and try again.", {
      target: FORM,
    });
  }
  if (status === 0 || status >= 500) return say(LOST, { target: FORM, reread: true });
  if (status === 401) return say("Your session has ended. Sign in again.", { target: FORM });
  if (status === 403) return say("Your roles do not let you change teams.", { target: FORM });
  if (status === 429) return say("Too many requests. Try again in a moment.", { target: FORM });
  return say("Your team could not be saved: the server did not accept it.", { target: FORM });
}

/** The words for a `getTeam` that did not answer. */
export function readFailureOf(problem: Pick<Problem, "status">): {
  message: string;
  reread: boolean;
  gone: boolean;
} {
  if (problem.status === 404) {
    return { message: "This team no longer exists.", reread: true, gone: true };
  }
  if (problem.status === 403) {
    return { message: "Your roles do not let you change teams.", reread: false, gone: false };
  }
  return {
    message: "The team could not be loaded just now. Try again in a moment.",
    reread: false,
    gone: false,
  };
}

const encoder = new TextEncoder();
/** The length in UTF-8 bytes, which is what the charter's limit counts. */
export const byteLength = (text: string): number => encoder.encode(text).length;
