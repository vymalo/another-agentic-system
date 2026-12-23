/*
 * A stand-in for the Platform API (`GET /v1/me` and the reads of `/v1/agents` and the shared kinds), served by the mock on its own origin and reached
 * through the static server, as a deployment's edge sends `/v1/*`. The shapes are the web's hand-written ones
 * (`lib/platform/types.ts`), and `platform.test.ts` checks the answers against `platform-openapi.json`, a part of the
 * API's OpenAPI document. A test sets what a session sees with `POST /__mock/platform`.
 */
import type http from "node:http";
import { encode } from "cborg";
import type {
  AgentDetail,
  AgentEvent,
  AgentSummary,
  Condition,
  Me,
  RevisionSummary,
  SharedObject,
} from "../src/lib/platform/types";
import { PLATFORM_SHARED, SHARED_MEMBERS, SHARED_WHAT } from "./platform-shared";

export type PlatformState = {
  me: Me;
  agents: AgentSummary[];
  /** The objects of each shared kind, by the path's collection. */
  shared: Record<string, SharedObject[]>;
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

/** A form of the agent as the API writes one: the read screens draw none of it. */
const viewOf = (agent: AgentSummary) => ({
  deployment: {
    a2aBearer: { key: "AGENT_TOKEN", name: "agent-a2a" },
    allowFrom: [],
    coder: { allowedRepoHosts: [], gitAuthor: null, githubApiUrl: null },
    githubMcp: null,
    resources: null,
    security: { fsGroup: 10001, runAsGroup: 10001, runAsUser: 10001 },
    store: { cnpg: { instances: 1, storage: { size: "5Gi" } } },
    volumes: [],
  },
  form: {
    agent: { files: {}, kind: "folder" },
    allowInsecureHttp: false,
    audience: agent.audience,
    description: agent.description,
    image: null,
    model: { endpoint: "gateway", model: "a-model" },
    name: agent.name,
    suspend: agent.suspend,
    tags: agent.tags,
    title: agent.title ?? agent.name,
    toolServers: [],
  },
});

/** The agent as `GET /v1/agents/{name}` answers it. An agent GitOps manages here has a part no form says. */
export function detailOf(agent: AgentSummary): AgentDetail {
  return {
    ...agent,
    status: {
      conditions: agent.conditions,
      ...(agent.state === "ready"
        ? { endpoints: { a2a: `http://${agent.name}.agents.svc:8080` } }
        : {}),
    },
    configStatus: { observedGeneration: 1 },
    representation:
      agent.managedBy === "gitops"
        ? {
            yamlOnly: [
              { object: "AgentService", path: "spec.placement", reason: "no form says it" },
            ],
          }
        : { form: viewOf(agent) },
  };
}

const event = (type: string, reason: string, message: string, name: string): AgentEvent => ({
  type,
  reason,
  message,
  object: { kind: "Pod", name: `${name}-0` },
  by: "name",
  count: 3,
  firstSeen: "2026-11-14T10:00:05Z",
  lastSeen: "2026-11-14T10:07:41Z",
});

const eventsOf = (agent: AgentSummary): AgentEvent[] =>
  agent.state === "ready" || agent.state === "suspended"
    ? []
    : [
        event("Warning", "BackOff", "Back-off restarting the failed container", agent.name),
        event("Normal", "Scheduled", "Assigned the pod to a node", agent.name),
      ];

/** Only `chat` has release channels here. */
const revisionsOf = (name: string): RevisionSummary[] =>
  name !== "chat"
    ? []
    : [2, 1].map((number) => ({
        name: `${name}-r${number}`,
        number,
        service: name,
        configRef: name,
        digest: `sha256:${String(number).repeat(64)}`,
        harness: "adam-rs",
        image: "registry.example/agent:1",
        conditions: [
          {
            ...condition("Reproducible", true, "the recorded config gives the recorded digest"),
            reason: "Reproduced",
          },
        ],
      }));

const yamlOf = (name: string) =>
  `apiVersion: agents.vymalo.com/v1alpha1
kind: AgentService
metadata:
  name: ${name}
spec:
  configRef:
    name: ${name}
`;

export const newPlatformState = (): PlatformState => ({
  me: { permissions: ["platform:agents.read"] },
  agents: structuredClone(PLATFORM_AGENTS),
  shared: structuredClone(PLATFORM_SHARED),
  fail: null,
});

/** `POST /__mock/platform`: the members given replace the session's. */
export function configurePlatform(state: PlatformState, body: unknown): void {
  const next = (body ?? {}) as Partial<PlatformState> & { permissions?: string[] };
  if (next.permissions) state.me = { permissions: next.permissions };
  if (next.agents) state.agents = next.agents;
  if (next.shared) state.shared = { ...state.shared, ...next.shared };
  if (next.fail !== undefined) state.fail = next.fail;
}

/**
 * The Platform API's reading of `Accept`: the first entry it knows wins, one with `q=0` is skipped, no header is
 * JSON, and a header that lists only other types is `null` (406). A YAML answer is left as it is either way.
 */
function accepted(header: string | undefined): "json" | "cbor" | null {
  let any = false;
  for (const entry of (header ?? "").split(",")) {
    const [type = "", ...params] = entry.split(";").map((part) => part.trim().toLowerCase());
    if (!type) continue;
    any = true;
    if (params.some((p) => p.startsWith("q=") && Number(p.slice(2)) <= 0)) continue;
    if (type === "application/cbor") return "cbor";
    if (["application/json", "application/problem+json", "application/*", "*/*"].includes(type)) {
      return "json";
    }
  }
  return any ? null : "json";
}

function send(
  req: http.IncomingMessage,
  res: http.ServerResponse,
  status: number,
  value: unknown,
  headers: Record<string, string> = {},
) {
  const cbor = accepted(req.headers.accept) === "cbor";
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
  // the real order: what is accepted, then the route, then the method, and only then the token
  if (accepted(req.headers.accept) === null) {
    const detail = "the answer is application/json or application/cbor";
    return void problem(req, res, 406, "not-acceptable", "Not acceptable", detail);
  }
  const one = /^\/v1\/agents\/([^/]+)(\/events|\/revisions|\/yaml)?$/.exec(path);
  const [, collection = "", item] = /^\/v1\/([a-z-]+)(?:\/([^/]+))?$/.exec(path) ?? [];
  const kind = Object.hasOwn(SHARED_MEMBERS, collection) ? collection : undefined;
  if (path !== "/v1/me" && path !== "/v1/agents" && !one && !kind) {
    return void problem(req, res, 404, "no-such-route", "No such route", "not a route of this API");
  }
  if (req.method !== "GET") {
    // `PUT` and `DELETE` of an object exist there; the mock holds the reads only
    const allow = (one && !one[2]) || (kind && item) ? "GET, PUT, DELETE" : "GET";
    return void problem(
      req,
      res,
      405,
      "method-not-allowed",
      "Method not allowed",
      "read only",
      {},
      { Allow: allow },
    );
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
  if (kind) {
    // not paginated: the whole namespace, in one answer
    const objects = state.shared[kind] ?? [];
    const member = SHARED_MEMBERS[kind] ?? kind;
    if (item === undefined) return void send(req, res, 200, { [member]: objects });
    const object = objects.find((o) => o.name === item);
    if (!object) {
      const detail = `there is no ${SHARED_WHAT[kind]} named ${item}`;
      return void problem(req, res, 404, "not-found", "Not found", detail);
    }
    return void send(req, res, 200, object, { ETag: '"1"' });
  }
  if (!one) return void send(req, res, 200, { agents: state.agents });
  const [, name = "", part] = one;
  const agent = state.agents.find((a) => a.name === name);
  if (!agent) {
    return void problem(req, res, 404, "not-found", "Not found", "there is no such object");
  }
  if (part === "/events") {
    return void send(req, res, 200, { events: eventsOf(agent), incomplete: false });
  }
  if (part === "/revisions") return void send(req, res, 200, { revisions: revisionsOf(name) });
  if (part === "/yaml") {
    res.writeHead(200, {
      "Content-Type": "application/yaml",
      "Cache-Control": "no-store",
      ETag: '"1"',
    });
    return void res.end(yamlOf(name));
  }
  send(req, res, 200, detailOf(agent), { ETag: '"1"' });
}
