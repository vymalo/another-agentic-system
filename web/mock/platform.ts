/*
 * A stand-in for the Platform API (`GET /v1/me`, `GET /v1/agents`), served by the mock on its own origin and reached
 * through the static server, as a deployment's edge sends `/v1/*`. The shapes are the web's hand-written ones
 * (`lib/platform/types.ts`), and `platform.test.ts` checks the answers against `platform-openapi.json`, a part of the
 * API's OpenAPI document. A test sets what a session sees with `POST /__mock/platform`.
 */
import type http from "node:http";
import { encode } from "cborg";
import type { AgentSummary, Condition, Me } from "../src/lib/platform/types";

export type PlatformState = {
  me: Me;
  agents: AgentSummary[];
  /** `unavailable`: every route answers the API's 503, as when the issuer's keys cannot be fetched. */
  fail: "unavailable" | null;
};

const condition = (type: string, ok: boolean, message: string): Condition => ({
  type,
  status: ok ? "True" : "False",
  reason: ok ? "Ready" : "NotReady",
  message,
  lastTransitionTime: "2026-11-14T10:00:00Z",
});

const agent = (
  name: string,
  rest: Partial<AgentSummary> & Pick<AgentSummary, "kind" | "state">,
): AgentSummary => ({
  name,
  title: null,
  description: null,
  suspend: rest.state === "suspended",
  deleting: rest.state === "deleting",
  managedBy: "dashboard",
  audience: ["*"],
  tags: [],
  conditions: [condition("Ready", rest.state === "ready", "the runtime is ready")],
  configDigest: null,
  ...rest,
});

export const PLATFORM_AGENTS: AgentSummary[] = [
  agent("builder", {
    title: "Builder",
    description: "Writes code in a sandbox and opens pull requests.",
    kind: "coder",
    state: "ready",
    tags: ["code", "github"],
    audience: ["developers"],
  }),
  agent("chat", { title: "Chat", kind: "folder", state: "ready", tags: ["chat"] }),
  agent("release-notes", {
    title: "Release notes",
    description: "Drafts the notes of a release.",
    kind: "folder",
    state: "degraded",
    audience: null,
    conditions: [condition("RuntimeReady", false, "waiting for the runtime to start")],
  }),
  agent("translator", { kind: "a2a", state: "suspended", managedBy: "gitops" }),
  agent("triage", {
    kind: null,
    state: "blocked",
    conditions: [condition("ConfigResolved", false, "the model endpoint it names does not exist")],
  }),
];

export const newPlatformState = (): PlatformState => ({
  me: { permissions: ["platform:agents.read"] },
  agents: structuredClone(PLATFORM_AGENTS),
  fail: null,
});

/** `POST /__mock/platform`: the members given replace the session's. */
export function configurePlatform(state: PlatformState, body: unknown): void {
  const next = (body ?? {}) as Partial<PlatformState> & { permissions?: string[] };
  if (next.permissions) state.me = { permissions: next.permissions };
  if (next.agents) state.agents = next.agents;
  if (next.fail !== undefined) state.fail = next.fail;
}

function send(
  req: http.IncomingMessage,
  res: http.ServerResponse,
  status: number,
  value: unknown,
  headers: Record<string, string> = {},
) {
  const cbor = String(req.headers.accept ?? "").startsWith("application/cbor");
  const json = status < 400 ? "application/json" : "application/problem+json";
  res.writeHead(status, {
    "Content-Type": cbor ? "application/cbor" : json,
    "Cache-Control": "no-store",
    ...headers,
  });
  res.end(cbor ? Buffer.from(encode(value)) : JSON.stringify(value));
}

const problem = (
  req: http.IncomingMessage,
  res: http.ServerResponse,
  status: number,
  slug: string,
  title: string,
  detail: string,
  extra: Record<string, unknown> = {},
  headers: Record<string, string> = {},
) =>
  send(
    req,
    res,
    status,
    { type: `urn:vymalo:agents:problem:${slug}`, title, status, detail, ...extra },
    headers,
  );

/** `signedIn`: what the caller's identity check said. */
export function handlePlatform(
  req: http.IncomingMessage,
  res: http.ServerResponse,
  path: string,
  state: PlatformState,
  signedIn: boolean,
): void {
  if (req.method !== "GET") {
    return void problem(
      req,
      res,
      405,
      "method-not-allowed",
      "Method not allowed",
      "read only",
      {},
      {
        Allow: "GET",
      },
    );
  }
  if (path !== "/v1/me" && path !== "/v1/agents") {
    return void problem(req, res, 404, "no-such-route", "No such route", "not a route of this API");
  }
  if (!signedIn) {
    return void problem(
      req,
      res,
      401,
      "invalid-token",
      "Unauthorized",
      "the token is not valid",
      {},
      { "WWW-Authenticate": 'Bearer error="invalid_token"' },
    );
  }
  if (state.fail === "unavailable") {
    return void problem(
      req,
      res,
      503,
      "unavailable",
      "Unavailable",
      "the cluster cannot be reached",
      {},
      { "Retry-After": "5" },
    );
  }
  if (path === "/v1/me") return void send(req, res, 200, state.me);
  const needed = "platform:agents.read";
  if (!state.me.permissions.includes(needed)) {
    return void problem(req, res, 403, "forbidden", "Forbidden", `it needs ${needed}`, {
      permission: needed,
    });
  }
  send(req, res, 200, { agents: state.agents });
}
