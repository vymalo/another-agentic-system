/*
 * A stand-in for the Platform API (`GET /v1/me` and the reads of `/v1/agents` and the shared kinds), served by the mock on its own origin and reached
 * through the static server, as a deployment's edge sends `/v1/*`. The shapes are the web's hand-written ones
 * (`lib/platform/types.ts`), and `platform.test.ts` checks the answers against `platform-openapi.json`, a part of the
 * API's OpenAPI document. A test sets what a session sees with `POST /__mock/platform`.
 */
import type http from "node:http";
import { decode, encode } from "cborg";
import type {
  AgentDetail,
  AgentEvent,
  AgentSummary,
  Condition,
  Info,
  Me,
  OfferedSecret,
  RevisionSummary,
  SharedObject,
} from "../src/lib/platform/types";
import { operate, writeAgent } from "./platform-agents";
import { PLATFORM_SHARED, SHARED_MEMBERS, SHARED_WHAT } from "./platform-shared";
import { OFFER_LABEL, SECRET_KEYS, validate, WRITABLE, type Writable } from "./platform-write";

export type PlatformState = {
  me: Me;
  agents: AgentSummary[];
  /** The objects of each shared kind, by the path's collection. */
  shared: Record<string, SharedObject[]>;
  /** How often each object was written, by `<collection>/<name>`: its ETag. */
  versions: Record<string, number>;
  /** The forms of the agents that were written, by name: what a `GET` answers after. */
  forms: Record<string, Record<string, unknown>>;
  /** The operator has not released a deleted agent yet: `DELETE` answers 202. */
  slowDelete: boolean;
  /** The keys `GET /v1/secret-keys` offers. */
  secretKeys: OfferedSecret[];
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

/** The form of a coder, with a member the page does not draw. */
const CODER = {
  model: { endpoint: "gateway", model: "a-model", contextWindow: 200000 },
  toolServers: ["search"],
  agent: {
    kind: "coder",
    github: {
      appId: "Iv1.mock",
      privateKey: { secret: "vault", key: "github-app" },
      owners: ["example"],
    },
    createRepoOwners: [],
    workers: null,
    prDraft: null,
    opencodeModel: null,
  },
};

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
    agent: { files: { "instructions.md": "Answer briefly.\n" }, kind: "folder" },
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
    ...(agent.kind === "coder" ? structuredClone(CODER) : {}),
  },
});

/** The agent as `GET /v1/agents/{name}` answers it. An agent GitOps manages here has a part no form says. */
export function detailOf(agent: AgentSummary, saved?: Record<string, unknown>): AgentDetail {
  const view = viewOf(agent);
  const stopped =
    agent.state === "blocked" &&
    agent.conditions.some((c) => c.type === "RuntimeReady" && c.reason === "Suspended");
  return {
    ...agent,
    status: {
      conditions: agent.conditions,
      ...(agent.state === "ready"
        ? { endpoints: { a2a: `http://${agent.name}.agents.svc:8080` } }
        : {}),
      ...(stopped ? { runtime: { phase: "Suspended", replicas: 0 } } : {}),
    },
    configStatus: { observedGeneration: 1 },
    representation:
      agent.managedBy === "gitops"
        ? {
            yamlOnly: [
              { object: "AgentService", path: "spec.placement", reason: "no form says it" },
            ],
          }
        : { form: saved ? { ...view, form: saved } : view },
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

/** `GET /v1/info` of a deployment that lets a coder have run pods and any access tier. A Secret by name only. */
export const PLATFORM_INFO: Info = {
  version: "0.1.0",
  namespace: "another-agentic-system",
  offerLabel: OFFER_LABEL,
  defaults: {
    a2a: { resources: null },
    a2aBearer: { key: "AGENT_TOKEN", name: "agent-a2a" },
    allowFrom: [],
    allowedImageRegistries: null,
    coder: {
      allowedRepoHosts: ["github.com"],
      gitAuthor: null,
      githubApiUrl: null,
      githubMcp: null,
      resources: null,
      workVolume: null,
    },
    folder: { resources: null },
    maxAccessTier: "bypass",
    namespace: "another-agentic-system",
    offerLabel: OFFER_LABEL,
    runPodSizeClasses: ["standard"],
    security: { fsGroup: 10001, runAsGroup: 10001, runAsUser: 10001 },
    store: { cnpg: { instances: 1, storage: { size: "5Gi" } } },
  },
  runPodSizeClasses: ["standard"],
  reasoningEfforts: ["none", "minimal", "low", "medium", "high", "xhigh", "max"],
  limits: { maxBodyBytes: 2097152 },
};

export const newPlatformState = (): PlatformState => ({
  me: { permissions: ["platform:agents.read"] },
  agents: structuredClone(PLATFORM_AGENTS),
  shared: structuredClone(PLATFORM_SHARED),
  versions: {},
  forms: {},
  slowDelete: false,
  secretKeys: structuredClone(SECRET_KEYS),
  fail: null,
});

const bump = (state: PlatformState, at: string) => {
  state.versions[at] = (state.versions[at] ?? 1) + 1;
};
export const etagOf = (state: PlatformState, at: string) => `"${at}.${state.versions[at] ?? 1}"`;

/**
 * The operator writes a status. An agent's tag moves with it, as the platform's does (it is made of the two
 * objects' `resourceVersion`); the form, who manages it and whether it is being deleted stay.
 */
function writeStatus(state: PlatformState, at: string) {
  const [collection = "", name = ""] = at.split("/");
  const agent = collection === "agents" ? state.agents.find((a) => a.name === name) : undefined;
  if (agent) {
    const seen = {
      type: "Observed",
      status: "True" as const,
      reason: "Observed",
      message: `status write ${state.versions[at] ?? 1}`,
      lastTransitionTime: "2026-11-14T10:00:00Z",
    };
    agent.conditions = [...agent.conditions.filter((c) => c.type !== seen.type), seen];
  }
  bump(state, at);
}

/** `POST /__mock/platform`: the members given replace the session's. */
export function configurePlatform(state: PlatformState, body: unknown): void {
  const next = (body ?? {}) as Partial<PlatformState> & { permissions?: string[] };
  if (next.permissions) state.me = { permissions: next.permissions };
  if (next.agents) state.agents = next.agents;
  if (next.shared) state.shared = { ...state.shared, ...next.shared };
  if (next.fail !== undefined) state.fail = next.fail;
  if (next.slowDelete !== undefined) state.slowDelete = next.slowDelete;
  const { act } = next as { act?: string };
  if (act) operate(state, act);
  const { touch, change } = next as { touch?: string; change?: { at: string; form: object } };
  // the version moves and what the object says does not (a shared kind's real tag ignores its status)
  if (touch) writeStatus(state, touch);
  // somebody else saved
  if (change) {
    const [collection = "", name = ""] = change.at.split("/");
    const agent = collection === "agents" ? state.agents.find((a) => a.name === name) : undefined;
    if (agent) {
      const view = detailOf(agent, state.forms[name]).representation;
      const form = "form" in view ? (view.form.form as Record<string, unknown>) : {};
      state.forms[name] = { ...form, ...change.form };
      agent.audience = (state.forms[name].audience as string[] | undefined) ?? null;
      bump(state, change.at);
    }
    const found = state.shared[collection]?.find((o) => o.name === name);
    if (found && "form" in found.representation) {
      Object.assign(found.representation.form, change.form);
      bump(state, change.at);
    }
  }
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

export function send(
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

/** A refusal, without the request and the answer. */
export type Problem = (
  status: number,
  slug: string,
  title: string,
  detail: string,
  extra?: Record<string, unknown>,
) => void;

export const problem = (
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

const forbidden = (req: http.IncomingMessage, res: http.ServerResponse, permission: string) =>
  problem(req, res, 403, "forbidden", "Forbidden", `this needs the permission ${permission}`, {
    permission,
  });

/** `PUT` or `DELETE` of an object, in the order the API decides it. */
async function write(
  req: http.IncomingMessage,
  res: http.ServerResponse,
  state: PlatformState,
  collection: string,
  name: string,
) {
  const refuse = (
    status: number,
    slug: string,
    title: string,
    detail: string,
    extra: Record<string, unknown> = {},
  ) => problem(req, res, status, slug, title, detail, extra);
  const chunks: Buffer[] = [];
  for await (const chunk of req) chunks.push(chunk as Buffer);
  const kind = WRITABLE[collection] as Writable;
  const what = SHARED_WHAT[collection] ?? collection;
  const needed = kind.permission;
  if (!state.me.permissions.includes(needed)) return void forbidden(req, res, needed);
  const match = req.headers["if-match"];
  if (req.method === "DELETE") {
    if (typeof match !== "string") {
      const detail = "a delete is conditional: send If-Match";
      return void refuse(428, "precondition-required", "A precondition is required", detail);
    }
    return void remove(req, res, state, collection, name, match);
  }
  const type = String(req.headers["content-type"] ?? "").split(";")[0];
  if (type !== "application/cbor" && type !== "application/json") {
    const detail = "send the form as application/json";
    return void refuse(415, "unsupported-media-type", "Unsupported media type", detail);
  }
  const create = req.headers["if-none-match"] === "*";
  if (!create && typeof match !== "string") {
    const detail = "a write is conditional: send If-None-Match: * or If-Match";
    return void refuse(428, "precondition-required", "A precondition is required", detail);
  }
  let form: Record<string, unknown>;
  try {
    const body = Buffer.concat(chunks);
    form = type === "application/cbor" ? decode(body) : JSON.parse(body.toString());
  } catch {
    return void refuse(400, "invalid-body", "The body is not a form", "the body is not a form");
  }
  const known = ["name", ...(kind.untitled ? [] : ["title"]), ...kind.members];
  const unknown = Object.keys(form).find((k) => !known.includes(k));
  if (unknown) {
    const detail = `the form has no member ${unknown}`;
    return void refuse(400, "invalid-body", "The body is not a form", detail);
  }
  const picks = kind.picks(form);
  if (picks.length > 0 && !state.me.permissions.includes("platform:secrets.pick")) {
    return void forbidden(req, res, "platform:secrets.pick");
  }
  const invalid = (errors: { field: string; message: string }[]) => {
    const detail =
      errors.length === 1 ? "1 field is not valid" : `${errors.length} fields are not valid`;
    refuse(422, "validation", "The form is not valid", detail, { errors });
  };
  if (form.name !== name) {
    return void invalid([{ field: "name", message: "is the name in the path" }]);
  }
  const objects = state.shared[collection] ?? [];
  const current = objects.find((o) => o.name === name);
  const at = `${collection}/${name}`;
  if (!create) {
    if (!current)
      return void refuse(404, "not-found", "Not found", `there is no ${what} named ${name}`);
    if (current.managedBy === "gitops") {
      const detail = `${what} ${name} is managed by GitOps: it is read-only here`;
      return void refuse(409, "managed-by-gitops", "Managed by GitOps", detail);
    }
    if (current.deleting) {
      return void refuse(409, "deleting", "Being deleted", `${what} ${name} is being deleted`);
    }
    if (match !== etagOf(state, at)) {
      return void refuse(412, "stale", "The object changed", "read it again");
    }
    if (!("form" in current.representation)) {
      return void refuse(409, "yaml-only", "No form can save this object", "change it as YAML", {
        reasons: current.representation.yamlOnly,
      });
    }
  }
  const errors = validate(kind, form, state.secretKeys);
  if (errors.length > 0) return void invalid(errors);
  if (create && current) {
    return void refuse(409, "already-exists", "Already exists", `${what} ${name} already exists`);
  }
  // `breaks-agents`: an agent asks for an alias or a tool the change takes away
  const usedBy = current?.usedBy ?? [];
  const emptied = Array.isArray(form.models) && form.models.length === 0;
  const missing = Array.isArray(form.tools) && form.tools.includes("missing");
  if (usedBy.length > 0 && (emptied || missing)) {
    const detail = "agents that name this object would be refused after this change";
    return void refuse(
      409,
      "breaks-agents",
      "The change breaks agents that use the object",
      detail,
      {
        agentCount: usedBy.length,
        agents: usedBy,
        errors: [
          emptied
            ? { field: "model.model", message: "is not offered by the endpoint" }
            : { field: "toolServers[0]", message: "asks for a tool that is not offered" },
        ],
      },
    );
  }
  const object: SharedObject = {
    ...(current ?? { managedBy: "dashboard", deleting: false, usedBy: [], usedByCount: 0 }),
    name,
    title: kind.untitled ? null : String(form.title),
    representation: { form },
  };
  state.shared[collection] = current
    ? objects.map((o) => (o === current ? object : o))
    : [...objects, object];
  bump(state, at);
  send(req, res, create ? 201 : 200, object, {
    ETag: etagOf(state, at),
    ...(create ? { Location: `/v1/${collection}/${name}` } : {}),
  });
}

function remove(
  req: http.IncomingMessage,
  res: http.ServerResponse,
  state: PlatformState,
  collection: string,
  name: string,
  match: string,
) {
  const what = SHARED_WHAT[collection] ?? collection;
  const objects = state.shared[collection] ?? [];
  const current = objects.find((o) => o.name === name);
  const refuse = (status: number, slug: string, title: string, detail: string, extra = {}) =>
    problem(req, res, status, slug, title, detail, extra);
  if (!current) return refuse(404, "not-found", "Not found", `there is no ${what} named ${name}`);
  if (current.managedBy === "gitops") {
    const detail = `${what} ${name} is managed by GitOps: it is read-only here`;
    return refuse(409, "managed-by-gitops", "Managed by GitOps", detail);
  }
  if (match !== etagOf(state, `${collection}/${name}`)) {
    return refuse(412, "stale", "The object changed", "read it again");
  }
  // a universe is also used by the universes that build on it, which the answer lists with the agents
  const extending = objects.filter(
    (o) =>
      collection === "tool-universes" &&
      "form" in o.representation &&
      ((o.representation.form.extends ?? []) as string[]).includes(name),
  );
  const used = [...current.usedBy, ...extending.map((o) => o.name)].sort();
  if (used.length > 0) {
    const detail = `${what} ${name} is still used by ${used.join(", ")}`;
    return refuse(409, "referenced", "Still in use", detail, {
      agentCount: used.length,
      agents: used,
    });
  }
  state.shared[collection] = objects.filter((o) => o !== current);
  res.writeHead(204, { "Cache-Control": "no-store" });
  res.end();
}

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
  const picking = path === "/v1/secret-keys";
  const info = path === "/v1/info";
  if (path !== "/v1/me" && path !== "/v1/agents" && !picking && !info && !one && !kind) {
    return void problem(req, res, 404, "no-such-route", "No such route", "not a route of this API");
  }
  const agentItem = one && !one[2] ? one[1] : undefined;
  const writable =
    (kind !== undefined && kind in WRITABLE && item !== undefined) || agentItem !== undefined;
  if (req.method !== "GET" && !(writable && (req.method === "PUT" || req.method === "DELETE"))) {
    // `PUT` and `DELETE` of an object exist there; the mock writes agents and the kinds of `platform-write.ts` only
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
  if (path === "/v1/secret-keys") {
    if (!state.me.permissions.includes("platform:secrets.pick")) {
      return void forbidden(req, res, "platform:secrets.pick");
    }
    return void send(req, res, 200, { offerLabel: OFFER_LABEL, keys: state.secretKeys });
  }
  if (agentItem !== undefined && req.method !== "GET") {
    return void writeAgent(req, res, state, agentItem);
  }
  if (kind && item !== undefined && req.method !== "GET") {
    return void write(req, res, state, kind, item);
  }
  const needed = "platform:agents.read";
  if (!state.me.permissions.includes(needed)) return void forbidden(req, res, needed);
  if (info) return void send(req, res, 200, PLATFORM_INFO);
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
    return void send(req, res, 200, object, { ETag: etagOf(state, `${kind}/${item}`) });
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
  send(req, res, 200, detailOf(agent, state.forms[name]), {
    ETag: etagOf(state, `agents/${name}`),
  });
}
