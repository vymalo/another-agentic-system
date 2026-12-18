import { limitWords } from "@/features/keys/lib/keys";
import type { ApiCreateSchedule, ApiSchedule } from "@/lib/api/types";

/*
 * A person's schedules (issue #414, docs/api/schedules-v1.md) as questions a screen asks, and the words it says them in.
 * Nothing here is a check: the orchestrator judges every request. The form's own checks only spare a round trip for
 * what is plain (an empty prompt, a cron that is not five fields, a time that is not a time); the server's refusals
 * (a 422 with a `code` and the `at` of the field) are put beside their field, in the words below.
 */

/** The fields of the form a refusal can be about: the `at` of the problem, as the form names them. */
export type Field = "agent" | "prompt" | "cron" | "zone" | "at";

/** What the person typed. `at` is the value of a `datetime-local` input: a local time with no zone. */
export type ScheduleFields = {
  agent: string;
  prompt: string;
  kind: "cron" | "at";
  cron: string;
  zone: string;
  at: string;
};

export const EMPTY_FIELDS: ScheduleFields = {
  agent: "",
  prompt: "",
  kind: "cron",
  cron: "",
  zone: "UTC",
  at: "",
};

/** The most a cron expression may be (`MAX_CRON_CHARS`). */
export const MAX_CRON_CHARS = 200;

/** The `at` of a refusal (the request member it is about) and the form's field. */
const FIELD_OF: Readonly<Record<string, Field>> = {
  agent: "agent",
  prompt: "prompt",
  "timetable.cron": "cron",
  "timetable.zone": "zone",
  "timetable.at": "at",
};

export type FieldError = { field: Field; message: string };

/** The first thing wrong with the fields that the form can see without asking the server, or null. */
export function validate(fields: ScheduleFields, now: Date = new Date()): FieldError | null {
  if (fields.agent.trim() === "") return { field: "agent", message: "Choose an agent." };
  if (fields.prompt.trim() === "") {
    return { field: "prompt", message: "Write what to send. The prompt cannot be empty." };
  }
  if (fields.kind === "cron") {
    const expr = fields.cron.trim();
    if (expr === "") {
      return { field: "cron", message: "Write a cron expression, such as 0 9 * * mon." };
    }
    if (expr.length > MAX_CRON_CHARS) {
      return {
        field: "cron",
        message: `A cron expression has at most ${MAX_CRON_CHARS} characters.`,
      };
    }
    if (expr.split(/\s+/).length !== 5) {
      return {
        field: "cron",
        message: "A cron expression has five fields: minute hour day-of-month month day-of-week.",
      };
    }
    return null;
  }
  const at = instantOf(fields.at);
  if (at === null) return { field: "at", message: "Choose the date and time to send it." };
  if (at.getTime() <= now.getTime()) {
    return { field: "at", message: "That time is in the past. Choose a time in the future." };
  }
  return null;
}

/** A `datetime-local` value (`2026-12-25T09:30`, read in the browser's zone) as an instant; null when it is none. */
export function instantOf(local: string): Date | null {
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2})?$/.test(local)) return null;
  const at = new Date(local);
  return Number.isNaN(at.getTime()) ? null : at;
}

/** The request for the fields. Call it only when `validate` found nothing. */
export function buildCreate(fields: ScheduleFields): ApiCreateSchedule {
  const base = { agent: fields.agent.trim(), prompt: fields.prompt };
  if (fields.kind === "cron") {
    const zone = fields.zone.trim();
    return {
      ...base,
      timetable: {
        kind: "cron",
        cron: fields.cron.trim().split(/\s+/).join(" "),
        ...(zone === "" ? {} : { zone }),
      },
    };
  }
  const at = instantOf(fields.at);
  return { ...base, timetable: { kind: "at", at: (at ?? new Date(0)).toISOString() } };
}

/** What a failed call says: the words, the form field it is about (when it names one) and whether the list is stale. */
export type Failure = { message: string; field?: Field; reread: boolean };

type Problem = { status: number; code?: string; detail?: string; at?: string };

const CODE_WORDS: Readonly<Record<string, string>> = {
  empty_prompt: "The prompt is empty. Write what to send.",
  prompt_too_long: "The prompt is longer than a message may be. Shorten it.",
  unknown_agent: "You cannot send to that agent, or it is not listed. Choose another.",
  bad_cron:
    "That is not a cron expression. It has five fields: minute hour day-of-month month day-of-week.",
  never_fires: "That cron expression never fires: no day in the next eight years matches it.",
  bad_zone: "That time zone is not known. Use UTC or an IANA zone such as Europe/Paris.",
  at_in_past: "That time is not in the future. Choose a later time.",
};

/** A refusal in words: from its status and `code`, never from a message the web guessed. */
export function failureOf(problem: Problem, context: { limit: number }): Failure {
  const { status, code, detail, at } = problem;
  if (status === 422 && code) {
    const field = at ? FIELD_OF[at] : undefined;
    const message = CODE_WORDS[code] ?? detail ?? "The server refused this schedule.";
    return { message, reread: false, ...(field ? { field } : {}) };
  }
  if (status === 409 && code === "too_many_schedules") {
    return {
      message: `You already have ${context.limit} schedules, the most one person can have. Delete one to add another.`,
      reread: true,
    };
  }
  if (status === 403) {
    return {
      message: "Your roles do not let you send to that agent, so you cannot schedule it.",
      reread: false,
      field: "agent",
    };
  }
  if (status === 404) {
    return { message: "That schedule no longer exists.", reread: true };
  }
  if (status === 401) {
    return { message: "You are signed out. Sign in again, then try again.", reread: false };
  }
  return {
    message: detail ?? "The schedule could not be saved just now. Try again in a moment.",
    reread: false,
  };
}

const TIME = new Intl.DateTimeFormat("en-GB", {
  dateStyle: "medium",
  timeStyle: "short",
  timeZone: "UTC",
});

/** An RFC 3339 instant in words, in UTC (so a screenshot and a reader on another continent agree). */
export function when(instant: string): string {
  const at = new Date(instant);
  return Number.isNaN(at.getTime()) ? instant : `${TIME.format(at)} UTC`;
}

/** The timetable in one line: `0 9 * * mon (Europe/Paris)` or `Once, 25 Dec 2026, 09:30 UTC`. */
export function timetableLine(s: ApiSchedule): string {
  const t = s.timetable;
  if (t.kind === "at") return `Once, ${t.at ? when(t.at) : "at an unknown time"}`;
  return `${t.cron ?? ""} (${t.zone ?? "UTC"})`;
}

/** Whether the schedule has nothing left to fire: an `at` that has fired has no `nextDue`. A stopped one is not spent. */
export const isSpent = (s: ApiSchedule): boolean => s.state === "active" && s.nextDue === undefined;

const STOPPED_REASONS: Readonly<Record<string, string>> = {
  key_gone: "the API key that made it was revoked.",
  key_expired: "the API key that made it expired.",
  permission_lost: "it no longer has the right to send to this agent.",
  person_erased: "the account was erased.",
  missed: "its one time passed and it could not send, so it never ran.",
};

const stoppedReason = (s: ApiSchedule): string =>
  STOPPED_REASONS[s.stoppedReason ?? ""] ?? "it no longer has the right to fire.";

/** Why a stopped schedule stopped, in words; `null` for one that is active. */
export const stoppedWords = (s: ApiSchedule): string | null =>
  s.state === "stopped" ? `Stopped: ${stoppedReason(s)}` : null;

/**
 * What a schedule says beside its timetable when something is not as the person set it (docs/api/schedules-v1/stopping.md):
 * `stopped` (it never fires again), `held` (it waits: `pausedByBlock`, `blocked`, `roles_stale`)
 * or `skipped` (the last firing was lost for a reason of the moment and the next time is armed). The `word` is always
 * said, so the state never rests on a color.
 */
export type Notice = {
  tone: "stopped" | "held" | "skipped";
  word: "Stopped" | "Held" | "Skipped";
  /** What happened. */
  reason: string;
  /** What the person can do. */
  advice: string;
  /** When it happened (`stoppedAt`, or `lastRefusalAt`), if the API said. */
  at?: string;
};

const SKIPPED_REASONS: Readonly<Record<string, string>> = {
  allowance: "the last time was lost: your allowance was spent.",
  agent_unavailable: "the last time was lost: the agent could not be reached.",
  other: "the last time was lost: the server could not send it.",
};

const SKIPPED_ADVICE: Readonly<Record<string, string>> = {
  allowance:
    "Nothing to do: it tries again at the next time. Check your usage if it keeps happening.",
  agent_unavailable: "Nothing to do: it tries again at the next time.",
  other: "Nothing to do: it tries again at the next time.",
};

/** A refusal that is newer than the last firing; an older one was answered by a firing that went well. */
const isCurrent = (s: ApiSchedule): boolean =>
  Boolean(s.lastRefusal) &&
  (!s.lastFired || !s.lastRefusalAt || Date.parse(s.lastRefusalAt) >= Date.parse(s.lastFired));

/** The notice of a schedule, or `null` when there is nothing to say. A stopped schedule says why; a held one, what to do. */
export function noticeOf(s: ApiSchedule, followHours?: number): Notice | null {
  if (s.state === "stopped") {
    return {
      tone: "stopped",
      word: "Stopped",
      reason: `${stoppedReason(s).replace(/^./, (c) => c.toUpperCase())}`,
      advice:
        s.stoppedReason === "person_erased"
          ? "It will never send again."
          : s.stoppedReason === "missed"
            ? "It did not send. Delete it, and make a new schedule if you still want one."
            : "It will never send again. Delete it, and make a new schedule if you still want one.",
      ...(s.stoppedAt ? { at: s.stoppedAt } : {}),
    };
  }
  if (s.pausedByBlock) {
    return {
      tone: "held",
      word: "Held",
      reason: "Your account is paused, so it sends nothing for now.",
      advice:
        "A time that comes due during the pause is not sent late. It sends again at its next time after the pause is lifted. Ask an administrator when that will be.",
    };
  }
  if (!isCurrent(s)) return null;
  const at = s.lastRefusalAt ? { at: s.lastRefusalAt } : {};
  if (s.lastRefusal === "blocked") {
    return {
      tone: "held",
      word: "Held",
      reason: "Your account was paused, so it did not send when it was due.",
      advice: "That time is not sent late. It sends again at its next time.",
      ...at,
    };
  }
  if (s.lastRefusal === "roles_stale") {
    // the limit is `auth.followRoles.maxAgeHours`, as `listMyApiKeys` serves it; with none known, no number is made up
    const unseen =
      followHours === undefined
        ? "has not seen you signed in lately"
        : `has not seen you signed in for ${limitWords(followHours)}`;
    return {
      tone: "held",
      word: "Held",
      reason:
        s.credential.kind === "api_key"
          ? `This app ${unseen}, and the key that made it follows your roles.`
          : `This app ${unseen}, so your roles are not known.`,
      advice: "Sign in again, or open any page. It then sends once, late.",
      ...at,
    };
  }
  const reason = SKIPPED_REASONS[s.lastRefusal ?? ""];
  if (!reason) return null;
  return {
    tone: "skipped",
    word: "Skipped",
    reason: reason.replace(/^./, (c) => c.toUpperCase()),
    advice: SKIPPED_ADVICE[s.lastRefusal ?? ""] ?? "",
    ...at,
  };
}

/** The path of the schedule's thread, once it has one (the first firing makes it). */
export const threadPath = (s: ApiSchedule): string | null =>
  s.threadId ? `/threads/${encodeURIComponent(s.threadId)}` : null;

/** The schedules of one agent, or all of them. */
export const forAgent = (items: readonly ApiSchedule[], agent: string): ApiSchedule[] =>
  agent === "" ? [...items] : items.filter((s) => s.agent === agent);
