/*
 * The mock's `PUT` and `DELETE` of one agent, in the order the Platform API decides them. An accepted save is
 * `saving` until a test lets "the operator" act (`POST /__mock/platform` with `act`), as in a cluster.
 */
import type http from "node:http";
import { isDeepStrictEqual } from "node:util";
import { decode } from "cborg";
import { namesAgentSecret } from "../src/features/admin/lib/agents";
import type { AgentSummary, Condition, FieldError } from "../src/lib/platform/types";
import { detailOf, etagOf, type PlatformState, type Problem, problem, send } from "./platform";

type Pick = { secret?: string; key?: string };

/** The members `AgentForm` has: a body with another is no form (`deny_unknown_fields`). */
const MEMBERS = [
  "name title description tags owner account suspend model toolServers allowInsecureHttp image",
  "environment securityProfile toolUniverse policy audience maxParallelToolCalls sessions a2aPush",
  "a2aCardSigning uploadsInlineMaxBytes idleTimeout agent",
].flatMap((line) => line.split(" "));

const bump = (state: PlatformState, at: string) => {
  state.versions[at] = (state.versions[at] ?? 1) + 1;
};

/** A few of the API's rules for a coder, at the fields it names. */
function check(form: Record<string, unknown>, state: PlatformState): FieldError[] {
  const coder = form.agent as
    | {
        kind?: string;
        github?: { appId?: string; privateKey?: Pick; owners?: string[] };
        files?: Record<string, string>;
        image?: string;
      }
    | undefined;
  if (coder?.kind === undefined) return [];
  const errors: FieldError[] = [];
  const add = (field: string, message: string) => errors.push({ field, message });
  if (!/^[a-z][a-z0-9-]{0,38}[a-z0-9]$/.test(String(form.name)))
    add("name", "is 2 to 40 characters");
  if (!String(form.title ?? "").trim()) add("title", "is 1 to 80 characters");
  if (coder.kind === "a2a") {
    if (!/[:@]/.test(coder.image ?? "")) add("agent.image", "name a tag or a digest");
    return errors;
  }
  const model = form.model as { endpoint?: string; model?: string } | undefined;
  if (!model?.endpoint) add("model.endpoint", "name a model endpoint");
  if (!model?.model) add("model.model", "name a model alias");
  if (coder.kind === "folder") {
    const paths = Object.keys(coder.files ?? {});
    for (const path of paths.filter((p) => p === "mcp.json" || p.endsWith("/mcp.json"))) {
      add(`agent.files[${path}]`, "is not part of the folder");
    }
    if (!paths.includes("instructions.md")) add("agent.files", "no instructions.md");
    return errors;
  }
  if (!coder.github?.appId) add("agent.github.appId", "name the GitHub App's id");
  const key = coder.github?.privateKey;
  const offered = state.secretKeys.some(
    (o) => o.secret === key?.secret && (o.key === null ? Boolean(key?.key) : o.key === key?.key),
  );
  if (!offered) add("agent.github.privateKey", "is not an offered Secret key");
  const owners = coder.github?.owners ?? [];
  if (owners.length === 0) add("agent.github.owners", "name at least one GitHub owner");
  owners.forEach((owner, i) => {
    if (!/^[A-Za-z0-9][A-Za-z0-9-]{0,38}$/.test(owner)) {
      add(`agent.github.owners[${i}]`, "is a GitHub login");
    }
  });
  return errors;
}

/** The shared objects a form names: each there, and never beside what it stands for. */
function checkShared(form: Record<string, unknown>, state: PlatformState): FieldError[] {
  const tools = (form.toolServers as string[] | undefined)?.length || form.allowInsecureHttp;
  const rows: [field: string, collection: string, beside: unknown][] = [
    ["environment", "environments", form.image != null && "`image`"],
    ["securityProfile", "security-profiles", false],
    ["toolUniverse", "tool-universes", tools && "`toolServers` and `allowInsecureHttp`"],
    // an empty list is a list: the API refuses it too
    ["policy", "policies", form.audience != null && "`audience`"],
  ];
  return rows.flatMap(([field, collection, beside]) => {
    const name = form[field];
    if (name == null) return [];
    const a2a = (form.agent as { kind?: string } | undefined)?.kind === "a2a";
    if (a2a && field === "toolUniverse") {
      return [{ field, message: "an A2A image gets no tools from the platform" }];
    }
    if (beside) return [{ field, message: `is exclusive with ${beside}: set one` }];
    const there = state.shared[collection]?.find((o) => o.name === name);
    if (!there) return [{ field, message: "names an object that is not there" }];
    const held = "form" in there.representation ? there.representation.form : {};
    const { image, cache, volumes, audienceTokens } = held as Record<string, unknown>;
    const some = (list: unknown) => Array.isArray(list) && list.length > 0;
    const unfit = image || cache || some(volumes) || some(audienceTokens);
    return a2a && field === "environment" && unfit
      ? [
          {
            field,
            message: "an A2A image takes no image, cache, volumes or service account tokens",
          },
        ]
      : [];
  });
}

const invalid = (refuse: Problem, errors: FieldError[]) =>
  refuse(422, "validation", "The form is not valid", "the form is not valid", { errors });

/** The condition of a blocked agent that is not true. */
const not = (type: string, reason: string, message: string): Condition => ({
  type,
  status: "False",
  reason,
  message,
  lastTransitionTime: "2026-11-14T10:00:00Z",
});

/** The operator acts on what was saved. Settings it refuses block the agent, and `suspend` still stops it. */
export function operate(state: PlatformState, name: string): void {
  const found = state.agents.find((a) => a.name === name);
  if (!found) return;
  if (found.deleting) state.agents = state.agents.filter((a) => a !== found);
  else {
    const form = state.forms[name];
    const [refused] = form ? [...check(form, state), ...checkShared(form, state)] : [];
    if (refused) {
      const why = `${refused.field}: ${refused.message}`;
      found.state = "blocked";
      found.conditions = [
        not("Ready", "ConfigInvalid", why),
        not("ConfigResolved", "ConfigInvalid", why),
        ...(found.suspend ? [not("RuntimeReady", "Suspended", "scaled to zero on purpose")] : []),
      ];
    } else found.state = found.suspend ? "suspended" : "ready";
  }
  bump(state, `agents/${name}`);
}

export async function writeAgent(
  req: http.IncomingMessage,
  res: http.ServerResponse,
  state: PlatformState,
  name: string,
): Promise<void> {
  const refuse: Problem = (...args) => problem(req, res, ...args);
  const chunks: Buffer[] = [];
  for await (const chunk of req) chunks.push(chunk as Buffer);
  const forbidden = (permission: string) =>
    refuse(403, "forbidden", "Forbidden", `this needs the permission ${permission}`, {
      permission,
    });
  if (!state.me.permissions.includes("platform:agents.write")) {
    return forbidden("platform:agents.write");
  }
  const match = req.headers["if-match"];
  const create = req.method === "PUT" && req.headers["if-none-match"] === "*";
  if (!create && typeof match !== "string") {
    const detail = "a write is conditional: send If-Match";
    return refuse(428, "precondition-required", "A precondition is required", detail);
  }
  let form: Record<string, unknown> | undefined;
  if (req.method === "PUT") {
    try {
      const body = Buffer.concat(chunks);
      form =
        req.headers["content-type"] === "application/cbor"
          ? decode(body)
          : JSON.parse(body.toString());
    } catch {
      form = undefined;
    }
    if (!form || Object.keys(form).some((k) => !MEMBERS.includes(k))) {
      return refuse(400, "invalid-body", "The body is not a form", "the body is not a form");
    }
    if (namesAgentSecret(form) && !state.me.permissions.includes("platform:secrets.pick")) {
      return forbidden("platform:secrets.pick");
    }
    const audience = (form.audience ?? []) as string[];
    const bad = audience.findIndex((value) => !/^[!-~]{1,64}$/.test(value));
    if (bad >= 0 || (audience.includes("*") && audience.length > 1)) {
      const error =
        bad >= 0
          ? { field: `audience[${bad}]`, message: "is 1 to 64 visible ASCII characters" }
          : { field: "audience", message: "`*` admits everyone and is only allowed alone" };
      return refuse(422, "validation", "The form is not valid", "1 field is not valid", {
        errors: [error],
      });
    }
    if (form.name !== name) {
      return refuse(422, "validation", "The form is not valid", "1 field is not valid", {
        errors: [{ field: "name", message: "is the name in the path" }],
      });
    }
  }
  const found: AgentSummary | undefined = state.agents.find((a) => a.name === name);
  const errors = form ? [...check(form, state), ...checkShared(form, state)] : [];
  if (create) {
    if (found) {
      return refuse(409, "already-exists", "Already exists", `agent ${name} already exists`);
    }
    if (errors.length > 0) return invalid(refuse, errors);
  }
  if (create && form) {
    const made: AgentSummary = {
      name,
      title: String(form.title),
      description: (form.description ?? null) as string | null,
      configDigest: null,
      kind: (form.agent as { kind: AgentSummary["kind"] }).kind,
      state: "saving",
      suspend: false,
      deleting: false,
      managedBy: "dashboard",
      tags: (form.tags ?? []) as string[],
      audience: (form.audience ?? null) as string[] | null,
      conditions: [],
    };
    state.agents = [...state.agents, made];
    state.forms[name] = form;
    return send(req, res, 201, detailOf(made, form), {
      ETag: etagOf(state, `agents/${name}`),
      Location: `/v1/agents/${name}`,
    });
  }
  if (!found) {
    return refuse(404, "not-found", "Not found", `there is no agent named ${name}`);
  }
  if (found.managedBy === "gitops") {
    const detail = `agent ${name} is managed by GitOps: it is read-only here`;
    return refuse(409, "managed-by-gitops", "Managed by GitOps", detail);
  }
  if (form && found.deleting) {
    return refuse(409, "deleting", "Being deleted", `agent ${name} is being deleted`);
  }
  const at = `agents/${name}`;
  if (match !== etagOf(state, at)) {
    return refuse(412, "stale", "The object changed", "read it again");
  }
  if (!form) {
    if (!state.slowDelete) {
      state.agents = state.agents.filter((a) => a !== found);
      res.writeHead(204, { "Cache-Control": "no-store" });
      return void res.end();
    }
    Object.assign(found, { state: "deleting", deleting: true });
    bump(state, at);
    return send(req, res, 202, found, { ETag: etagOf(state, at) });
  }
  // a save that only turns `suspend` on is not validated: an agent with refused settings can then be stopped
  const view = detailOf(found, state.forms[name]).representation;
  const stored = "form" in view ? (view.form.form as Record<string, unknown>) : {};
  const stops = stored.suspend === false && isDeepStrictEqual(form, { ...stored, suspend: true });
  if (errors.length > 0 && !stops) return invalid(refuse, errors);
  state.forms[name] = form;
  if (typeof form.title === "string") found.title = form.title;
  const audience = (form.audience as string[] | undefined) ?? null;
  Object.assign(found, { suspend: form.suspend === true, state: "saving", audience });
  bump(state, at);
  send(req, res, 200, detailOf(found, form), { ETag: etagOf(state, at) });
}
