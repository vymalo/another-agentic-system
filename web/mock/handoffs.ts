/**
 * The mock's answer to a team's hand-off (ADR 0074 decision 10, amended 2026-12-12): `decideHandoff`. The answer has the type
 * `orchestrator/schema/chat/teams.cstack` gives the procedure, and `server.contract.test.ts` validates it against it.
 *
 * It is a function of the request and of the thread's log, with no I/O of its own (`server.ts` reads the request, appends what
 * this returns and writes the answer). What it checks is what the orchestrator checks, in the same order
 * (`orchestrator/crates/api/src/handoffs.rs`, `orchestrator/crates/app/src/app/handoffs.rs`, `TeamLedger::decide`): the body, the
 * team, whether a hand-off waits, its number, then the answer itself. The ledger is folded from the log as the core folds it,
 * and a message of the person ends a hand-off that waited. **No word of a note is echoed in a refusal.**
 */
import type { components } from "./schema-types";
import type { Reply } from "./user-tools";

type Event = components["schemas"]["Event"];
export type HandoffDecided = components["schemas"]["HandoffDecided"];

/** The most bytes of a hand-off note (ADR 0074 amendment A3). */
export const MAX_NOTE_BYTES = 8 * 1024;
/** The hand-offs one person's message allows when a preset says nothing (decision 8). */
export const DEFAULT_MAX_HANDOFFS = 6;

const problem = (status: number, detail: string, code?: string): Reply => ({
  status,
  type: "application/problem+json",
  body: { title: STATUS_TITLES[status] ?? "Error", status, detail, ...(code ? { code } : {}) },
});

const STATUS_TITLES: Record<number, string> = {
  400: "Bad Request",
  409: "Conflict",
  422: "Unprocessable Entity",
};

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

const NAME = /^[A-Za-z0-9_-]{1,32}$/;

/** The decision a body says and nothing else, or the 400 / 422 that refuses it. */
export type Parsed =
  | {
      decision:
        | { kind: "approve" }
        | { kind: "stop" }
        | { kind: "edit"; note: string }
        | { kind: "redirect"; to: string[] };
    }
  | { refusal: Reply };

/** The body of `decideHandoff`, as `handoffs.rs` reads it: a note only with `edit`, members only with `redirect`. */
export function parseAnswer(body: unknown): Parsed {
  const bad = (detail: string): Parsed => ({ refusal: problem(400, detail, "bad_request") });
  if (!isRecord(body)) return bad("the body is not the answer to a hand-off");
  const { decision, note, to } = body;
  const hasNote = note !== undefined && note !== null;
  const hasTo = to !== undefined && to !== null;
  switch (decision) {
    case "approve":
    case "stop":
      if (hasNote || hasTo) {
        return bad(
          "a note goes with an edit and members with a redirect, and nothing else carries either",
        );
      }
      return { decision: { kind: decision } };
    case "edit":
      if (!hasNote || hasTo || typeof note !== "string") {
        return bad("an edit carries the note");
      }
      return { decision: { kind: "edit", note } };
    case "redirect": {
      if (!hasTo || hasNote) return bad("a redirect carries the members");
      if (!Array.isArray(to) || to.some((n) => typeof n !== "string")) {
        return bad("the body is not the answer to a hand-off");
      }
      return { decision: { kind: "redirect", to: to as string[] } };
    }
    default:
      return bad("the body is not the answer to a hand-off");
  }
}

/** What a log says of the team, as the core's ledger folds it. */
type Ledger = {
  formed: boolean;
  members: Set<string>;
  count: number;
  cap: number;
  proposals: number;
  pending: { n: number; from: string; to: string[] } | null;
};

export function fold(log: readonly Event[]): Ledger {
  const l: Ledger = {
    formed: false,
    members: new Set(),
    count: 0,
    cap: DEFAULT_MAX_HANDOFFS,
    proposals: 0,
    pending: null,
  };
  for (const e of log) {
    const d = e.data as unknown as Record<string, unknown>;
    switch (e.kind) {
      case "team_formed":
        l.formed = true;
        l.members = new Set(
          (Array.isArray(d.members) ? d.members : []).map((m) =>
            String((m as { name: string }).name),
          ),
        );
        break;
      case "team_member_added":
        l.members.add(String((d.member as { name: string }).name));
        break;
      case "team_member_removed":
        l.members.delete(String(d.name));
        if (l.pending?.to.includes(String(d.name))) l.pending = null;
        break;
      case "handoff_proposed": {
        const to = Array.isArray(d.to) ? (d.to as string[]) : [];
        l.proposals += 1;
        l.count += to.length;
        l.pending = {
          n: typeof d.proposal === "number" && d.proposal > 0 ? d.proposal : l.proposals,
          from: String(d.from),
          to,
        };
        break;
      }
      case "handoff_decided": {
        const decision = d.decision as { kind: string; to?: string[] } | undefined;
        if (l.pending && decision?.kind === "redirect" && Array.isArray(decision.to)) {
          l.count = l.count - l.pending.to.length + decision.to.length;
        }
        l.pending = null;
        break;
      }
      case "team_capped":
        l.pending = null;
        break;
      // a person's message ends what waited and starts the count again (decision 4)
      case "user_message":
        l.pending = null;
        l.count = 0;
        break;
      default:
    }
  }
  return l;
}

/** What `decide` gives when the answer is taken: the answer, and the events to append, with who is their actor. */
export type Taken = {
  answer: HandoffDecided;
  events: { kind: "handoff_decided" | "team_capped"; by: "person" | "system"; data: unknown }[];
};

/** The answer to a hand-off numbered `proposal` of a thread whose log is `log`, or the refusal. */
export function decide(
  log: readonly Event[],
  proposal: number,
  parsed: Parsed,
): Taken | { refusal: Reply } {
  if ("refusal" in parsed) return parsed;
  const ledger = fold(log);
  if (!ledger.formed)
    return { refusal: problem(422, "only a team's thread has hand-offs", "not_team_thread") };
  const pending = ledger.pending;
  if (!pending) {
    return {
      refusal: problem(
        409,
        "no hand-off waits for an answer: it was answered, it expired, or you wrote to the team",
        "no_pending_handoff",
      ),
    };
  }
  if (proposal !== pending.n) {
    return {
      refusal: problem(
        409,
        "that is not the hand-off that waits: read the thread again",
        "stale_handoff",
      ),
    };
  }
  const { decision } = parsed;
  let to = pending.to;
  let capped = false;
  const events: Taken["events"] = [{ kind: "handoff_decided", by: "person", data: { decision } }];
  if (decision.kind === "edit") {
    if (decision.note.trim() === "")
      return { refusal: problem(400, "an edited note has words in it") };
    const bytes = new TextEncoder().encode(decision.note).length;
    if (bytes > MAX_NOTE_BYTES) {
      return {
        refusal: problem(
          400,
          `an edited note is ${bytes} bytes, over the 8 KiB it may have; put the rest in a file`,
        ),
      };
    }
  } else if (decision.kind === "redirect") {
    const distinct = new Set(decision.to);
    const ok =
      decision.to.length > 0 &&
      distinct.size === decision.to.length &&
      decision.to.every((n) => NAME.test(n) && n !== pending.from && ledger.members.has(n));
    if (!ok) {
      return {
        refusal: problem(
          422,
          "a redirect names members of the team, each once, and not the member that handed off",
          "bad_redirect",
        ),
      };
    }
    to = decision.to;
    // the cap: the redirect replaces what the proposal counted
    const next = ledger.count - pending.to.length + decision.to.length;
    if (next > ledger.cap) {
      capped = true;
      events.push({ kind: "team_capped", by: "system", data: { refused: decision.to } });
    }
  } else if (decision.kind === "stop") {
    to = [];
  }
  return {
    answer: { proposal, decision: decision.kind, to: capped ? [] : to, capped },
    events,
  };
}
