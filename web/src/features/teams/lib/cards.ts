import type { ApiActor } from "@/lib/api/types";

/*
 * The two cards of a team thread (ADR 0074, docs/api/agui/outbound/frames-teams.md), read from what the stream
 * carries:
 *
 * - `vymalo.handoff`, one card for the hand-off numbered `n` (`handoff-<n>`), said again at every change of its state;
 * - `vymalo.checkpoint`, one card for the checkpoint numbered `n` (`checkpoint-<n>`), likewise.
 *
 * Every reader is strict and total: a word it does not know is a bad shape (`null`, nothing drawn), a member it does not
 * know is ignored. **Everything a member wrote (`from`, `to`, `member`, `note`, `reason`) is untrusted text**, drawn as text
 * and never as markup, a link or something to run; the buttons are the web's own.
 */

export const ACTIVITY_HANDOFF = "vymalo.handoff";
export const ACTIVITY_CHECKPOINT = "vymalo.checkpoint";
export const ACTIVITY_TEAM = "vymalo.team";

/** The states a hand-off card says; `pending` is the only one that waits. */
export const HANDOFF_STATES = [
  "pending",
  "approved",
  "edited",
  "redirected",
  "stopped",
  "auto",
  "expired",
  "superseded",
] as const;
export type HandoffState = (typeof HANDOFF_STATES)[number];

export const CHECKPOINT_STATES = ["pending", "continued", "superseded"] as const;
export type CheckpointState = (typeof CHECKPOINT_STATES)[number];

/** The most members, names and bytes a card holds: a bad producer cannot make a card of any size. */
const MAX_NAMES = 8;
const MAX_NAME = 64;
const MAX_TEXT = 16 * 1024;

export type HandoffCard = {
  proposal: number;
  /** A member's name (the member's text). */
  from: string;
  to: string[];
  note?: string;
  state: HandoffState;
  /** Seconds after `proposedAt` at which the timers decide. */
  autoAfter?: number;
  expiresAfter?: number;
  /** When the card said this state (RFC 3339). */
  at?: string;
  /** When the hand-off was proposed: the `at` of its first card, which the countdown counts from. */
  proposedAt?: string;
  actor?: ApiActor;
};

export type CheckpointCard = {
  checkpoint: number;
  member: string;
  reason: string;
  state: CheckpointState;
  at?: string;
  actor?: ApiActor;
};

/** One member of the team's list (`vymalo.team`): the name, its agent and the preset's `role` (untrusted text). */
export type TeamMember = { name: string; agent: string; role: string };

/** `vymalo.team`, the thread's latest list of members (docs/api/team-frame-v1.md). */
export type TeamCard = { lead?: string; members: TeamMember[]; at?: string };

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);
const str = (v: unknown): string | undefined => (typeof v === "string" ? v : undefined);
const count = (v: unknown): number | undefined =>
  typeof v === "number" && Number.isSafeInteger(v) && v >= 1 ? v : undefined;
const seconds = (v: unknown): number | undefined =>
  typeof v === "number" && Number.isSafeInteger(v) && v >= 1 && v <= 31_536_000 ? v : undefined;
const when = (v: unknown): string | undefined => {
  const at = str(v);
  return at && /^\d{4}-\d{2}-\d{2}T/.test(at) && !Number.isNaN(Date.parse(at)) ? at : undefined;
};
const name = (v: unknown): string | undefined => {
  const s = str(v);
  return s && s.length <= MAX_NAME ? s : undefined;
};
const actorOf = (v: unknown): ApiActor | undefined => {
  if (!isRecord(v)) return undefined;
  const n = str(v.name);
  const type = str(v.type);
  if (!n || (type !== "user" && type !== "agent" && type !== "system")) return undefined;
  const revision = str(v.revision);
  return { type, name: n, ...(revision ? { revision } : {}) };
};

/** `vymalo.handoff`; a payload with no number, no member, no receivers or no known state is nothing. */
export function parseHandoff(v: unknown): HandoffCard | null {
  if (!isRecord(v)) return null;
  const proposal = count(v.proposal);
  const from = name(v.from);
  const state = HANDOFF_STATES.find((s) => s === v.state);
  if (proposal === undefined || from === undefined || state === undefined) return null;
  if (!Array.isArray(v.to) || v.to.length > MAX_NAMES) return null;
  const to = v.to.map(name);
  if (to.length === 0 || to.some((n) => n === undefined)) return null;
  const note = str(v.note);
  const autoAfter = seconds(v.autoAfter);
  const expiresAfter = seconds(v.expiresAfter);
  const at = when(v.at);
  const actor = actorOf(v.actor);
  return {
    proposal,
    from,
    to: to as string[],
    ...(note !== undefined && note.length <= MAX_TEXT ? { note } : {}),
    state,
    ...(autoAfter !== undefined ? { autoAfter } : {}),
    ...(expiresAfter !== undefined ? { expiresAfter } : {}),
    ...(at ? { at } : {}),
    ...(actor ? { actor } : {}),
  };
}

/** `vymalo.checkpoint`; a payload with no number, no member or no known state is nothing. */
export function parseCheckpoint(v: unknown): CheckpointCard | null {
  if (!isRecord(v)) return null;
  const checkpoint = count(v.checkpoint);
  const member = name(v.member);
  const state = CHECKPOINT_STATES.find((s) => s === v.state);
  if (checkpoint === undefined || member === undefined || state === undefined) return null;
  const reason = str(v.reason) ?? "";
  const at = when(v.at);
  const actor = actorOf(v.actor);
  return {
    checkpoint,
    member,
    reason: reason.length <= MAX_TEXT ? reason : "",
    state,
    ...(at ? { at } : {}),
    ...(actor ? { actor } : {}),
  };
}

/** The longest `role` kept: the orchestrator bounds it to 280 characters. */
const MAX_ROLE = 280;

/** `vymalo.team`; a payload with no member list, or a member with no name or agent, is nothing. */
export function parseTeam(v: unknown): TeamCard | null {
  if (!isRecord(v) || !Array.isArray(v.members) || v.members.length > 64) return null;
  const members: TeamMember[] = [];
  for (const m of v.members) {
    if (!isRecord(m)) return null;
    const n = name(m.name);
    const agent = name(m.agent);
    if (n === undefined || agent === undefined) return null;
    const role = str(m.role) ?? "";
    members.push({ name: n, agent, role: role.length <= MAX_ROLE ? role : "" });
  }
  const lead = name(v.lead);
  const at = when(v.at);
  return { ...(lead ? { lead } : {}), members, ...(at ? { at } : {}) };
}

/**
 * The card as the stream says it now. A hand-off's later cards say when they were written, not when it was proposed, so the
 * countdown's start is kept from the first card the stream said of it.
 */
export function newestHandoff(older: HandoffCard | undefined, card: HandoffCard): HandoffCard {
  const proposedAt = older?.proposedAt ?? older?.at ?? card.at;
  return { ...card, ...(proposedAt ? { proposedAt } : {}) };
}

/** The words of a hand-off's end. The card never says what the note said, only how it ended. */
export function handoffOutcome(card: HandoffCard): string {
  const to = card.to.map((n) => `@${n}`).join(", ");
  switch (card.state) {
    case "pending":
      return `@${card.from} hands off to ${to}`;
    case "approved":
      return `You approved the hand-off to ${to}`;
    case "edited":
      return `You edited the note and sent the hand-off to ${to}`;
    case "redirected":
      return `You sent the hand-off to ${to} instead`;
    case "stopped":
      return "You stopped the hand-off. The floor is yours";
    case "auto":
      return `The hand-off to ${to} went on by itself`;
    case "expired":
      return "The hand-off expired with no answer. The floor is yours";
    case "superseded":
      return "Your message ended this hand-off";
  }
}

export function checkpointOutcome(card: CheckpointCard): string {
  switch (card.state) {
    case "pending":
      return `@${card.member} asked for a checkpoint`;
    case "continued":
      return "You continued. The floor is yours";
    case "superseded":
      return "Something later ended this checkpoint";
  }
}

/**
 * Whole seconds left on a timer of `afterSeconds` that started at `startedAt`, at `now` (milliseconds); never negative.
 * Undefined for a timer the card does not have or a start the card does not say. A browser clock that is wrong makes the
 * words wrong, never the decision: the orchestrator's timer decides, and the card changes when the stream says it did.
 */
export function secondsLeft(
  startedAt: string | undefined,
  afterSeconds: number | undefined,
  now: number,
): number | undefined {
  if (afterSeconds === undefined || startedAt === undefined) return undefined;
  const start = Date.parse(startedAt);
  if (Number.isNaN(start)) return undefined;
  return Math.max(0, Math.ceil(afterSeconds - (now - start) / 1000));
}

/** "29 min 40 s", "45 s", "2 h 5 min": a countdown in words that fit a line. */
export function clock(total: number): string {
  const s = Math.max(0, Math.floor(total));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const r = s % 60;
  if (h > 0) return m > 0 ? `${h} h ${m} min` : `${h} h`;
  if (m > 0) return r > 0 && m < 10 ? `${m} min ${r} s` : `${m} min`;
  return `${r} s`;
}

/** What a refusal of an answer says, in words. A refusal never quotes the note, and neither do these. */
export function answerFailure(
  status: number,
  code: string | undefined,
  detail?: string,
): {
  message: string;
  settled: boolean;
} {
  if (code === "no_pending_handoff" || code === "no_pending_checkpoint") {
    return {
      message: "It was already answered, it expired, or your message ended it.",
      settled: true,
    };
  }
  if (code === "stale_handoff" || code === "stale_checkpoint") {
    return { message: "Something answered this first. The thread is read again.", settled: true };
  }
  if (code === "bad_redirect") {
    return {
      message: "Redirect to members of the team, each once, and not the member that handed off.",
      settled: false,
    };
  }
  if (status === 401)
    return { message: "You are signed out. Sign in again, then try again.", settled: false };
  if (status === 404) return { message: "This thread is not yours to answer in.", settled: false };
  return { message: detail ?? "The answer was not sent. Try again in a moment.", settled: false };
}
