/**
 * The mock's person's memory, slice M1 (docs/api/memory-v1.md, ADR 0091): `listMyMemories`, `createMyMemory`, `editMyMemory`,
 * `deleteMyMemory`, `getMyMemorySettings` and `putMyMemorySettings`. Each answer has the type
 * `orchestrator/schema/chat/memory.cstack` gives its procedure, and `server.contract.test.ts` validates every one against it.
 *
 * It is a function of its state and the request, with no I/O of its own (`server.ts` reads the body and writes the answer).
 * What it checks is what the orchestrator checks, in the same order (`orchestrator/crates/api/src/memory.rs`,
 * `orchestrator/crates/app/src/app/memory.rs`): the deployment, the body, the words, the count.
 *
 * **OFF by default**, as the orchestrator is without a `memory` section: every procedure is a 404 `memory_disabled` until a
 * test turns it on (`POST /__mock/memory`). A person's grants are both `false` for every agent they never touched. The mock
 * has one person per session, so "another person's note" is set by the test (`others`): those notes exist, are never
 * listed, and an edit of one is the 404 of an id that never existed while a delete of one is a 204.
 *
 * A note's words are data: nothing here reads them as anything but text, and no answer but the note's own holds them.
 */

import { MAX_NOTE_BYTES, MAX_NOTES } from "./memory";
import type { components } from "./schema-types";
import type { Reply } from "./user-tools";

export type MemoryView = components["schemas"]["Memory"];

export const DEFAULT_MEMORY_PAGE = 50;
export const MAX_MEMORY_PAGE = 100;
export const MAX_MEMORY_AGENTS = 100;
export const MAX_MEMORY_AGENT_BYTES = 128;

/** What a test sets for its session (`POST /__mock/memory`). */
export type MemoryConfig = {
  /** False (the default): the deployment has no `memory` section, so every procedure is a 404 `memory_disabled`. */
  enabled: boolean;
  /** True: the store is down, so each call is a 503. */
  down: boolean;
};

type Grant = { read: boolean; write: boolean };

/** One session's memory: the person's notes, oldest first, the grants, and notes of somebody else. */
export type MemoryShelf = {
  config: MemoryConfig;
  notes: MemoryView[];
  grants: Record<string, Grant>;
  /** Ids of notes that belong to another person: they exist, and are never found. */
  others: Set<string>;
  seq: number;
};

export const newMemoryShelf = (): MemoryShelf => ({
  config: { enabled: false, down: false },
  notes: [],
  grants: {},
  others: new Set(),
  seq: 0,
});

const problem = (status: number, title: string, detail: string, code?: string): Reply => ({
  status,
  type: "application/problem+json",
  body: { title, status, detail, ...(code ? { code } : {}) },
  ...(status === 503 ? { headers: { "retry-after": "5" } } : {}),
});

const OFF = problem(404, "Not found", "memory is not on in this deployment", "memory_disabled");
const DOWN = problem(
  503,
  "Service Unavailable",
  "memory cannot be reached now",
  "memory_unavailable",
);
const NOT_FOUND = problem(404, "Not found", "not found");
const bad = (detail: string, code?: string): Reply => problem(400, "Bad Request", detail, code);

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);
const byteLength = (s: string): number => new TextEncoder().encode(s).length;

/** What a test may set (`POST /__mock/memory`): `enabled`, `down`, and `others` (how many notes of somebody else exist). */
export function configureMemory(shelf: MemoryShelf, body: unknown): string | null {
  if (!isRecord(body)) return "a JSON object";
  for (const key of Object.keys(body)) {
    if (!["enabled", "down", "others"].includes(key)) return `unknown member ${key}`;
  }
  for (const key of ["enabled", "down"] as const) {
    if (key in body) {
      if (typeof body[key] !== "boolean") return `${key} must be a boolean`;
      shelf.config[key] = body[key];
    }
  }
  if ("others" in body) {
    const n = body.others;
    if (typeof n !== "number" || !Number.isInteger(n) || n < 0 || n > 20)
      return "others is a whole number, 0 to 20";
    shelf.others = new Set(Array.from({ length: n }, (_, i) => `m-other-${i + 1}`));
  }
  return null;
}

const noteId = (n: number): string => `m-${n.toString(16).padStart(12, "0")}`;

/** The words of a note as the orchestrator keeps them: trimmed, not empty, in the bound, with no NUL. */
function words(body: unknown): string | Reply {
  if (!isRecord(body)) return bad("the body must be a JSON object");
  if (Object.keys(body).some((k) => k !== "text"))
    return bad("the body has a member this request does not take");
  if (body.text === undefined) return bad("`text` is required");
  if (typeof body.text !== "string") return bad("`text` must be a string");
  const text = body.text.trim();
  if (text === "" || text.includes("\0"))
    return bad("a note is text, not empty, with no NUL character", "invalid");
  if (byteLength(text) > MAX_NOTE_BYTES)
    return bad(`a note is at most ${MAX_NOTE_BYTES} bytes`, "too_long");
  return text;
}

/** `listMyMemories`: the person's notes, newest first, paged. */
export function listMyMemories(
  shelf: MemoryShelf,
  limit: string | null,
  offset: string | null,
): Reply {
  if (!shelf.config.enabled) return OFF;
  if (shelf.config.down) return DOWN;
  const whole = (v: string | null): number | undefined | Reply => {
    if (v === null) return undefined;
    return /^\d+$/.test(v) ? Number(v) : bad("`limit` and `offset` are whole numbers");
  };
  const l = whole(limit);
  const o = whole(offset);
  if (typeof l === "object") return l;
  if (typeof o === "object") return o;
  const size = Math.min(Math.max(l ?? DEFAULT_MEMORY_PAGE, 1), MAX_MEMORY_PAGE);
  const from = o ?? 0;
  const newestFirst = [...shelf.notes].reverse();
  const notes = newestFirst.slice(from, from + size);
  const next = from + notes.length;
  return {
    status: 200,
    body: {
      notes,
      total: newestFirst.length,
      ...(next < newestFirst.length ? { nextOffset: next } : {}),
    },
  };
}

/** `createMyMemory`: stored at once, written by `person`; 200 notes and no more. */
export function createMyMemory(shelf: MemoryShelf, body: unknown, now = new Date()): Reply {
  if (!shelf.config.enabled) return OFF;
  const text = words(body);
  if (typeof text !== "string") return text;
  if (shelf.config.down) return DOWN;
  if (shelf.notes.length >= MAX_NOTES) {
    return problem(
      409,
      "Conflict",
      `a person holds at most ${MAX_NOTES} notes; delete one first`,
      "too_many",
    );
  }
  shelf.seq += 1;
  const note: MemoryView = {
    id: noteId(shelf.seq),
    text,
    savedAt: now.toISOString(),
    writtenBy: "person",
  };
  shelf.notes.push(note);
  return { status: 201, body: note };
}

/** `editMyMemory`: the words change; the id, the place and `savedAt` stay; `writtenBy` is `person`. */
export function editMyMemory(shelf: MemoryShelf, id: string, body: unknown): Reply {
  if (!shelf.config.enabled) return OFF;
  const text = words(body);
  if (typeof text !== "string") return text;
  if (shelf.config.down) return DOWN;
  const at = shelf.notes.findIndex((n) => n.id === id);
  const held = shelf.notes[at];
  // somebody else's id and an id that never was: one answer
  if (!held) return NOT_FOUND;
  const edited = { ...held, text, writtenBy: "person" };
  shelf.notes[at] = edited;
  return { status: 200, body: edited };
}

/** `deleteMyMemory`: 204 whether or not the note was there, and whoever's it was. */
export function deleteMyMemory(shelf: MemoryShelf, id: string): Reply {
  if (!shelf.config.enabled) return OFF;
  if (shelf.config.down) return DOWN;
  shelf.notes = shelf.notes.filter((n) => n.id !== id);
  return { status: 204 };
}

const settings = (shelf: MemoryShelf) => ({
  default: { read: false, write: false },
  agents: shelf.grants,
});

/** `getMyMemorySettings`: both `false` for every agent the person never touched. */
export function getMyMemorySettings(shelf: MemoryShelf): Reply {
  if (!shelf.config.enabled) return OFF;
  if (shelf.config.down) return DOWN;
  return { status: 200, body: settings(shelf) };
}

/** `putMyMemorySettings`: sets one agent's grant and answers the settings. */
export function putMyMemorySettings(shelf: MemoryShelf, body: unknown): Reply {
  if (!shelf.config.enabled) return OFF;
  if (!isRecord(body)) return bad("the body must be a JSON object");
  if (Object.keys(body).some((k) => !["agent", "read", "write"].includes(k)))
    return bad("the body has a member this request does not take");
  const { agent, read, write } = body;
  if (typeof agent !== "string") return bad("`agent` is required and is text");
  if (typeof read !== "boolean" || typeof write !== "boolean")
    return bad("`read` and `write` are required and are true or false");
  if (agent === "" || byteLength(agent) > MAX_MEMORY_AGENT_BYTES || /\p{Cc}/u.test(agent))
    return bad(
      `\`agent\` is an agent id: 1 to ${MAX_MEMORY_AGENT_BYTES} bytes, with no control character`,
    );
  if (shelf.config.down) return DOWN;
  if (!(agent in shelf.grants) && Object.keys(shelf.grants).length >= MAX_MEMORY_AGENTS) {
    return problem(
      409,
      "Conflict",
      `a person holds grants for at most ${MAX_MEMORY_AGENTS} agents`,
      "too_many_agents",
    );
  }
  shelf.grants[agent] = { read, write };
  return { status: 200, body: settings(shelf) };
}

/** What a person says about a thread's memory (`putThreadMemory`): the switch wanted, or the answer that refuses the request. */
export function wantedThreadMemory(shelf: MemoryShelf, body: unknown): boolean | Reply {
  if (!shelf.config.enabled) return OFF;
  if (!isRecord(body)) return bad("the body must be a JSON object");
  if (Object.keys(body).some((k) => k !== "on"))
    return bad("the body has a member this request does not take");
  if (typeof body.on !== "boolean") return bad("`on` is required and is true or false");
  return body.on;
}

/** Whether a new thread with `agent` starts with the switch on: the person let that agent read or write their notes. */
export function startsWithMemory(shelf: MemoryShelf, agent: string): boolean {
  const grant = shelf.grants[agent];
  return shelf.config.enabled && !shelf.config.down && !!grant && (grant.read || grant.write);
}
