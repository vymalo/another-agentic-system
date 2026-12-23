/*
 * The mock's `PUT` and `DELETE` of one agent, in the order the Platform API decides them. An accepted save is
 * `saving` until a test lets "the operator" act (`POST /__mock/platform` with `act`), as in a cluster.
 */
import type http from "node:http";
import { decode } from "cborg";
import { namesAgentSecret } from "../src/features/admin/lib/agents";
import type { AgentSummary } from "../src/lib/platform/types";
import { detailOf, etagOf, type PlatformState, type Problem, problem, send } from "./platform";

/** The members `AgentForm` has: a body with another is no form (`deny_unknown_fields`). */
const MEMBERS = [
  "name title description tags owner account suspend model toolServers allowInsecureHttp image",
  "environment securityProfile toolUniverse policy audience maxParallelToolCalls sessions a2aPush",
  "a2aCardSigning uploadsInlineMaxBytes idleTimeout agent",
].flatMap((line) => line.split(" "));

const bump = (state: PlatformState, at: string) => {
  state.versions[at] = (state.versions[at] ?? 1) + 1;
};

/** The operator acts on what was saved. */
export function operate(state: PlatformState, name: string): void {
  const found = state.agents.find((a) => a.name === name);
  if (!found) return;
  if (found.deleting) state.agents = state.agents.filter((a) => a !== found);
  else found.state = found.suspend ? "suspended" : "ready";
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
  if (typeof match !== "string") {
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
  state.forms[name] = form;
  const audience = (form.audience as string[] | undefined) ?? null;
  Object.assign(found, { suspend: form.suspend === true, state: "saving", audience });
  bump(state, at);
  send(req, res, 200, detailOf(found, form), { ETag: etagOf(state, at) });
}
