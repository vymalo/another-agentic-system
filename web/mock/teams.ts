/**
 * The mock's team presets (ADR 0074, docs/api/teams-v1.md): `listTeams`, `createTeam`, `getTeam`, `replaceTeam` and
 * `deleteTeam`, and the constants it serves as `teams` in `getConfig`. It is a function of one session's shelf and the
 * request, with no I/O of its own (`server.ts` reads the body and writes the answer), and it judges in the order the
 * contract fixes: 415, the shape (400 `bad_request`), then for a replace 404 and 409 `stale_revision`, then the values
 * (400 with `code` and `at`), the agents (422 `member_agent_refused`) and last the store (409 `name_taken`, then
 * `too_many_teams`). A preset is its owner's alone: another session's is a 404. A problem never holds a word of the preset.
 *
 * A revision is a number of one sequence per shelf, never given twice, a delete included. A body that changes nothing
 * writes nothing and keeps the revision.
 */
import { randomInt } from "node:crypto";
import type { components } from "./schema-types";

export type Team = components["schemas"]["Team"];
export type TeamInput = components["schemas"]["TeamInput"];
type Member = components["schemas"]["TeamMember"];

/** The constants of the contract, also served as `teams` of `getConfig`. */
export const TEAMS_CONFIG = {
  limit: 50,
  minMembers: 2,
  maxMembers: 8,
  maxCharterBytes: 4096,
  minMaxHandoffs: 6,
  maxMaxHandoffs: 20,
  defaultMaxHandoffs: 6,
  minPushTokens: 4000,
  maxPushTokens: 100_000,
  defaultPushTokens: 24_000,
} as const;

const MAX_TITLE = 120;
const MAX_NAME = 32;
const MAX_ROLE = 280;
const MAX_RELEASE = 64;
const MIN_SECONDS = 5;
const MAX_SECONDS = 600;
const ID = /^t-[a-z0-9]{12}$/;

/** One session's presets, and the one sequence of revisions. `enabled: false` is a deployment without presets. */
export type Shelf = { items: Team[]; enabled: boolean; next: number };
export const newShelf = (): Shelf => ({ items: [], enabled: true, next: 1 });

export type Reply = { status: number; body?: unknown; type?: string };

const problem = (
  status: number,
  title: string,
  detail?: string,
  code?: string,
  at?: string,
): Reply => ({
  status,
  type: "application/problem+json",
  body: {
    title,
    status,
    ...(detail ? { detail } : {}),
    ...(code ? { code } : {}),
    ...(at ? { at } : {}),
  },
});

const bad = (code: string, at: string, detail: string): Reply =>
  problem(400, "Bad Request", detail, code, at);

const ALPHABET = "abcdefghijklmnopqrstuvwxyz0123456789";
const newId = (): string =>
  `t-${Array.from({ length: 12 }, () => ALPHABET[randomInt(ALPHABET.length)]).join("")}`;

const isRec = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);
const scalars = (s: string): number => Array.from(s).length;
const hasControl = (s: string, allowed = ""): boolean =>
  Array.from(s).some((c) => {
    const n = c.codePointAt(0) ?? 0;
    return (n <= 0x1f || (n >= 0x7f && n <= 0x9f)) && !allowed.includes(c);
  });
const BIDI = /[\u202a-\u202e\u2066-\u2069\u2028\u2029]/;
const hasBidi = (s: string): boolean => BIDI.test(s);
const memberName = (raw: string): string | null => {
  const name = raw.startsWith("@") ? raw.slice(1) : raw;
  return name !== "" && scalars(name) <= MAX_NAME && /^[A-Za-z0-9_-]+$/.test(name) ? name : null;
};

const isWhole = (v: unknown): v is number => typeof v === "number" && Number.isInteger(v);

/** The body is the JSON of a `TeamInput`: only its shape, in fixed words that quote nothing. */
function shapeOf(body: unknown): body is TeamInput {
  if (!isRec(body)) return false;
  const text = ["name", "title", "lead", "charter"].every((k) => typeof body[k] === "string");
  if (!text || !isWhole(body.maxHandoffs) || !isWhole(body.pushTokens)) return false;
  if (!Array.isArray(body.members)) return false;
  for (const m of body.members) {
    if (!isRec(m) || typeof m.name !== "string" || typeof m.role !== "string") return false;
    if (!isRec(m.target) || typeof m.target.agentId !== "string") return false;
    if (m.target.release !== undefined && typeof m.target.release !== "string") return false;
    if (m.history !== undefined && typeof m.history !== "string") return false;
  }
  if (body.summary !== undefined && typeof body.summary !== "boolean") return false;
  if (body.checkpoints !== undefined) {
    const c = body.checkpoints;
    if (!isRec(c)) return false;
    if (c.beforePullRequest !== undefined && typeof c.beforePullRequest !== "boolean") return false;
    if (
      c.after !== undefined &&
      !(Array.isArray(c.after) && c.after.every((n) => typeof n === "string"))
    )
      return false;
  }
  return true;
}

/** The seconds of an `{after: {seconds}}` approval, `null` for `ask` and `auto`, `false` for anything else. */
function approvalSeconds(v: unknown): number | null | false {
  if (v === undefined || v === "ask" || v === "auto") return null;
  if (isRec(v) && isRec(v.after) && Object.keys(v).length === 1) {
    const s = v.after.seconds;
    if (isWhole(s)) return s;
  }
  return false;
}

/** The first rule the values break (`TeamPreset::new`), or `undefined`. */
export function refusalOf(input: TeamInput): Reply | undefined {
  if (!/^[a-z0-9][a-z0-9-]{0,31}$/.test(input.name)) {
    return bad("bad_name", "name", "a name is 1 to 32 lowercase letters, digits or hyphens");
  }
  const { title, charter } = input;
  if (
    scalars(title) < 1 ||
    scalars(title) > MAX_TITLE ||
    hasControl(title) ||
    hasBidi(title) ||
    title !== title.trim()
  ) {
    return bad("bad_title", "title", "the title is not 1 to 120 characters without edge spaces");
  }
  if (
    Buffer.byteLength(charter, "utf8") > TEAMS_CONFIG.maxCharterBytes ||
    hasControl(charter, "\t\n\r") ||
    hasBidi(charter)
  ) {
    return bad("bad_charter", "charter", "the charter is not at most 4096 bytes of plain text");
  }
  const { members } = input;
  if (members.length < TEAMS_CONFIG.minMembers || members.length > TEAMS_CONFIG.maxMembers) {
    return bad("bad_members", "members", "a team has 2 to 8 members");
  }
  const seen = new Set<string>();
  for (const [i, m] of members.entries()) {
    const at = `members.${i}`;
    const name = memberName(m.name);
    if (name === null || seen.has(name)) {
      return bad("bad_member_name", `${at}.name`, "a member name is plain and unique");
    }
    seen.add(name);
    if (!/^[a-z0-9][a-z0-9-]{0,62}$/.test(m.target.agentId)) {
      return bad("bad_member_agent", `${at}.agentId`, "a member's agent is not an agent id");
    }
    const release = m.target.release;
    if (
      release !== undefined &&
      (scalars(release) < 1 || scalars(release) > MAX_RELEASE || !/^[\x21-\x7e]+$/.test(release))
    ) {
      return bad(
        "bad_member_release",
        `${at}.release`,
        "a release is 1 to 64 printable characters",
      );
    }
    if (scalars(m.role) > MAX_ROLE || hasControl(m.role) || hasBidi(m.role)) {
      return bad("bad_member_role", `${at}.role`, "a role is plain text of at most 280 characters");
    }
    if (
      m.history !== undefined &&
      m.history !== "agent-keeps" &&
      m.history !== "orchestrator-sends"
    ) {
      return bad("bad_member_name", `${at}.history`, "a member's history is not known");
    }
  }
  const lead = memberName(input.lead);
  if (lead === null || !seen.has(lead)) return bad("bad_lead", "lead", "the lead is a member");
  if (
    input.maxHandoffs < TEAMS_CONFIG.minMaxHandoffs ||
    input.maxHandoffs > TEAMS_CONFIG.maxMaxHandoffs
  ) {
    return bad("bad_max_handoffs", "maxHandoffs", "the most hand-offs is 6 to 20");
  }
  const seconds = approvalSeconds(input.handoffApproval);
  if (seconds === false || (seconds !== null && (seconds < MIN_SECONDS || seconds > MAX_SECONDS))) {
    return bad(
      "bad_handoff_approval",
      "handoffApproval",
      "approval is ask, auto, or after 5 to 600 seconds",
    );
  }
  for (const rule of Array.isArray(input.checkpoints?.after) ? input.checkpoints.after : []) {
    const n = typeof rule === "string" ? memberName(rule) : null;
    if (n === null || !seen.has(n)) {
      return bad("bad_checkpoint", `checkpoints.after.${rule}`, "a pause rule names a member");
    }
  }
  if (
    input.pushTokens < TEAMS_CONFIG.minPushTokens ||
    input.pushTokens > TEAMS_CONFIG.maxPushTokens
  ) {
    return bad("bad_push_tokens", "pushTokens", "the history budget is 4000 to 100000 tokens");
  }
  return undefined;
}

export type Caller = {
  /** The ids of the agents the person may send to (`agent.invoke`, and listed). */
  agents: readonly string[];
};

export type Request = {
  method: string;
  /** The path after `/api/teams`: `""` or `/t-abc...`. */
  rest: string;
  search: URLSearchParams;
  contentType?: string | undefined;
  /** The JSON body, or `undefined` when it is none or is not JSON. */
  body: unknown;
};

export function handleTeams(
  shelf: Shelf,
  caller: Caller,
  request: Request,
  now: Date,
): Reply | undefined {
  const { method, rest } = request;
  if (!shelf.enabled) return problem(404, "Not found", "team presets are not enabled here");
  if (rest === "") {
    if (method === "GET") return list(shelf, request.search);
    if (method === "POST") return create(shelf, caller, request, now);
    return undefined;
  }
  const match = /^\/([^/]+)$/.exec(rest)?.[1];
  if (match === undefined) return undefined;
  if (method !== "GET" && method !== "PUT" && method !== "DELETE") return undefined;
  if (!ID.test(match)) return problem(400, "Bad Request", "the id is not a team id", "bad_request");
  const found = shelf.items.find((t) => t.id === match);
  if (method === "GET") return found ? { status: 200, body: found } : problem(404, "Not found");
  if (method === "PUT") return replace(shelf, caller, request, found, now);
  return remove(shelf, request.search, found);
}

function list(shelf: Shelf, search: URLSearchParams): Reply {
  const cursor = search.get("cursor");
  if (cursor !== null && cursor !== "" && !ID.test(cursor)) {
    return problem(400, "Bad Request", "the cursor is not a team id", "bad_cursor");
  }
  const sorted = [...shelf.items].sort((a, b) => (a.id < b.id ? -1 : 1));
  const after = cursor ? sorted.filter((t) => t.id > cursor) : sorted;
  const page = after.slice(0, TEAMS_CONFIG.limit);
  const last = page[page.length - 1];
  return {
    status: 200,
    body: {
      limit: TEAMS_CONFIG.limit,
      held: shelf.items.length,
      items: page.map((t) => ({
        id: t.id,
        name: t.name,
        title: t.title,
        lead: t.lead,
        memberCount: t.members.length,
        revision: t.revision,
        updatedAt: t.updatedAt,
      })),
      ...(after.length > page.length && last ? { nextCursor: last.id } : {}),
    },
  };
}

/** The media type is judged first: a refusal, or `undefined` when the body is `application/json`. */
function mediaType(request: Request): Reply | undefined {
  const type = (request.contentType ?? "").split(";")[0]?.trim().toLowerCase();
  return type === "application/json"
    ? undefined
    : problem(415, "Unsupported Media Type", "the body is application/json", "unsupported");
}

/** The checks after the shape: values, then agents. */
function valuesAndAgents(caller: Caller, input: TeamInput): Reply | undefined {
  const refused = refusalOf(input);
  if (refused) return refused;
  for (const [i, m] of input.members.entries()) {
    if (!caller.agents.includes(m.target.agentId)) {
      return problem(
        422,
        "Unprocessable Entity",
        "you may not use this agent",
        "member_agent_refused",
        `members.${i}.agentId`,
      );
    }
  }
  return undefined;
}

const nameTaken = (shelf: Shelf, name: string, except?: string): boolean =>
  shelf.items.some((t) => t.name === name && t.id !== except);

const tooMany = (): Reply =>
  problem(
    409,
    "Conflict",
    `you hold ${TEAMS_CONFIG.limit} teams, the most one person can`,
    "too_many_teams",
  );

const taken = (): Reply =>
  problem(409, "Conflict", "you already have a team of this name", "name_taken", "name");

/** What a preset keeps of an input: the members with their history spelled out, and only the keys that are set. */
function normalised(input: TeamInput): TeamInput {
  const out: TeamInput = {
    name: input.name,
    title: input.title,
    lead: input.lead.replace(/^@/, ""),
    members: input.members.map(
      (m): Member => ({
        name: m.name.replace(/^@/, ""),
        target: {
          agentId: m.target.agentId,
          ...(m.target.release !== undefined ? { release: m.target.release } : {}),
        },
        role: m.role,
        history: m.history ?? "agent-keeps",
      }),
    ),
    charter: input.charter,
    maxHandoffs: input.maxHandoffs,
    handoffApproval: input.handoffApproval ?? "ask",
    pushTokens: input.pushTokens,
    summary: input.summary === true,
  };
  const after = Array.isArray(input.checkpoints?.after)
    ? (input.checkpoints.after as string[]).map((n) => n.replace(/^@/, ""))
    : [];
  const before = input.checkpoints?.beforePullRequest === true;
  if (after.length > 0 || before) {
    out.checkpoints = {
      ...(after.length > 0 ? { after } : {}),
      ...(before ? { beforePullRequest: true } : {}),
    };
  }
  return out;
}

function create(shelf: Shelf, caller: Caller, request: Request, now: Date): Reply {
  const unsupported = mediaType(request);
  if (unsupported) return unsupported;
  const first = request.body;
  if (!shapeOf(first)) return problem(400, "Bad Request", "the body is a team", "bad_request");
  const refused = valuesAndAgents(caller, first);
  if (refused) return refused;
  if (nameTaken(shelf, first.name)) return taken();
  if (shelf.items.length >= TEAMS_CONFIG.limit) return tooMany();
  const team: Team = {
    ...normalised(first),
    id: newId(),
    revision: String(shelf.next++),
    updatedAt: now.toISOString(),
  };
  shelf.items.push(team);
  return { status: 201, body: team };
}

const sameInput = (a: Team, b: TeamInput): boolean => {
  const { id: _id, revision: _revision, updatedAt: _updatedAt, ...held } = a;
  return JSON.stringify(sortKeys(held)) === JSON.stringify(sortKeys(normalised(b)));
};
const sortKeys = (v: unknown): unknown =>
  Array.isArray(v)
    ? v.map(sortKeys)
    : isRec(v)
      ? Object.fromEntries(
          Object.keys(v)
            .sort()
            .map((k) => [k, sortKeys(v[k])]),
        )
      : v;

function replace(
  shelf: Shelf,
  caller: Caller,
  request: Request,
  found: Team | undefined,
  now: Date,
): Reply {
  const unsupported = mediaType(request);
  if (unsupported) return unsupported;
  const body = request.body;
  if (!shapeOf(body) || typeof (body as Record<string, unknown>).revision !== "string") {
    return problem(400, "Bad Request", "the body is a team and its revision", "bad_request");
  }
  if (!found) return problem(404, "Not found");
  const revision = (body as unknown as { revision: string }).revision;
  if (revision !== found.revision) {
    return problem(409, "Conflict", "the team was changed since it was read", "stale_revision");
  }
  const refused = valuesAndAgents(caller, body);
  if (refused) return refused;
  if (nameTaken(shelf, body.name, found.id)) return taken();
  if (sameInput(found, body)) return { status: 200, body: found };
  const next: Team = {
    ...normalised(body),
    id: found.id,
    revision: String(shelf.next++),
    updatedAt: now.toISOString(),
  };
  shelf.items = shelf.items.map((t) => (t.id === found.id ? next : t));
  return { status: 200, body: next };
}

function remove(shelf: Shelf, search: URLSearchParams, found: Team | undefined): Reply {
  if (!found) return problem(404, "Not found");
  const revision = search.get("revision");
  if (revision !== null && revision !== found.revision) {
    return problem(409, "Conflict", "the team was changed since it was read", "stale_revision");
  }
  shelf.items = shelf.items.filter((t) => t.id !== found.id);
  return { status: 204 };
}

/** A preset a test puts on the shelf as it is (the session's own): the input, and optionally `id`, `revision`, `updatedAt`. */
export function addTeam(shelf: Shelf, body: unknown, now: Date): Team | undefined {
  if (!shapeOf(body)) return undefined;
  const given = body as unknown as Record<string, unknown>;
  const revision = typeof given.revision === "string" ? given.revision : String(shelf.next++);
  const n = Number(revision);
  if (Number.isInteger(n) && n >= shelf.next) shelf.next = n + 1;
  const team: Team = {
    ...normalised(body),
    id: typeof given.id === "string" && ID.test(given.id) ? given.id : newId(),
    revision,
    updatedAt: typeof given.updatedAt === "string" ? given.updatedAt : now.toISOString(),
  };
  shelf.items.push(team);
  return team;
}
