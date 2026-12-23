/**
 * The mock's API keys (ADR 0083, `ApiKeyCreate`): `listMyApiKeys`, `createApiKey` and `revokeApiKey`. Each answer has the
 * type `orchestrator/schema/chat/apikeys.cstack` gives its procedure, and `server.contract.test.ts` validates every one
 * against it.
 *
 * It is a function of its state and the request, with no I/O of its own (`server.ts` reads the body and writes the
 * answer). What it checks is what the orchestrator checks, in the same order
 * (`orchestrator/crates/api/src/api_keys.rs`, `orchestrator/crates/app/src/app/api_keys.rs`): the permission, the
 * deployment, the name, the scopes (each one the person holds, never `apikey.create`, `account.delete` or `tools.user.add`), the days, the
 * limit. **The key is in the one answer of `createApiKey` and in no other**: the mock keeps a one-way digest of it.
 */
import { createHash, randomBytes } from "node:crypto";
import type { components } from "./schema-types";
import type { Reply } from "./user-tools";

export type ApiKeyView = components["schemas"]["ApiKeyView"];

/** The most keys a person has that are still good: the eleventh is a 409. */
export const MAX_ACTIVE_API_KEYS = 10;
export const DEFAULT_API_KEY_DAYS = 30;
export const MAX_API_KEY_DAYS = 90;

/** What a test sets for its session (`POST /__mock/api-keys`). */
export type ApiKeysConfig = {
  /** False: the deployment keeps no keys: every procedure is a 404 `api_keys_disabled`. */
  enabled: boolean;
  /** True: the store is down, so each call is a 503. */
  down: boolean;
  /** False: the deployment reads no roles claim, so a key that follows its maker is a 422 `follow_roles_unavailable`. */
  followRoles: boolean;
  /**
   * An instant (ISO 8601). Set, the mock makes each key at that instant and from a fixed draw, so the ends day and the last
   * four are the same on every run: a screenshot of the list is of the same keys each time. Null: the clock and a random key.
   */
  now: string | null;
};

type Stored = { view: ApiKeyView; digest: string };

/** One session's keys. */
export type ApiKeys = {
  config: ApiKeysConfig;
  items: Stored[];
  seq: number;
};

export const newApiKeys = (): ApiKeys => ({
  config: { enabled: false, down: false, followRoles: true, now: null },
  items: [],
  seq: 0,
});

const problem = (status: number, title: string, detail: string, code?: string): Reply => ({
  status,
  type: "application/problem+json",
  body: { title, status, detail, ...(code ? { code } : {}) },
  ...(status === 503 ? { headers: { "retry-after": "5" } } : {}),
});

const OFF = problem(
  404,
  "Not found",
  "API keys are not enabled on this deployment",
  "api_keys_disabled",
);
const DOWN = problem(
  503,
  "Service Unavailable",
  "API keys cannot be kept now",
  "api_keys_unavailable",
);
const bad = (detail: string): Reply => problem(400, "Bad Request", detail);
const forbidden = (permission: string): Reply =>
  problem(403, "Forbidden", `the permission ${permission} is needed`, "forbidden");

/** What a test may set (`POST /__mock/api-keys`); a refusal says what was wrong. */
export function configure(keys: ApiKeys, body: unknown): string | null {
  if (typeof body !== "object" || body === null || Array.isArray(body)) return "a JSON object";
  const set = body as Record<string, unknown>;
  for (const key of Object.keys(set)) {
    if (key !== "enabled" && key !== "down" && key !== "followRoles" && key !== "now") {
      return `unknown member ${key}`;
    }
  }
  if ("now" in set && set.now !== null) {
    if (typeof set.now !== "string" || Number.isNaN(Date.parse(set.now))) {
      return "now must be an ISO 8601 instant or null";
    }
    keys.config.now = new Date(set.now).toISOString();
  } else if ("now" in set) {
    keys.config.now = null;
  }
  for (const key of ["enabled", "down", "followRoles"] as const) {
    if (key in set) {
      if (typeof set[key] !== "boolean") return `${key} must be a boolean`;
      keys.config[key] = set[key];
    }
  }
  return null;
}

const keyId = (n: number): string => `0198c2d4-0000-7000-8000-${n.toString(16).padStart(12, "1")}`;

/** `auth.followRoles.maxAgeHours` of the mock: the orchestrator's own default, seven days. */
const FOLLOW_ROLES_MAX_AGE_HOURS = 168;

/** What a key may never hold, whoever asks. */
const NEVER = ["apikey.create", "account.delete", "tools.user.add"];

/** `listMyApiKeys`. */
export function listMyApiKeys(keys: ApiKeys, may: boolean): Reply {
  if (!may) return forbidden("thread.read");
  if (!keys.config.enabled) return OFF;
  if (keys.config.down) return DOWN;
  return {
    status: 200,
    body: {
      keys: [...keys.items].reverse().map((k) => k.view),
      // the limit is served only where the deployment keeps roles (a key can then follow), as the orchestrator does
      ...(keys.config.followRoles ? { followRolesMaxAgeHours: FOLLOW_ROLES_MAX_AGE_HOURS } : {}),
    },
  };
}

/** `createApiKey`: the key is made here, answered once, and only its digest is kept. */
export function createApiKey(
  keys: ApiKeys,
  held: readonly string[],
  body: unknown,
  at = new Date(),
): Reply {
  const now = keys.config.now === null ? at : new Date(keys.config.now);
  if (!held.includes("apikey.create")) return forbidden("apikey.create");
  if (!keys.config.enabled) return OFF;
  if (typeof body !== "object" || body === null || Array.isArray(body)) {
    return bad("the body must be a JSON object");
  }
  const set = body as Record<string, unknown>;
  if (Object.keys(set).some((k) => !["name", "scopes", "expiresInDays", "roles"].includes(k))) {
    return bad("the body has a member this request does not take");
  }
  if (typeof set.name !== "string") return bad("`name` is required and is text");
  if (!Array.isArray(set.scopes) || !set.scopes.every((s) => typeof s === "string")) {
    return bad("`scopes` is required and is a list of text");
  }
  if (
    set.expiresInDays !== undefined &&
    set.expiresInDays !== null &&
    !(typeof set.expiresInDays === "number" && Number.isInteger(set.expiresInDays))
  ) {
    return bad("`expiresInDays` is a whole number of days");
  }
  if (
    set.roles !== undefined &&
    set.roles !== null &&
    set.roles !== "snapshot" &&
    set.roles !== "follow"
  ) {
    return bad("`roles` is `snapshot` or `follow`");
  }
  const rolesMode = set.roles === "follow" ? "follow" : "snapshot";
  const name = set.name.trim();
  if ([...name].length < 1 || [...name].length > 80 || /\p{Cc}/u.test(name)) {
    return bad("a name is 1 to 80 characters with no control character");
  }
  const scopes = [...new Set(set.scopes as string[])];
  if (scopes.length < 1 || scopes.length > 32) return bad("a key holds 1 to 32 scopes");
  if (scopes.some((s) => !/^[\x21\x23-\x5b\x5d-\x7e]{1,128}$/.test(s))) {
    return bad("a scope is a permission name: visible ASCII with no space, quote or backslash");
  }
  if (scopes.some((s) => NEVER.includes(s) || !held.includes(s))) {
    return problem(
      422,
      "Unprocessable Content",
      "a scope is not a permission this person may give a key",
      "scope_not_grantable",
    );
  }
  const days = typeof set.expiresInDays === "number" ? set.expiresInDays : DEFAULT_API_KEY_DAYS;
  if (days < 1 || days > MAX_API_KEY_DAYS) return bad(`a key lasts 1 to ${MAX_API_KEY_DAYS} days`);
  if (rolesMode === "follow" && !keys.config.followRoles) {
    return problem(
      422,
      "Unprocessable Content",
      "this deployment cannot follow a person's roles: no key can be made that follows them",
      "follow_roles_unavailable",
    );
  }
  const expires = (key: Stored) => Date.parse(key.view.expiresAt);
  if (keys.config.down) return DOWN;
  keys.items = keys.items.filter((k) => expires(k) > now.getTime());
  if (keys.items.length >= MAX_ACTIVE_API_KEYS) {
    return problem(
      409,
      "Conflict",
      `a person has at most ${MAX_ACTIVE_API_KEYS} API keys that are still good`,
      "too_many_api_keys",
    );
  }
  keys.seq += 1;
  // a pinned clock draws the key from its place in the session, so a still of the list never moves
  const key = `ak_${
    keys.config.now === null
      ? randomBytes(32).toString("base64url")
      : createHash("sha256").update(`mock-key:${keys.seq}`).digest().toString("base64url")
  }`;
  const view: ApiKeyView = {
    id: keyId(keys.seq),
    name,
    scopes,
    last4: key.slice(-4),
    rolesMode,
    createdAt: now.toISOString(),
    expiresAt: new Date(now.getTime() + days * 86_400_000).toISOString(),
  };
  keys.items.push({ view, digest: createHash("sha256").update(key).digest("hex") });
  return { status: 201, body: { ...view, key } };
}

/** `revokeApiKey`: a key that never was and an id that is not one are the same 404. */
export function revokeApiKey(keys: ApiKeys, may: boolean, id: string): Reply {
  if (!may) return forbidden("thread.read");
  if (!keys.config.enabled) return OFF;
  if (keys.config.down) return DOWN;
  const at = keys.items.findIndex((k) => k.view.id === id);
  if (at < 0) return problem(404, "Not found", "not found");
  keys.items.splice(at, 1);
  return { status: 204 };
}
