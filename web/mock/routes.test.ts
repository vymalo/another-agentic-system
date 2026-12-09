import { readFileSync } from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { outputShapes as chatShapes } from "../src/lib/api/generated/chat/src/shapes";
import { outputShapes as publicShapes } from "../src/lib/api/generated/public/src/shapes";
import { schemas } from "./cstack-schema";
import { BOOL_ARGS, INT_ARGS, procedureOf, ROUTES, restCall } from "./rpc-routes";

/*
 * The table the mock and the tests serve and call the procedures through (`rpc-routes.ts`) cannot drift: it is the
 * orchestrator's own table (`orchestrator/crates/rpc/src/registry.rs`), it names every procedure of the schemas and no other,
 * and its arguments are the ones the schemas declare.
 */

const REGISTRY = readFileSync(
  path.resolve(import.meta.dirname, "../../orchestrator/crates/rpc/src/registry.rs"),
  "utf8",
);

type Row = {
  kind: string;
  name: string;
  verb: string;
  path: string;
  query: string[];
  headers: [string, string][];
  body: boolean;
};

/** The rows of the forwarder's two tables, as the Rust source writes them. */
function rustRows(): Row[] {
  const rows: Row[] = [];
  const row =
    /(unary|stream|file|upload) \w+ = "(\w+)" (\w+) "([^"]+)"\s+query \[([^\]]*)\] headers \[([^\]]*)\] body (true|false);/g;
  for (const m of REGISTRY.matchAll(row)) {
    rows.push({
      kind: m[1] ?? "",
      name: m[2] ?? "",
      verb: (m[3] ?? "").toUpperCase(),
      path: m[4] ?? "",
      query: [...(m[5] ?? "").matchAll(/"(\w+)"/g)].map((x) => x[1] ?? ""),
      headers: [...(m[6] ?? "").matchAll(/"(\w+)" => "([^"]+)"/g)].map(
        (x) => [x[1] ?? "", x[2] ?? ""] as [string, string],
      ),
      body: m[7] === "true",
    });
  }
  return rows;
}

describe("the route table of the mock", () => {
  it("is the forwarder's table of the orchestrator, row for row", () => {
    const rust = rustRows();
    expect(rust.length).toBeGreaterThan(40);
    expect(
      ROUTES.map((r) => ({
        kind: r.stream ? "stream" : r.file ? "file" : r.upload ? "upload" : "unary",
        name: r.name,
        verb: r.verb,
        path: r.path,
        query: [...r.query],
        headers: r.headers.map(([a, h]) => [a, h]),
        body: r.body,
      })),
    ).toEqual(rust);
  });

  it("names every procedure of the schemas, and no other", () => {
    const declared = [...schemas().procedures.values()].map((p) => `${p.schema}:${p.name}`).sort();
    expect(ROUTES.map((r) => `${r.schema}:${r.name}`).sort()).toEqual(declared);
  });

  it("agrees with the generated clients on the procedures", () => {
    const generated = [
      ...Object.keys(chatShapes).map((n) => `chat:${n}`),
      ...Object.keys(publicShapes).map((n) => `public:${n}`),
    ].sort();
    expect(ROUTES.map((r) => `${r.schema}:${r.name}`).sort()).toEqual(generated);
  });

  it("makes the arguments the schema declares: the path, the query, the headers and the body", () => {
    for (const route of ROUTES) {
      const procedure = schemas().procedures.get(route.name);
      expect(procedure, route.name).toBeDefined();
      const args = new Set(procedure?.args.map((a) => a.name));
      const names = [
        ...[...route.path.matchAll(/\{(\w+)\}/g)].map((m) => m[1] ?? ""),
        ...route.query,
        ...route.headers.map(([a]) => a),
        ...(route.body ? ["body"] : []),
        // the file of an upload is the raw body, with its type and its name (ADR 0133)
        ...(route.upload ? ["data", "mediaType", "filename"] : []),
      ];
      expect([...args].sort(), route.name).toEqual([...names].sort());
      expect(procedure?.stream, route.name).toBe(route.stream || route.file === true);
    }
  });

  it("types the integer arguments as the schema does", () => {
    for (const route of ROUTES) {
      const procedure = schemas().procedures.get(route.name);
      const ints = (procedure?.args ?? []).filter((a) => a.type.name === "Int").map((a) => a.name);
      expect([...(INT_ARGS[route.name] ?? [])].sort(), route.name).toEqual(ints.sort());
      const bools = (procedure?.args ?? [])
        .filter((a) => a.type.name === "Boolean")
        .map((a) => a.name);
      expect([...(BOOL_ARGS[route.name] ?? [])].sort(), route.name).toEqual(bools.sort());
    }
  });

  it("is read both ways: a call is the request of the route, and the request names its procedure", () => {
    const call = ROUTES.find((r) => r.name === "connectThread");
    expect(call).toBeDefined();
    const made = restCall(call as (typeof ROUTES)[number], {
      threadId: "t 1",
      lastEventId: 7,
      mode: "run",
    });
    expect(made).toMatchObject({ method: "GET", path: "/agui/threads/t%201/connect" });
    expect(made.headers).toEqual({ "Last-Event-ID": "7" });
    expect(made.query.get("mode")).toBe("run");
    const found = procedureOf("GET", "/agui/threads/t%201/connect");
    expect(found?.route.name).toBe("connectThread");
    expect(found?.params).toEqual({ threadId: "t 1" });
    expect(procedureOf("DELETE", "/api/threads/abc")?.route.name).toBe("deleteThread");
    expect(procedureOf("GET", "/api/threads/abc/export")?.route.name).toBe("exportThread");
  });
});
