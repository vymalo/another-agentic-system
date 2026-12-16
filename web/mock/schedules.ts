/**
 * The mock's schedules (issue #414, docs/api/schedules-v1.md): `listSchedules`, `createSchedule`, `getSchedule` and
 * `deleteSchedule`. It is a function of one session's shelf and the request, with no I/O of its own (`server.ts` reads the
 * body and writes the answer), and it judges what the orchestrator judges, with the same `code` and the same `at` of the
 * refusal: `unknown_agent`, `empty_prompt`, `prompt_too_long`, `bad_cron`, `never_fires`, `bad_zone`, `at_in_past` (422)
 * and `too_many_schedules` (409). A schedule is its owner's alone: another session's is a 404.
 *
 * What it does not do is run a clock: nothing fires by itself. A test makes a firing with `fireSchedule`, which only
 * moves the record (`lastFired`, `nextDue`, and the thread the first firing makes). `nextDue` of a cron is worked out
 * with the zone's offset at the moment of the request, which is right except across a clock change.
 */
import { randomInt } from "node:crypto";
import type { components } from "./schema-types";

export type Schedule = components["schemas"]["Schedule"];
type Timetable = Schedule["timetable"];

/** The most schedules a person holds (`MAX_SCHEDULES`). */
export const MAX_SCHEDULES = 50;
/** The most a prompt may be (the mock's stand-in for "longer than a message may be"). */
export const MAX_PROMPT_CHARS = 16_000;
export const MAX_CRON_CHARS = 200;

/** One session's schedules, in the order they were made. */
export type Shelf = { items: Schedule[]; enabled: boolean };
export const newShelf = (): Shelf => ({ items: [], enabled: true });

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

const refuse = (code: string, at: string, detail: string): Reply =>
  problem(422, "Unprocessable Entity", detail, code, at);

const ALPHABET = "abcdefghijklmnopqrstuvwxyz0123456789";
const newId = (): string =>
  `s-${Array.from({ length: 12 }, () => ALPHABET[randomInt(ALPHABET.length)]).join("")}`;

// ---- the cron ---------------------------------------------------------------------------------

type Spec = { name: string; lo: number; hi: number; names: string[]; from: number };
const SPECS: Spec[] = [
  { name: "minute", lo: 0, hi: 59, names: [], from: 0 },
  { name: "hour", lo: 0, hi: 23, names: [], from: 0 },
  { name: "day-of-month", lo: 1, hi: 31, names: [], from: 1 },
  {
    name: "month",
    lo: 1,
    hi: 12,
    names: ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"],
    from: 1,
  },
  {
    name: "day-of-week",
    lo: 0,
    hi: 7,
    names: ["sun", "mon", "tue", "wed", "thu", "fri", "sat"],
    from: 0,
  },
];

/** A field into the values it matches, or null when it is not valid. Sunday is 0 or 7. */
function field(text: string, spec: Spec): Set<number> | null {
  const out = new Set<number>();
  const number = (t: string): number | null => {
    const named = spec.names.indexOf(t.toLowerCase());
    if (named >= 0) return named + spec.from;
    return /^\d{1,2}$/.test(t) ? Number(t) : null;
  };
  for (const part of text.split(",")) {
    const [range, step, extra] = part.split("/");
    if (range === undefined || range === "" || extra !== undefined) return null;
    const by = step === undefined ? 1 : /^\d{1,2}$/.test(step) ? Number(step) : 0;
    if (by < 1) return null;
    let lo = spec.lo;
    let hi = spec.hi;
    if (range !== "*") {
      const [a, b, more] = range.split("-");
      if (more !== undefined || a === undefined) return null;
      const from = number(a);
      const to = b === undefined ? (step === undefined ? from : spec.hi) : number(b);
      if (from === null || to === null || from < spec.lo || to > spec.hi || from > to) return null;
      lo = from;
      hi = to;
    }
    for (let v = lo; v <= hi; v += by) out.add(spec.name === "day-of-week" && v === 7 ? 0 : v);
  }
  return out;
}

type Cron = { sets: Set<number>[]; domRestricted: boolean; dowRestricted: boolean };

/** The expression as sets, or the first thing wrong with it. */
export function parseCron(expr: string): Cron | "fields" | "field" | "long" {
  if (expr.length > MAX_CRON_CHARS) return "long";
  const parts = expr.trim().split(/\s+/);
  if (parts.length !== 5) return "fields";
  const sets: Set<number>[] = [];
  for (const [i, part] of parts.entries()) {
    const set = field(part, SPECS[i] as Spec);
    if (set === null) return "field";
    sets.push(set);
  }
  return {
    sets,
    domRestricted: parts[2] !== "*",
    dowRestricted: parts[4] !== "*",
  };
}

const zoneKnown = (zone: string): boolean => {
  try {
    new Intl.DateTimeFormat("en-US", { timeZone: zone });
    return zone.toUpperCase() === "UTC" || zone.includes("/") || zone === "GMT";
  } catch {
    return false;
  }
};

/** The zone's offset from UTC at `at`, in minutes. */
function offsetMinutes(zone: string, at: Date): number {
  const parts = new Intl.DateTimeFormat("en-US", {
    timeZone: zone,
    hourCycle: "h23",
    year: "numeric",
    month: "numeric",
    day: "numeric",
    hour: "numeric",
    minute: "numeric",
    second: "numeric",
  }).formatToParts(at);
  const n = (t: string) => Number(parts.find((p) => p.type === t)?.value);
  const local = Date.UTC(n("year"), n("month") - 1, n("day"), n("hour"), n("minute"), n("second"));
  return Math.round((local - Math.floor(at.getTime() / 1000) * 1000) / 60_000);
}

/** The day matches (both day fields restricted: either one does). */
function dayMatches(c: Cron, local: Date): boolean {
  if (!(c.sets[3] as Set<number>).has(local.getUTCMonth() + 1)) return false;
  const dom = (c.sets[2] as Set<number>).has(local.getUTCDate());
  const dow = (c.sets[4] as Set<number>).has(local.getUTCDay());
  if (c.domRestricted && c.dowRestricted) return dom || dow;
  return dom && dow;
}

/** The next instant after `after` the expression matches in `zone`, or null in the next eight years. */
export function nextFire(c: Cron, zone: string, after: Date): Date | null {
  const offset = offsetMinutes(zone, after) * 60_000;
  const start = after.getTime() + offset;
  const day0 = Math.floor(start / 86_400_000);
  for (let d = 0; d < 366 * 8; d++) {
    const midnight = (day0 + d) * 86_400_000;
    if (!dayMatches(c, new Date(midnight))) continue;
    for (const h of [...(c.sets[1] as Set<number>)].sort((a, b) => a - b)) {
      for (const m of [...(c.sets[0] as Set<number>)].sort((a, b) => a - b)) {
        const local = midnight + (h * 60 + m) * 60_000;
        if (local > start) return new Date(local - offset);
      }
    }
  }
  return null;
}

// ---- the routes -------------------------------------------------------------------------------

export type Caller = {
  /** The ids of the agents the person may send to (`agent.invoke`, and listed). */
  agents: readonly string[];
  /** `thread.write`. */
  canWrite: boolean;
};

export type Request = {
  method: string;
  /** The path after `/api/schedules`: `""` or `/s-abc...`. */
  rest: string;
  search: URLSearchParams;
  /** The JSON body, or `undefined` when it is none or is not JSON. */
  body: unknown;
};

const isRec = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

export function handleSchedules(
  shelf: Shelf,
  caller: Caller,
  request: Request,
  now: Date,
): Reply | undefined {
  const { method, rest } = request;
  if (!shelf.enabled)
    return problem(404, "Not found", "schedules are not enabled in this deployment");
  if (rest === "") {
    if (method === "GET") return list(shelf, request.search);
    if (method === "POST") return create(shelf, caller, request.body, now);
    return undefined;
  }
  const id = /^\/(s-[a-z0-9]{12})$/.exec(rest)?.[1];
  if (id === undefined) return undefined;
  const found = shelf.items.find((s) => s.id === id);
  if (method === "GET") return found ? { status: 200, body: found } : problem(404, "Not found");
  if (method === "DELETE") {
    if (!found) return problem(404, "Not found");
    shelf.items = shelf.items.filter((s) => s.id !== id);
    return { status: 204 };
  }
  return undefined;
}

function list(shelf: Shelf, search: URLSearchParams): Reply {
  const agent = search.get("agent");
  const items = [...shelf.items]
    .filter((s) => agent === null || agent === "" || s.agent === agent)
    .sort((a, b) => (a.id < b.id ? -1 : 1));
  return { status: 200, body: { limit: MAX_SCHEDULES, held: shelf.items.length, items } };
}

function create(shelf: Shelf, caller: Caller, body: unknown, now: Date): Reply {
  if (
    !isRec(body) ||
    typeof body.agent !== "string" ||
    typeof body.prompt !== "string" ||
    !isRec(body.timetable)
  ) {
    return problem(400, "Bad Request", "the body is the JSON of a schedule");
  }
  if (!caller.canWrite) {
    return problem(403, "Forbidden", "your roles do not grant thread.write", "forbidden");
  }
  const { agent, prompt } = body;
  if (!caller.agents.includes(agent)) {
    return refuse("unknown_agent", "agent", "unknown agent");
  }
  if (prompt.trim() === "") return refuse("empty_prompt", "prompt", "the prompt is empty");
  if (prompt.length > MAX_PROMPT_CHARS) {
    return refuse("prompt_too_long", "prompt", "the prompt is longer than a message may be");
  }
  const t = body.timetable;
  let timetable: Timetable;
  let nextDue: string | undefined;
  if (t.kind === "cron" && typeof t.cron === "string") {
    const zone = typeof t.zone === "string" && t.zone !== "" ? t.zone : "UTC";
    const cron = parseCron(t.cron);
    if (cron === "fields") {
      return refuse(
        "bad_cron",
        "timetable.cron",
        "a cron expression has five fields: minute hour day-of-month month day-of-week",
      );
    }
    if (cron === "field") {
      return refuse("bad_cron", "timetable.cron", "a field of the cron expression is not valid");
    }
    if (cron === "long") {
      return refuse(
        "bad_cron",
        "timetable.cron",
        `a cron expression has at most ${MAX_CRON_CHARS} characters`,
      );
    }
    if (!zoneKnown(zone)) return refuse("bad_zone", "timetable.zone", "unknown time zone");
    const next = nextFire(cron, zone, now);
    if (next === null)
      return refuse("never_fires", "timetable.cron", "the cron expression never fires");
    timetable = { kind: "cron", cron: t.cron.trim().split(/\s+/).join(" "), zone };
    nextDue = next.toISOString();
  } else if (t.kind === "at" && typeof t.at === "string") {
    const at = new Date(t.at);
    if (Number.isNaN(at.getTime()) || at.getTime() <= now.getTime()) {
      return refuse("at_in_past", "timetable.at", "the time is not in the future");
    }
    timetable = { kind: "at", at: at.toISOString() };
    nextDue = at.toISOString();
  } else {
    return problem(
      400,
      "Bad Request",
      "a timetable is `cron` with `cron` and `zone`, or `at` with `at`",
    );
  }
  if (shelf.items.length >= MAX_SCHEDULES) {
    return problem(
      409,
      "Conflict",
      `you hold ${MAX_SCHEDULES} schedules, the most one person can`,
      "too_many_schedules",
    );
  }
  const schedule: Schedule = {
    id: newId(),
    source: "orchestrator",
    agent,
    prompt,
    timetable,
    createdAt: now.toISOString(),
    credential: { kind: "person" },
    state: "active",
    ...(nextDue ? { nextDue } : {}),
  };
  shelf.items.push(schedule);
  return { status: 201, body: schedule };
}

/**
 * A firing, for a test: the schedule moves on (`lastFired`; the next time of a cron, none for an `at`) and holds the
 * thread of its firings from the first one. Returns the schedule, or `undefined` when there is none of that id.
 */
export function fireSchedule(
  shelf: Shelf,
  id: string,
  threadId: string,
  now: Date,
): Schedule | undefined {
  const s = shelf.items.find((x) => x.id === id);
  if (!s) return undefined;
  s.lastFired = now.toISOString();
  s.threadId = s.threadId ?? threadId;
  if (s.timetable.kind === "cron" && s.timetable.cron) {
    const cron = parseCron(s.timetable.cron);
    const next = typeof cron === "string" ? null : nextFire(cron, s.timetable.zone ?? "UTC", now);
    if (next) s.nextDue = next.toISOString();
    else delete s.nextDue;
  } else delete s.nextDue;
  return s;
}

/** A schedule a test puts on the shelf as it is (the session's own). */
export function addSchedule(shelf: Shelf, body: unknown, now: Date): Schedule | undefined {
  if (
    !isRec(body) ||
    typeof body.agent !== "string" ||
    typeof body.prompt !== "string" ||
    !isRec(body.timetable)
  )
    return undefined;
  const s: Schedule = {
    id: typeof body.id === "string" ? body.id : newId(),
    source: "orchestrator",
    agent: body.agent,
    prompt: body.prompt,
    timetable: body.timetable as Timetable,
    createdAt: typeof body.createdAt === "string" ? body.createdAt : now.toISOString(),
    credential:
      isRec(body.credential) && typeof body.credential.kind === "string"
        ? (body.credential as Schedule["credential"])
        : { kind: "person" },
    state: body.state === "stopped" ? "stopped" : "active",
    ...(typeof body.stoppedReason === "string" ? { stoppedReason: body.stoppedReason } : {}),
    ...(typeof body.stoppedAt === "string" ? { stoppedAt: body.stoppedAt } : {}),
    ...(typeof body.lastRefusal === "string" ? { lastRefusal: body.lastRefusal } : {}),
    ...(typeof body.lastRefusalAt === "string" ? { lastRefusalAt: body.lastRefusalAt } : {}),
    ...(body.pausedByBlock === true ? { pausedByBlock: true } : {}),
    ...(typeof body.nextDue === "string" ? { nextDue: body.nextDue } : {}),
    ...(typeof body.lastFired === "string" ? { lastFired: body.lastFired } : {}),
    ...(typeof body.threadId === "string" ? { threadId: body.threadId } : {}),
  };
  shelf.items.push(s);
  return s;
}
