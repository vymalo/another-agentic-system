/**
 * The mock's answer to a team's checkpoint (ADR 0074 decision 11, amended 2026-12-13): `decideCheckpoint`. The answer has the type
 * `orchestrator/schema/chat/teams.cstack` gives the procedure, and `server.contract.test.ts` validates it against it.
 *
 * It is a function of the request and of the thread's log, with no I/O of its own (`server.ts` reads the request, appends what this
 * returns and writes the answer). What it checks is what the orchestrator checks, in the same order
 * (`orchestrator/crates/api/src/checkpoints.rs`, `orchestrator/crates/app/src/app/checkpoints.rs`, `TeamLedger::decide_checkpoint`):
 * the body, the team, whether a checkpoint waits, then its number. The ledger is folded from the log as the core folds it: a
 * hand-off, a later checkpoint and a message of the person each end the checkpoint that waited. **No word of a reason is echoed in
 * a refusal.**
 */
import type { components } from "./schema-types";
import type { Reply } from "./user-tools";

type Event = components["schemas"]["Event"];
export type CheckpointDecided = components["schemas"]["CheckpointDecided"];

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

/** The body of `decideCheckpoint`, as `checkpoints.rs` reads it: `{decision: "continue"}` and nothing else. */
export type Parsed = { decision: { kind: "continue" } } | { refusal: Reply };

export function parseAnswer(body: unknown): Parsed {
  if (!isRecord(body) || body.decision !== "continue") {
    return { refusal: problem(400, "the body is not the answer to a checkpoint", "bad_request") };
  }
  return { decision: { kind: "continue" } };
}

/** What a log says of the team's checkpoints, as the core's ledger folds it. */
type Ledger = {
  formed: boolean;
  checkpoints: number;
  pending: { n: number; member: string } | null;
};

export function fold(log: readonly Event[]): Ledger {
  const l: Ledger = { formed: false, checkpoints: 0, pending: null };
  for (const e of log) {
    const d = e.data as unknown as Record<string, unknown>;
    switch (e.kind) {
      case "team_formed":
        l.formed = true;
        break;
      case "team_checkpoint":
        if (isRecord(d.decision)) {
          l.pending = null;
        } else {
          l.checkpoints += 1;
          l.pending = {
            n: typeof d.checkpoint === "number" && d.checkpoint > 0 ? d.checkpoint : l.checkpoints,
            member: String(d.member),
          };
        }
        break;
      // a hand-off takes the floor, a person's message ends the wait (decision 4)
      case "handoff_proposed":
      case "user_message":
        l.pending = null;
        break;
      default:
    }
  }
  return l;
}

/** What `decide` gives when the answer is taken: the answer, and the event to append, by the person. */
export type Taken = {
  answer: CheckpointDecided;
  events: { kind: "team_checkpoint"; by: "person"; data: unknown }[];
};

/** The answer to the checkpoint numbered `checkpoint` of a thread whose log is `log`, or the refusal. */
export function decide(
  log: readonly Event[],
  checkpoint: number,
  parsed: Parsed,
): Taken | { refusal: Reply } {
  if ("refusal" in parsed) return parsed;
  const ledger = fold(log);
  if (!ledger.formed) {
    return { refusal: problem(422, "only a team's thread has checkpoints", "not_team_thread") };
  }
  const pending = ledger.pending;
  if (!pending) {
    return {
      refusal: problem(
        409,
        "no checkpoint waits for an answer: it was answered, something replaced it, or you wrote to the team",
        "no_pending_checkpoint",
      ),
    };
  }
  if (checkpoint !== pending.n) {
    return {
      refusal: problem(
        409,
        "that is not the checkpoint that waits: read the thread again",
        "stale_checkpoint",
      ),
    };
  }
  return {
    answer: { checkpoint, decision: "continue" },
    events: [
      {
        kind: "team_checkpoint",
        by: "person",
        data: { member: pending.member, decision: parsed.decision },
      },
    ],
  };
}
