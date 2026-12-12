/**
 * The mock's erase of an account (ADR 0098): `deleteAccount`. The answer has the type
 * `orchestrator/schema/chat/account.cstack` gives the procedure, and `server.contract.test.ts` validates it against it.
 *
 * It is a function of the request and of what the session holds, with no I/O of its own (`server.ts` reads the request,
 * erases what the session holds and writes the answer). What it checks is what the orchestrator checks, in the same order
 * (`orchestrator/crates/app/src/app/account.rs`): the permission, whether the deployment erases accounts, the account, the
 * confirmation, a job in progress, and a provider that cannot revoke the link. The key of the account is **never echoed**.
 */
import type { components } from "./schema-types";
import type { Reply } from "./user-tools";

export type AccountErased = components["schemas"]["AccountErased"];

/** How many days the counts stay: `account.erase.keepDays`, 90 by default. */
export const KEEP_DAYS = 90;

/** What no call can erase, in the closed words of the contract. */
export const NOT_ERASED = ["backups", "agent_store", "model_provider", "identity_provider"];

/** What a test sets for its session (`POST /__mock/account`). */
export type AccountConfig = {
  /** False: the deployment has no `account.erase`, so `deleteAccount` is a 404. */
  enabled: boolean;
  /** What the operator says about the account at the identity provider; empty: nothing. */
  identityNote: string;
};

export const newAccount = (): AccountConfig => ({ enabled: true, identityNote: "" });

const problem = (
  status: number,
  title: string,
  detail: string,
  code?: string,
  headers?: Record<string, string>,
): Reply => ({
  status,
  type: "application/problem+json",
  body: { title, status, detail, ...(code ? { code } : {}) },
  ...(headers ? { headers } : {}),
});

const NOT_FOUND = problem(404, "Not found", "no such account");

/** What a test may set (`POST /__mock/account`); a refusal says what was wrong. */
export function configure(account: AccountConfig, body: unknown): string | null {
  if (typeof body !== "object" || body === null || Array.isArray(body)) return "a JSON object";
  const set = body as Record<string, unknown>;
  for (const key of Object.keys(set)) {
    if (key !== "enabled" && key !== "identityNote") return `unknown member ${key}`;
  }
  if ("enabled" in set) {
    if (typeof set.enabled !== "boolean") return "enabled must be a boolean";
    account.enabled = set.enabled;
  }
  if ("identityNote" in set) {
    if (typeof set.identityNote !== "string" || set.identityNote.length > 500) {
      return "identityNote must be text of at most 500 characters";
    }
    account.identityNote = set.identityNote;
  }
  return null;
}

/** What the session holds of the person, as far as the checks need it. */
export type Holdings = {
  /** The caller's key. */
  user: string;
  /** Whether a role of the caller holds `account.delete`. */
  may: boolean;
  /** How many threads of the caller are queued, working or verifying. */
  working: number;
  /** Whether the caller has a link to GitHub, and whether GitHub can be reached to revoke it. */
  linked: boolean;
  githubDown: boolean;
};

/**
 * The refusal of an erase, or `null` when it may go on. The order is the orchestrator's, so a person without the
 * permission learns nothing of the configuration, and another person's account is none at all.
 */
export function refuse(
  account: AccountConfig,
  held: Holdings,
  accountKey: string,
  confirm: string | null,
): Reply | null {
  if (!held.may) {
    return problem(403, "Forbidden", "your roles do not grant account.delete", "forbidden");
  }
  if (!account.enabled) return NOT_FOUND;
  // the key is made as the orchestrator makes it: trimmed and lower-cased
  if (accountKey.trim().toLowerCase() !== held.user) return NOT_FOUND;
  if (confirm !== held.user) {
    return problem(
      400,
      "Bad Request",
      "the confirmation is not the key of your account; nothing was erased",
      "confirmation_mismatch",
    );
  }
  if (held.working > 0) {
    return problem(
      409,
      "Conflict",
      `${held.working} of your threads are working; stop them, wait for them to end and ask again`,
      "account_busy",
    );
  }
  if (held.linked && held.githubDown) {
    return problem(
      503,
      "Service Unavailable",
      "the provider could not be reached",
      "provider_unavailable",
      { "Retry-After": "5" },
    );
  }
  return null;
}

/** The answer of an erase that went through (`202` on the orchestrator, `200` as a procedure). */
export function erased(
  account: AccountConfig,
  threads: number,
  keptCounts: boolean,
  now: number,
): Reply {
  const body: AccountErased = {
    status: "erasing",
    threadsErased: threads,
    filesPending: 0,
    notErased: [...NOT_ERASED],
    ...(keptCounts ? { keptUntil: new Date(now + KEEP_DAYS * 86_400_000).toISOString() } : {}),
    ...(account.identityNote ? { identityNote: account.identityNote } : {}),
  };
  return { status: 200, body };
}

/** An account with nothing left: the answer to the second call. */
export const nothingLeft = (): Reply => NOT_FOUND;
