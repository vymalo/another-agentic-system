/*
 * The mock of the Platform API against that API's own OpenAPI document (`platform-openapi.json`, a part of it, with
 * the commit it was read at), so that the mock cannot drift: every answer a test can get is checked, in JSON and CBOR.
 */

import { readFileSync } from "node:fs";
import http from "node:http";
import type { AddressInfo } from "node:net";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";
import { decode, encode } from "cborg";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { SHARED_KINDS } from "../src/features/admin/lib/kinds";
import { platformGetYaml } from "../src/lib/platform/client";
import { setRuntimeConfig } from "../src/lib/runtime-config";
import { PLATFORM_AGENTS } from "./platform";
import { PLATFORM_SHARED, SHARED_MEMBERS } from "./platform-shared";
import { createMockServer } from "./server";

const spec = JSON.parse(readFileSync(new URL("./platform-openapi.json", import.meta.url), "utf8"));
const interop = <T>(m: T): T => (m as { default?: T }).default ?? m;
const ajv = new (interop(Ajv2020))({ strict: false, allErrors: true });
interop(addFormats)(ajv);
ajv.addSchema(spec, "platform");

const pointer = (part: string) => part.replaceAll("~", "~0").replaceAll("/", "~1");

/** The body against the schema the document gives this path, status and media type. */
function check(path: string, status: number, type: string, body: unknown, method = "get") {
  let response = spec.paths[path][method].responses[String(status)];
  let at = `platform#/paths/${pointer(path)}/${method}/responses/${status}`;
  expect(response, `${path} documents ${status}`).toBeDefined();
  if (response.$ref) {
    at = `platform${response.$ref}`;
    response = spec.components.responses[response.$ref.split("/").at(-1)];
  }
  expect(Object.keys(response.content)).toContain(type);
  const validate = ajv.getSchema(`${at}/content/${pointer(type)}/schema`);
  if (!validate) throw new Error(`no schema at ${at}`);
  expect(validate(body), JSON.stringify(validate.errors)).toBe(true);
}

let server: http.Server;
let origin = "";

beforeAll(async () => {
  server = createMockServer();
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  origin = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
});
afterAll(() => {
  server.close();
});

const set = (session: string, body: unknown) =>
  fetch(`${origin}/__mock/platform?session=${session}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });

async function get(path: string, session: string, accept = "application/cbor") {
  const res = await fetch(`${origin}${path}`, {
    headers: { Accept: accept, Cookie: `mock-registry=${session}` },
  });
  const type = res.headers.get("Content-Type") ?? "";
  const body =
    type === "application/cbor"
      ? decode(new Uint8Array(await res.arrayBuffer()))
      : await res.json();
  return { status: res.status, type, body, etag: res.headers.get("ETag") };
}

describe("the mock Platform API keeps to the OpenAPI document", () => {
  it.each(["application/cbor", "application/json"])(
    "answers /v1/me and /v1/agents in %s",
    async (accept) => {
      for (const path of ["/v1/me", "/v1/agents"]) {
        const answer = await get(path, "ok", accept);
        expect(answer.status).toBe(200);
        expect(answer.type).toBe(accept);
        check(path, 200, accept, answer.body);
      }
    },
  );

  it("answers an agent's detail, events and revisions as the document says", async () => {
    for (const { name } of PLATFORM_AGENTS) {
      for (const [path, part] of [
        ["/v1/agents/{name}", ""],
        ["/v1/agents/{name}/events", "/events"],
        ["/v1/agents/{name}/revisions", "/revisions"],
      ] as const) {
        const answer = await get(`/v1/agents/${name}${part}`, "ok");
        expect(answer.status, `${name}${part}`).toBe(200);
        check(path, 200, "application/cbor", answer.body);
      }
    }
    const yaml = await fetch(`${origin}/v1/agents/chat/yaml`, {
      headers: { Cookie: "mock-registry=ok" },
    });
    expect(yaml.headers.get("Content-Type")).toBe("application/yaml");
    expect(Object.keys(spec.paths["/v1/agents/{name}/yaml"].get.responses["200"].content)).toEqual([
      "application/yaml",
    ]);
    const missing = await get("/v1/agents/nobody", "ok");
    expect(missing.status).toBe(404);
    check("/v1/agents/{name}", 404, "application/cbor", missing.body);
  });

  it.each(Object.keys(SHARED_MEMBERS))(
    "answers /v1/%s, each of its objects and a missing one as the document says",
    async (kind) => {
      for (const accept of ["application/cbor", "application/json"]) {
        const list = await get(`/v1/${kind}`, "ok", accept);
        expect(list.status).toBe(200);
        check(`/v1/${kind}`, 200, accept, list.body);
      }
      expect(PLATFORM_SHARED[kind]?.length).toBeGreaterThan(0);
      for (const { name } of PLATFORM_SHARED[kind] ?? []) {
        const one = await get(`/v1/${kind}/${name}`, "ok");
        expect(one.status, name).toBe(200);
        check(`/v1/${kind}/{name}`, 200, "application/cbor", one.body);
      }
      const missing = await get(`/v1/${kind}/nobody`, "ok");
      expect(missing.status).toBe(404);
      check(`/v1/${kind}/{name}`, 404, "application/cbor", missing.body);
      await set("shared-poor", { permissions: [] });
      const refused = await get(`/v1/${kind}`, "shared-poor");
      expect(refused.status).toBe(403);
      check(`/v1/${kind}`, 403, "application/cbor", refused.body);
      await fetch(`${origin}/__mock/config?session=shared-gone&signedIn=false`, { method: "POST" });
      const signedOut = await get(`/v1/${kind}`, "shared-gone");
      expect(signedOut.status).toBe(401);
      check(`/v1/${kind}`, 401, "application/cbor", signedOut.body);
      const write = await fetch(`${origin}/v1/${kind}/x`, { method: "POST" });
      expect([write.status, write.headers.get("Allow")]).toEqual([405, "GET, PUT, DELETE"]);
    },
  );

  it("answers /v1/info as the document says, to who may read agents", async () => {
    for (const accept of ["application/cbor", "application/json"]) {
      const answer = await get("/v1/info", "ok", accept);
      expect(answer.status).toBe(200);
      check("/v1/info", 200, accept, answer.body);
    }
    await set("info-poor", { permissions: [] });
    const refused = await get("/v1/info", "info-poor");
    expect(refused.status).toBe(403);
    check("/v1/info", 403, "application/cbor", refused.body);
  });

  it("keeps the audience that was saved, and refuses one the API would", async () => {
    const all = ["platform:agents.read", "platform:agents.write", "platform:secrets.pick"];
    await set("access", { permissions: all });
    const read = await get("/v1/agents/builder", "access");
    const put = async (audience: string[], etag: string) => {
      const res = await fetch(`${origin}/v1/agents/builder`, {
        method: "PUT",
        headers: {
          Accept: "application/cbor",
          "Content-Type": "application/cbor",
          Cookie: "mock-registry=access",
          "If-Match": etag,
        },
        body: new Uint8Array(encode({ ...read.body.representation.form.form, audience })),
      });
      const answer = decode(new Uint8Array(await res.arrayBuffer()));
      check("/v1/agents/{name}", res.status, "application/cbor", answer, "put");
      return res;
    };
    expect((await put(["*", "a"], '"agents/builder.1"')).status).toBe(422);
    expect((await put(["support"], '"agents/builder.1"')).status).toBe(200);
    expect((await put(["support"], '"agents/builder.1"')).status).toBe(412);
    await set("access", { change: { at: "agents/builder", form: { audience: ["ops"] } } });
    const { body } = await get("/v1/agents/builder", "access");
    expect(body.audience).toEqual(["ops"]);
  });

  it("moves an agent's tag alone when the operator writes its status", async () => {
    const before = await get("/v1/agents/chat", "status");
    await set("status", { touch: "agents/chat" });
    const after = await get("/v1/agents/chat", "status");
    expect(after.etag).not.toBe(before.etag);
    check("/v1/agents/{name}", after.status, "application/cbor", after.body);
    for (const member of ["representation", "managedBy", "deleting"] as const) {
      expect(after.body[member], member).toEqual(before.body[member]);
    }
    expect(after.body.status).not.toEqual(before.body.status);
  });

  it("refuses a shared object beside what it stands for, and one that is not there", async () => {
    const all = ["platform:agents.read", "platform:agents.write", "platform:secrets.pick"];
    await set("shared", { permissions: all });
    const read = await get("/v1/agents/builder", "shared");
    const { audience, toolServers, image, ...form } = read.body.representation.form.form;
    const put = async (more: Record<string, unknown>) => {
      const res = await fetch(`${origin}/v1/agents/builder`, {
        method: "PUT",
        headers: {
          Accept: "application/cbor",
          "Content-Type": "application/cbor",
          Cookie: "mock-registry=shared",
          "If-Match": '"agents/builder.1"',
        },
        body: new Uint8Array(encode({ ...form, ...more })),
      });
      const answer = decode(new Uint8Array(await res.arrayBuffer()));
      check("/v1/agents/{name}", res.status, "application/cbor", answer, "put");
      const errors = (answer as { errors?: { field: string }[] }).errors ?? [];
      return [res.status, ...errors.map((e) => e.field)];
    };
    expect(await put({ policy: "developers", audience: [] })).toEqual([422, "policy"]);
    expect(await put({ toolUniverse: "coding", toolServers: ["search"] })).toEqual([
      422,
      "toolUniverse",
    ]);
    expect(await put({ environment: "large", image: "a/b:1" })).toEqual([422, "environment"]);
    expect(await put({ securityProfile: "gone" })).toEqual([422, "securityProfile"]);
    expect(await put({ securityProfile: "restricted", policy: "developers" })).toEqual([200]);
  });

  it("refuses an A2A image a tool universe, and an environment that holds what it cannot take", async () => {
    const all = ["platform:agents.read", "platform:agents.write"];
    await set("image", { permissions: all });
    const create = async (more: Record<string, unknown>) => {
      const form = { name: "helper", title: "Helper", agent: { kind: "a2a", image: "a/b:1" } };
      const res = await fetch(`${origin}/v1/agents/helper`, {
        method: "PUT",
        headers: {
          Accept: "application/cbor",
          "Content-Type": "application/cbor",
          Cookie: "mock-registry=image",
          "If-None-Match": "*",
        },
        body: new Uint8Array(encode({ ...form, ...more })),
      });
      const answer = decode(new Uint8Array(await res.arrayBuffer()));
      check("/v1/agents/{name}", res.status, "application/cbor", answer, "put");
      const errors = (answer as { errors?: { field: string }[] }).errors ?? [];
      return [res.status, ...errors.map((e) => e.field)];
    };
    expect(await create({ toolUniverse: "coding" })).toEqual([422, "toolUniverse"]);
    expect(await create({ environment: "large" })).toEqual([422, "environment"]);
    const audienceTokens = [{ name: "api", audience: "tickets", mountPath: "/tokens" }];
    const representation = { form: { name: "tokens", audienceTokens } };
    const tokens = { name: "tokens", title: null, managedBy: "dashboard", representation };
    await set("image", {
      shared: { environments: [{ ...tokens, deleting: false, usedBy: [], usedByCount: 0 }] },
    });
    expect(await create({ environment: "tokens" })).toEqual([422, "environment"]);
    expect(await create({ securityProfile: "restricted" })).toEqual([201]);
  });

  it("writes a model, and refuses a write, as the document says", async () => {
    const all = ["platform:agents.read", "platform:models.write", "platform:secrets.pick"];
    await set("writer", { permissions: all });
    const put = async (name: string, body: unknown, headers: Record<string, string>) => {
      const res = await fetch(`${origin}/v1/models/${name}`, {
        method: "PUT",
        headers: {
          Accept: "application/cbor",
          "Content-Type": "application/cbor",
          Cookie: "mock-registry=writer",
          ...headers,
        },
        body: new Uint8Array(encode(body)),
      });
      const answer = decode(new Uint8Array(await res.arrayBuffer()));
      check("/v1/models/{name}", res.status, "application/cbor", answer, "put");
      return { status: res.status, etag: res.headers.get("ETag") };
    };
    const form = { name: "new-one", title: "New", baseUrl: { value: "https://a.example/v1" } };
    expect((await put("new-one", form, {})).status).toBe(428);
    const created = await put("new-one", form, { "If-None-Match": "*" });
    expect(created.status).toBe(201);
    expect((await put("new-one", form, { "If-None-Match": "*" })).status).toBe(409);
    const match = { "If-Match": created.etag ?? "" };
    const saved = await put("new-one", { ...form, title: "Again" }, match);
    expect(saved.status).toBe(200);
    expect(saved.etag).not.toBe(created.etag);
    expect((await put("new-one", form, match)).status).toBe(412);
    const now = { "If-Match": saved.etag ?? "" };
    expect((await put("new-one", { ...form, title: "" }, now)).status).toBe(422);
    expect((await put("new-one", { ...form, extra: 1 }, now)).status).toBe(400);
    expect(
      (
        await put(
          "gateway",
          { ...form, name: "gateway", models: [] },
          { "If-Match": '"models/gateway.1"' },
        )
      ).status,
    ).toBe(409);
    await set("writer", { touch: "models/new-one" });
    expect((await put("new-one", form, now)).status).toBe(412);
    await set("writer", { permissions: ["platform:agents.read", "platform:models.write"] });
    const picking = { ...form, apiKey: { secret: "agent-models", key: "GATEWAY_API_KEY" } };
    expect((await put("new-one", picking, now)).status).toBe(403);
    const keys = await get("/v1/secret-keys", "writer");
    expect(keys.status).toBe(403);
    check("/v1/secret-keys", 403, "application/cbor", keys.body);
    await set("writer", { permissions: all });
    const del = async (name: string, ifMatch?: string) => {
      const res = await fetch(`${origin}/v1/models/${name}`, {
        method: "DELETE",
        headers: {
          Accept: "application/cbor",
          Cookie: "mock-registry=writer",
          ...(ifMatch ? { "If-Match": ifMatch } : {}),
        },
      });
      if (res.status !== 204) {
        const answer = decode(new Uint8Array(await res.arrayBuffer()));
        check("/v1/models/{name}", res.status, "application/cbor", answer, "delete");
      }
      return res.status;
    };
    expect(await del("new-one")).toBe(428);
    expect(await del("new-one", '"models/new-one.1"')).toBe(412);
    expect(await del("gateway", '"models/gateway.1"')).toBe(409);
    const now3 = '"models/new-one.4"';
    expect(await del("new-one", now3)).toBe(204);
    expect(await del("new-one", now3)).toBe(404);
    const offered = await get("/v1/secret-keys", "writer");
    check("/v1/secret-keys", 200, "application/cbor", offered.body);
  });

  it.each([
    ["tool-servers", "platform:toolproviders.write", { url: "https://a.example/mcp" }],
    ["policies", "platform:policies.write", { audience: ["developers"] }],
    ["security-profiles", "platform:securityprofiles.write", { runAsUser: 1000 }],
    ["environments", "platform:environments.write", { volumes: [] }],
    ["tool-universes", "platform:tooluniverses.write", { mcpServers: { a: { provider: "p" } } }],
    [
      "routes",
      "platform:routes.write",
      { agent: "chat", provider: "external", hostnames: ["made.example.com"] },
    ],
  ])("writes and deletes %s as the document says", async (kind, permission, rest) => {
    await set(kind, { permissions: ["platform:agents.read", permission] });
    const call = async (method: string, headers: Record<string, string>, form?: object) => {
      const res = await fetch(`${origin}/v1/${kind}/made`, {
        method,
        headers: {
          Accept: "application/cbor",
          Cookie: `mock-registry=${kind}`,
          ...(form ? { "Content-Type": "application/cbor" } : {}),
          ...headers,
        },
        body: form ? new Uint8Array(encode(form)) : undefined,
      });
      if (res.status !== 204) {
        const answer = decode(new Uint8Array(await res.arrayBuffer()));
        check(`/v1/${kind}/{name}`, res.status, "application/cbor", answer, method.toLowerCase());
      }
      return { status: res.status, etag: res.headers.get("ETag") ?? "" };
    };
    const titled = !["environments", "tool-universes", "routes"].includes(kind);
    const form = { name: "made", ...(titled ? { title: "Made" } : {}), ...rest };
    const made = await call("PUT", { "If-None-Match": "*" }, form);
    expect(made.status).toBe(201);
    const match = { "If-Match": made.etag };
    const untitled: Record<string, object> = {
      environments: { image: { ref: "a b" } },
      "tool-universes": { extends: ["Not A Name"] },
      routes: { hostnames: [] },
    };
    const bad = titled ? { title: "" } : untitled[kind];
    expect((await call("PUT", match, { ...form, ...bad })).status).toBe(422);
    expect((await call("PUT", match, { ...form, extra: 1 })).status).toBe(400);
    const saved = await call("PUT", match, form);
    expect(saved.status).toBe(200);
    expect((await call("DELETE", match)).status).toBe(412);
    expect((await call("DELETE", { "If-Match": saved.etag })).status).toBe(204);
  });

  it("suspends and deletes an agent, and refuses both, as the document says", async () => {
    const all = ["platform:agents.read", "platform:agents.write"];
    await set("boss", { permissions: all });
    const send = async (
      method: "PUT" | "DELETE",
      name: string,
      ifMatch?: string,
      form?: object,
    ) => {
      const res = await fetch(`${origin}/v1/agents/${name}`, {
        method,
        headers: {
          Accept: "application/cbor",
          "Content-Type": "application/cbor",
          Cookie: "mock-registry=boss",
          ...(ifMatch ? { "If-Match": ifMatch } : {}),
        },
        ...(form ? { body: new Uint8Array(encode(form)) } : {}),
      });
      if (res.status !== 204) {
        const answer = decode(new Uint8Array(await res.arrayBuffer()));
        const verb = method === "PUT" ? "put" : "delete";
        check("/v1/agents/{name}", res.status, "application/cbor", answer, verb);
      }
      return { status: res.status, etag: res.headers.get("ETag") };
    };
    const read = async (name: string) => {
      const res = await fetch(`${origin}/v1/agents/${name}`, {
        headers: { Accept: "application/cbor", Cookie: "mock-registry=boss" },
      });
      const body = decode(new Uint8Array(await res.arrayBuffer()));
      check("/v1/agents/{name}", res.status, "application/cbor", body);
      return { body, etag: res.headers.get("ETag") ?? "" };
    };
    const before = await read("chat");
    const form = { ...before.body.representation.form.form, suspend: true };
    expect((await send("PUT", "chat", undefined, form)).status).toBe(428);
    expect((await send("PUT", "chat", before.etag, { ...form, extra: 1 })).status).toBe(400);
    expect((await send("PUT", "chat", before.etag, form)).status).toBe(200);
    expect((await send("PUT", "chat", before.etag, form)).status).toBe(412);
    expect((await read("chat")).body).toMatchObject({ suspend: true, state: "saving" });
    await set("boss", { act: "chat" });
    const after = await read("chat");
    expect(after.body).toMatchObject({ suspend: true, state: "suspended" });
    expect((await send("PUT", "translator", '"x"', { ...form, name: "translator" })).status).toBe(
      409,
    );
    expect((await send("DELETE", "translator", '"x"')).status).toBe(409);
    expect((await send("DELETE", "chat", before.etag)).status).toBe(412);
    await set("boss", { slowDelete: true });
    expect((await send("DELETE", "chat", after.etag)).status).toBe(202);
    await set("boss", { act: "chat" });
    expect((await send("DELETE", "chat", after.etag)).status).toBe(404);
    const builder = await read("builder");
    await set("boss", { slowDelete: false });
    expect((await send("DELETE", "builder", builder.etag)).status).toBe(204);
    await set("boss", { permissions: ["platform:agents.read"] });
    expect((await send("DELETE", "triage", '"x"')).status).toBe(403);
  });

  it("stops an agent whose settings are refused, and takes no other save of it", async () => {
    await set("stop", { permissions: ["platform:agents.read", "platform:agents.write"] });
    await set("stop", { change: { at: "agents/chat", form: { environment: "gone" } } });
    const read = async () => {
      const res = await fetch(`${origin}/v1/agents/chat`, {
        headers: { Accept: "application/cbor", Cookie: "mock-registry=stop" },
      });
      const body = decode(new Uint8Array(await res.arrayBuffer()));
      check("/v1/agents/{name}", res.status, "application/cbor", body);
      return { body, etag: res.headers.get("ETag") ?? "" };
    };
    const put = async (more: object) => {
      const now = await read();
      const res = await fetch(`${origin}/v1/agents/chat`, {
        method: "PUT",
        headers: {
          Accept: "application/cbor",
          "Content-Type": "application/cbor",
          Cookie: "mock-registry=stop",
          "If-Match": now.etag,
        },
        body: new Uint8Array(encode({ ...now.body.representation.form.form, ...more })),
      });
      const answer = decode(new Uint8Array(await res.arrayBuffer()));
      check("/v1/agents/{name}", res.status, "application/cbor", answer, "put");
      return { status: res.status, body: answer };
    };
    const refused = {
      status: 422,
      body: { errors: [{ field: "environment", message: "names an object that is not there" }] },
    };

    expect(await put({})).toMatchObject(refused);
    expect(await put({ suspend: true, title: "Other" })).toMatchObject(refused);
    expect((await put({ suspend: true })).status).toBe(200);
    expect((await read()).body).toMatchObject({ suspend: true, state: "saving" });

    await set("stop", { act: "chat" });
    const stopped = (await read()).body;
    expect(stopped).toMatchObject({
      suspend: true,
      state: "blocked",
      status: { runtime: { phase: "Suspended" } },
    });
    expect(stopped.conditions).toMatchObject([
      { type: "Ready", status: "False", reason: "ConfigInvalid" },
      { type: "ConfigResolved", status: "False" },
      { type: "RuntimeReady", status: "False", reason: "Suspended" },
    ]);

    expect(await put({ suspend: false })).toMatchObject(refused);
    // already stopped: the same form again is no suspend-only save
    expect(await put({})).toMatchObject(refused);
  });

  it("answers what there is to choose from, and creates a coder once, as the document says", async () => {
    await set("new", { permissions: ["platform:agents.read", "platform:agents.write"] });
    const info = await get("/v1/info", "new");
    check("/v1/info", 200, "application/cbor", info.body);
    const create = async (name: string, form: object) => {
      const res = await fetch(`${origin}/v1/agents/${name}`, {
        method: "PUT",
        headers: {
          Accept: "application/cbor",
          "Content-Type": "application/cbor",
          Cookie: "mock-registry=new",
          "If-None-Match": "*",
        },
        body: new Uint8Array(encode(form)),
      });
      const body = decode(new Uint8Array(await res.arrayBuffer()));
      check("/v1/agents/{name}", res.status, "application/cbor", body, "put");
      return res.status;
    };
    const form = (await get("/v1/agents/builder", "new")).body.representation.form.form;
    await set("new", {
      permissions: ["platform:agents.read", "platform:agents.write", "platform:secrets.pick"],
    });
    expect(await create("builder", form)).toBe(409);
    expect(await create("fixer", { ...form, name: "fixer", title: "" })).toBe(422);
    expect(await create("fixer", { ...form, name: "fixer" })).toBe(201);
    expect((await get("/v1/agents/fixer", "new")).status).toBe(200);
  });

  it("has the same kinds as the web", () => {
    expect(Object.fromEntries(SHARED_KINDS.map((k) => [k.slug, k.member]))).toEqual(SHARED_MEMBERS);
  });

  it("negotiates as the API does, on every route", async () => {
    const paths = ["", "/chat", "/chat/events", "/chat/revisions", "/chat/yaml"];
    const at = (path: string, accept: string | null) =>
      new Promise<{ status: number; type: string | undefined }>((resolve, reject) => {
        // `fetch` always sends an Accept, so the header's absence needs `http`
        const headers = { Cookie: "mock-registry=ok", ...(accept ? { Accept: accept } : {}) };
        http
          .get(`${origin}${path}`, { headers }, (res) => {
            res.resume();
            resolve({ status: res.statusCode ?? 0, type: res.headers["content-type"] });
          })
          .on("error", reject);
      });
    const shared = Object.keys(SHARED_MEMBERS).map((kind) => `/v1/${kind}`);
    for (const path of ["/v1/me", ...paths.map((p) => `/v1/agents${p}`), ...shared]) {
      const yaml = path.endsWith("/yaml");
      for (const [accept, type] of [
        [null, "application/json"],
        ["*/*", "application/json"],
        ["application/yaml, application/cbor", "application/cbor"],
        ["application/cbor;q=0, application/json", "application/json"],
        ["application/cbor, application/json", "application/cbor"],
      ] as const) {
        const answer = await at(path, accept);
        expect(answer, `${path} ${accept}`).toEqual({
          status: 200,
          type: yaml ? "application/yaml" : type,
        });
      }
      for (const accept of ["application/yaml", "text/html", "application/json;q=0"]) {
        expect(await at(path, accept), `${path} ${accept}`).toEqual({
          status: 406,
          type: "application/problem+json",
        });
      }
    }
  });

  it("answers an unknown route 404 and another method 405, before the token", async () => {
    const post = (path: string) => fetch(`${origin}${path}`, { method: "POST" });
    expect((await post("/v1/nothing")).status).toBe(404);
    const refused = await post("/v1/agents/chat");
    expect(refused.status).toBe(405);
    expect(refused.headers.get("Allow")).toBe("GET, PUT, DELETE");
  });

  it("gives the client an agent's YAML", async () => {
    setRuntimeConfig({ platformApiUrl: origin });
    const answer = await platformGetYaml("/v1/agents/chat/yaml", (request) => {
      request.headers.set("Cookie", "mock-registry=ok");
      return fetch(request);
    });
    expect(answer.data).toContain("kind: AgentService");
  });

  it("serves fixtures with every kind and several states", () => {
    expect(new Set(PLATFORM_AGENTS.map((a) => a.kind))).toEqual(
      new Set(["coder", "folder", "a2a", null]),
    );
    expect(PLATFORM_AGENTS.length).toBeGreaterThan(3);
  });

  it("answers 401, 403 and 503 as the API's problems", async () => {
    await set("out", { fail: "unavailable" });
    await set("poor", { permissions: [] });
    const cases = [
      [await get("/v1/agents", "poor"), 403],
      [await get("/v1/agents", "out"), 503],
    ] as const;
    for (const [answer, status] of cases) {
      expect(answer.status).toBe(status);
      check("/v1/agents", status, "application/cbor", answer.body);
    }
    await fetch(`${origin}/__mock/config?session=gone&signedIn=false`, { method: "POST" });
    const refused = await get("/v1/me", "gone");
    expect(refused.status).toBe(401);
    check("/v1/me", 401, "application/cbor", refused.body);
  });

  it("would fail on an answer the document does not allow", () => {
    const bad = { agents: [{ ...PLATFORM_AGENTS[0], owner: "someone" }] };
    expect(() => check("/v1/agents", 200, "application/json", bad)).toThrow();
  });
});
