/**
 * The mock's links to external accounts (ADR 0064): `listMyLinks`, `startGithubLink`, `completeGithubLink` and
 * `deleteGithubLink`, and a stand-in for GitHub's consent page. Each answer has the type
 * `orchestrator/schema/chat/links.cstack` gives its procedure, and `server.contract.test.ts` validates every one against it.
 *
 * It is a function of its state and the request, with no I/O of its own (`server.ts` reads the body and writes the answer):
 * a person is one session of the mock, as for every other route. What it checks is what the orchestrator checks, in the same
 * order (`orchestrator/crates/api/src/links.rs`, `orchestrator/crates/app/src/app/links.rs`): the rate limit, the permission,
 * the deployment, the values. The `code` and the `state` of a flow are read to be checked and **never kept or echoed**.
 *
 * What GitHub does is a function of the `code`, so a test and a screen can reach every refusal of the flow:
 * `mock-denied` (422 `authorization_refused`), `mock-taken` (409 `account_taken`), `mock-no-refresh` (422 `no_refresh_token`),
 * `mock-down` (503 `provider_unavailable`); any other code links the account `583231`, `octocat`.
 */
import { randomBytes } from "node:crypto";
import type { components } from "./schema-types";
import type { Reply } from "./user-tools";

export type AccountLinkView = components["schemas"]["AccountLinkView"];

/** The pages the deployment lists as `links.github.redirectUris`. */
export const REDIRECT_URIS = [
  "https://chat.example.test/settings/connections/github",
  "http://127.0.0.1:41731/callback",
  // the web's own page, which finishes a flow (`/links`)
  "https://chat.example.test/links",
  "http://127.0.0.1:3000/links",
];

/** How long a flow lasts (ms): a `complete` after it finds nothing. */
const FLOW_MS = 10 * 60 * 1000;

/** What a test sets for its session (`POST /__mock/links`). */
export type LinksConfig = {
  /** False: the deployment has no `links.github`: `available` is false and the other procedures are a 404. */
  available: boolean;
  /** True: GitHub cannot be reached, so an unlink without `force` is a 503 and the link stays. */
  githubDown: boolean;
  /** An instant (ISO 8601) the mock reads as the time of a link, so a screen has no date that moves; null: the clock. */
  now: string | null;
};

/** One session's link and flows. */
export type Links = {
  config: LinksConfig;
  link: { id: number; login: string; linkedAt: string } | null;
  /** `state` of a flow in flight → when it ends. */
  flows: Map<string, number>;
  /** The times (ms) of the `startGithubLink` calls of the last minute: ten are allowed. */
  calls: number[];
};

export const newLinks = (): Links => ({
  config: { available: true, githubDown: false, now: null },
  link: null,
  flows: new Map(),
  calls: [],
});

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

const OFF = problem(404, "Not found", "this deployment links no GitHub accounts");
const UNKNOWN_FLOW = problem(404, "Not found", "no such authorization is pending", "unknown_flow");

/** What a test may set (`POST /__mock/links`); a refusal says what was wrong. */
export function configure(links: Links, body: unknown): string | null {
  if (typeof body !== "object" || body === null || Array.isArray(body)) return "a JSON object";
  const set = body as Record<string, unknown>;
  for (const key of Object.keys(set)) {
    if (key !== "available" && key !== "githubDown" && key !== "link" && key !== "now") {
      return `unknown member ${key}`;
    }
  }
  if ("now" in set) {
    if (set.now === null) links.config.now = null;
    else if (typeof set.now !== "string" || Number.isNaN(Date.parse(set.now))) {
      return "now must be an ISO 8601 instant or null";
    } else links.config.now = new Date(set.now).toISOString();
  }
  for (const key of ["available", "githubDown"] as const) {
    if (key in set) {
      if (typeof set[key] !== "boolean") return `${key} must be a boolean`;
      links.config[key] = set[key];
    }
  }
  if ("link" in set) {
    if (set.link === null) links.link = null;
    else {
      links.link = {
        id: 583231,
        login: "octocat",
        linkedAt: links.config.now ?? new Date().toISOString(),
      };
    }
  }
  return null;
}

const view = (links: Links): AccountLinkView =>
  links.link
    ? {
        available: links.config.available,
        state: "linked",
        id: links.link.id,
        login: links.link.login,
        linkedAt: links.link.linkedAt,
      }
    : { available: links.config.available, state: "unlinked" };

export function listMyLinks(links: Links): Reply {
  return {
    status: 200,
    body: {
      github: links.config.available ? view(links) : { available: false, state: "unlinked" },
    },
  };
}

/** The ten a minute per person of `startGithubLink`, a burst and then one every six seconds. */
function admit(links: Links, now: number): number | null {
  links.calls = links.calls.filter((t) => now - t < 60_000);
  if (links.calls.length >= 10) {
    return Math.max(1, Math.ceil((60_000 - (now - (links.calls[0] ?? now))) / 1000));
  }
  links.calls.push(now);
  return null;
}

export function startGithubLink(
  links: Links,
  can: boolean,
  body: unknown,
  origin: string,
  now: number,
): Reply {
  const wait = admit(links, now);
  if (wait !== null) {
    return problem(
      429,
      "Too Many Requests",
      "too many attempts to link an account: try again shortly",
      "rate_limited",
      { "Retry-After": String(wait) },
    );
  }
  if (!can) {
    return problem(403, "Forbidden", "your roles do not grant account.link", "forbidden");
  }
  if (!links.config.available) return OFF;
  const redirectUri = (body as { redirectUri?: unknown } | undefined)?.redirectUri;
  if (typeof redirectUri !== "string") {
    return problem(400, "Bad Request", "`redirectUri` must be a string");
  }
  if (!REDIRECT_URIS.includes(redirectUri)) {
    return problem(
      422,
      "Unprocessable Entity",
      "that redirect address is not one this deployment lists",
      "redirect_not_listed",
    );
  }
  const state = randomBytes(16).toString("base64url");
  // one flow at a time: a new start voids the first state
  links.flows.clear();
  links.flows.set(state, now + FLOW_MS);
  const authorize = new URL("/__mock/github/authorize", origin);
  authorize.searchParams.set("state", state);
  authorize.searchParams.set("redirect_uri", redirectUri);
  return {
    status: 200,
    body: {
      authorizeUrl: authorize.toString(),
      expiresAt: new Date(now + FLOW_MS).toISOString(),
    },
  };
}

export function completeGithubLink(links: Links, body: unknown, now: number): Reply {
  if (!links.config.available) return OFF;
  const { code, state } = (body ?? {}) as { code?: unknown; state?: unknown };
  if (typeof code !== "string" || typeof state !== "string") {
    return problem(400, "Bad Request", "`code` and `state` must be strings");
  }
  const until = links.flows.get(state);
  // a state is used once, whatever comes next
  links.flows.delete(state);
  if (until === undefined || now >= until) return UNKNOWN_FLOW;
  switch (code) {
    case "mock-denied":
      return problem(
        422,
        "Unprocessable Entity",
        "the provider refused the authorization",
        "authorization_refused",
      );
    case "mock-taken":
      return problem(409, "Conflict", "that account is linked to another person", "account_taken");
    case "mock-no-refresh":
      return problem(
        422,
        "Unprocessable Entity",
        "the provider answered with a token that does not expire",
        "no_refresh_token",
      );
    case "mock-down":
      return problem(
        503,
        "Service Unavailable",
        "the provider could not be reached",
        "provider_unavailable",
        { "Retry-After": "5" },
      );
    default:
      links.link = {
        id: 583231,
        login: "octocat",
        linkedAt: links.config.now ?? new Date(now).toISOString(),
      };
      return { status: 200, body: view(links) };
  }
}

export function deleteGithubLink(links: Links, force: boolean): Reply {
  if (!links.config.available) return OFF;
  let revoked = links.link !== null;
  if (links.config.githubDown && links.link !== null) {
    if (!force) {
      return problem(
        503,
        "Service Unavailable",
        "the provider could not be reached",
        "provider_unavailable",
        { "Retry-After": "5" },
      );
    }
    revoked = false;
  }
  links.link = null;
  return { status: 200, body: { revokedAtGitHub: revoked } };
}
