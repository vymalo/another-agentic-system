import { readFileSync } from "node:fs";
import path from "node:path";

/*
 * The CrateStack schemas of the chat API (`orchestrator/schema/*.cstack`, ADR 0125), read for the tests: the contract the mock
 * is held to. The orchestrator serves them and the web's client is generated from them, so a document the mock answers is right
 * when it has the type the schema gives the procedure's output: every member that is not optional is there, none that the
 * type does not name (the types drop it, where the old REST body kept it), each of the type the schema says.
 *
 * The grammar used is small (`type`, `enum`, `procedure`, `mutation procedure`, `import`, `part`); `Json` is any value.
 */

export type TypeRef = { name: string; list: boolean; optional: boolean };
type Field = { name: string; type: TypeRef };
type Procedure = {
  name: string;
  stream: boolean;
  args: Field[];
  output: TypeRef;
  /** The schema file that holds it: `chat` or `public`. */
  schema: string;
};

export type Schemas = {
  types: Map<string, Field[]>;
  enums: Map<string, string[]>;
  procedures: Map<string, Procedure>;
};

const SCHEMA_DIR = path.resolve(import.meta.dirname, "../../orchestrator/schema");

export function parseType(text: string): TypeRef {
  const m = /^([A-Za-z0-9_]+)(\[\])?(\?)?$/.exec(text.trim());
  if (!m) throw new Error(`not a type: ${text}`);
  return { name: m[1] ?? "", list: m[2] !== undefined, optional: m[3] !== undefined };
}

function read(file: string, into: Schemas, schema: string, seen: Set<string>) {
  if (seen.has(file)) return;
  seen.add(file);
  const source = readFileSync(file, "utf8")
    .split("\n")
    .map((line) => line.replace(/\/\/.*$/, ""))
    .join("\n");
  const dir = path.dirname(file);
  for (const m of source.matchAll(/^\s*(?:import|part)\s+"([^"]+)"/gm)) {
    read(path.resolve(dir, m[1] ?? ""), into, schema, seen);
  }
  for (const m of source.matchAll(/^\s*(type|enum)\s+(\w+)\s*\{([^}]*)\}/gm)) {
    const body = (m[3] ?? "")
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean);
    if (m[1] === "enum") into.enums.set(m[2] ?? "", body);
    else {
      into.types.set(
        m[2] ?? "",
        body.map((l) => {
          const [name = "", type = ""] = l.split(/\s+/);
          return { name, type: parseType(type) };
        }),
      );
    }
  }
  // `procedure` (and `mutation procedure`): the signature, then its attributes on the lines below
  const signature =
    /^\s*(?:mutation\s+)?procedure\s+(\w+)\(([^)]*)\)\s*:\s*([A-Za-z0-9_]+(?:\[\])?\??)([^\n]*(?:\n\s+@[^\n]*)*)/gm;
  for (const m of source.matchAll(signature)) {
    const args = (m[2] ?? "")
      .split(",")
      .map((a) => a.trim())
      .filter(Boolean)
      .map((a) => {
        const [name = "", type = ""] = a.split(/:\s*/);
        return { name, type: parseType(type) };
      });
    into.procedures.set(m[1] ?? "", {
      name: m[1] ?? "",
      stream: /@stream\b/.test(m[4] ?? ""),
      args,
      output: parseType(m[3] ?? ""),
      schema,
    });
  }
}

let loaded: Schemas | undefined;

/** Both schemas: `chat.cstack` and `public.cstack`, with what they import and the parts of the first. */
export function schemas(): Schemas {
  if (loaded) return loaded;
  const into: Schemas = { types: new Map(), enums: new Map(), procedures: new Map() };
  read(path.join(SCHEMA_DIR, "chat.cstack"), into, "chat", new Set());
  read(path.join(SCHEMA_DIR, "public.cstack"), into, "public", new Set());
  loaded = into;
  return into;
}

const PRIMITIVES: Record<string, (v: unknown) => boolean> = {
  String: (v) => typeof v === "string",
  Int: (v) => typeof v === "number" && Number.isInteger(v),
  Boolean: (v) => typeof v === "boolean",
  Json: (v) => v !== undefined,
  // a byte string under CBOR, an array of integers under JSON
  Bytes: (v) => v instanceof Uint8Array || Array.isArray(v),
};

/** What is wrong with `value` as `ref`, one line each (empty: it is right). */
export function problemsOf(
  value: unknown,
  ref: TypeRef,
  at = "$",
  s: Schemas = schemas(),
): string[] {
  if (value === undefined || value === null) {
    return ref.optional ? [] : [`${at} is missing`];
  }
  if (ref.list) {
    if (!Array.isArray(value)) return [`${at} is not a list`];
    return value.flatMap((item, i) =>
      problemsOf(item, { ...ref, list: false, optional: false }, `${at}[${i}]`, s),
    );
  }
  const primitive = PRIMITIVES[ref.name];
  if (primitive) return primitive(value) ? [] : [`${at} is not a ${ref.name}`];
  const options = s.enums.get(ref.name);
  if (options) return options.includes(String(value)) ? [] : [`${at} is not one of ${ref.name}`];
  const fields = s.types.get(ref.name);
  if (!fields) return [`${at}: the schema has no type ${ref.name}`];
  if (typeof value !== "object" || Array.isArray(value)) return [`${at} is not a ${ref.name}`];
  const members = value as Record<string, unknown>;
  const out: string[] = [];
  for (const field of fields) {
    out.push(...problemsOf(members[field.name], field.type, `${at}.${field.name}`, s));
  }
  for (const key of Object.keys(members)) {
    if (!fields.some((f) => f.name === key))
      out.push(`${at}.${key} is not a member of ${ref.name}`);
  }
  return out;
}

/** What is wrong with `body` as the output of procedure `name` (one item, for a stream). */
export function outputProblems(name: string, body: unknown): string[] {
  const procedure = schemas().procedures.get(name);
  if (!procedure) return [`the schemas have no procedure ${name}`];
  return problemsOf(body, procedure.output);
}

/**
 * `value` as the typed argument or output of `ref` reads it: the members the type does not name are dropped (the types drop
 * them, where the REST body refused them), and `null` is as good as absent. `Json` and the scalars are left as they are.
 */
export function conform(value: unknown, ref: TypeRef, s: Schemas = schemas()): unknown {
  if (value === null || value === undefined) return undefined;
  if (ref.list)
    return Array.isArray(value) ? value.map((v) => conform(v, { ...ref, list: false }, s)) : value;
  const fields = s.types.get(ref.name);
  if (!fields || typeof value !== "object" || Array.isArray(value)) return value;
  const out: Record<string, unknown> = {};
  for (const field of fields) {
    const v = conform((value as Record<string, unknown>)[field.name], field.type, s);
    if (v !== undefined) out[field.name] = v;
  }
  return out;
}

/** The arguments of procedure `name` as it reads them: the ones it names, typed as it types them. */
export function conformArgs(name: string, args: Record<string, unknown>): Record<string, unknown> {
  const procedure = schemas().procedures.get(name);
  if (!procedure) return args;
  const out: Record<string, unknown> = {};
  for (const arg of procedure.args) {
    const v = conform(args[arg.name], arg.type);
    if (v !== undefined) out[arg.name] = v;
  }
  return out;
}
