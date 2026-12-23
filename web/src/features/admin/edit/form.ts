import { PlatformError } from "@/lib/platform/client";
import type { FieldError } from "@/lib/platform/types";
import {
  type EditField,
  type Form,
  isKeptList,
  isKeptValue,
  safeImage,
  safeUrl,
} from "../lib/kinds";

/* What the edit screens do with a form, without React: compare, merge after a conflict, say and place errors. */

/** Equal as JSON, whatever the order of an object's members. */
export function same(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const keys = (v: object) => Object.keys(v).filter((k) => (v as Form)[k] !== undefined);
  const mine = keys(a);
  return mine.length === keys(b).length && mine.every((k) => same((a as Form)[k], (b as Form)[k]));
}

/** `form` with `key` set, or without it: an absent member is not sent. */
export function withMember(form: Form, key: string, value: unknown): Form {
  const next = { ...form };
  if (value === undefined) delete next[key];
  else next[key] = value;
  return next;
}

/** The value at a dotted path. */
export const getAt = (value: unknown, path: string): unknown =>
  path.split(".").reduce<unknown>((v, key) => (v as Form | null | undefined)?.[key], value);

/** `object` with the value at `path` set; `undefined` takes it out, and the objects that leaves empty. */
export function setAt(object: unknown, path: string, value: unknown): Form | undefined {
  const [key = "", ...rest] = path.split(".");
  const own = (object ?? {}) as Form;
  const next = rest.length ? setAt(own[key], rest.join("."), value) : value;
  const result = withMember(own, key, next);
  return next === undefined && Object.keys(result).length === 0 ? undefined : result;
}

/** What a field's control holds: the member, or what `wrap` names in it. */
export const heldBy = (field: EditField, member: unknown): unknown =>
  field.wrap ? getAt(member, field.wrap) : member;

/** The member once the control holds `value`: the other members of a wrapping object stay. */
export const memberOf = (field: EditField, member: unknown, value: unknown): unknown =>
  field.wrap ? setAt(member, field.wrap, value) : value;

/** What the messages of a `group`, `list` or `headers` field are claimed by: the rows and items that draw them. */
export function claims(field: EditField, value: unknown): string[] {
  const { key, items = [] } = field;
  if (field.type === "group") return items.map((i) => `${key}.${i.key}: `);
  if (field.type === "headers") return headersOf(value).map(([name]) => `${key}[${name}]`);
  if (field.type !== "list" && field.type !== "map") return [];
  return namedRows(field, value).flatMap(([name]) => [
    `${key}[${name}]: `,
    ...items.flatMap((i) => [`${key}[${name}].${i.key}: `, `${key}[${name}].${i.key}[`]),
  ]);
}

export const rowsOf = (value: unknown): Form[] => (Array.isArray(value) ? value : []);

/** The entries of a `map`: each object by its name. */
export const entriesOf = (value: unknown) => Object.entries((value ?? {}) as Record<string, Form>);

/** The rows of a `list` or a `map`, each with the name its messages use. */
const namedRows = (field: EditField, value: unknown): [string, Form][] =>
  field.type === "map" ? entriesOf(value) : rowsOf(value).map((row) => [String(row.name), row]);

/** The members inside `value` that no item draws, as paths. */
function beside(value: unknown, drawn: readonly string[], at: string): string[] {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return [];
  return Object.entries(value).flatMap(([key, child]) => {
    const path = at ? `${at}.${key}` : key;
    if (drawn.includes(path)) return [];
    if (drawn.some((d) => d.startsWith(`${path}.`))) return beside(child, drawn, path);
    return [path];
  });
}

/** The names of what the page draws no control for, at any depth it draws into. */
export function undrawn(fields: readonly EditField[], form: Form): string[] {
  const names = Object.keys(form).filter((k) => k !== "name" && !fields.some((f) => f.key === k));
  for (const field of fields) {
    const value = form[field.key];
    const drawn = field.items?.map((i) => i.key) ?? (field.wrap ? [field.wrap] : []);
    if (drawn.length === 0) continue;
    if (field.type === "list" || field.type === "map") {
      for (const [name, row] of namedRows(field, value)) {
        names.push(...beside(row, drawn, "").map((p) => `${field.key}[${name}].${p}`));
      }
    } else names.push(...beside(value, drawn, "").map((p) => `${field.key}.${p}`));
  }
  return names;
}

/** The list a `lines` field draws. */
export const linesOf = (field: EditField, value: unknown): string[] => {
  const list = field.wrap ? (value as Form | null | undefined)?.[field.wrap] : value;
  return Array.isArray(list) ? (list as string[]) : [];
};

/** The member's value for a list: with `wrap`, the other members of the object stay, and nothing is left out. */
export function withLines(field: EditField, value: unknown, lines: string[]): unknown {
  if (!field.wrap) return lines;
  const rest = withMember((value ?? {}) as Form, field.wrap, lines.length ? lines : undefined);
  return Object.keys(rest).length > 0 ? rest : undefined;
}

const filled = (lines: string[]) => lines.map((l) => l.trim()).filter(Boolean);

/** A row of a `map` as it is sent: no blank line, and no empty address. */
function rowToSend(items: readonly EditField[], row: Form): Form {
  let next: Form = row;
  for (const item of items) {
    const value = getAt(next, item.key);
    if (item.type === "url" && value === "") next = setAt(next, item.key, undefined) ?? {};
    if (item.type !== "lines" || !Array.isArray(value)) continue;
    const lines = filled(value as string[]);
    next = setAt(next, item.key, lines.length ? lines : undefined) ?? {};
  }
  return next;
}

/** What is sent: the draft, the blank lines of a changed list left out. */
export function toSend(fields: readonly EditField[], base: Form, draft: Form): Form {
  let form = draft;
  for (const field of fields) {
    const { key, type } = field;
    if (same(base[key], draft[key])) continue;
    if (type === "lines") {
      form = withMember(
        form,
        key,
        withLines(field, draft[key], filled(linesOf(field, draft[key]))),
      );
    }
    if (type === "map") {
      const before = new Map(entriesOf(base[key]));
      const rows = entriesOf(draft[key]).map(([name, row]) => [
        name,
        // an entry nobody touched is sent as it was read
        same(before.get(name), row) ? row : rowToSend(field.items ?? [], row),
      ]);
      form = withMember(form, key, Object.fromEntries(rows));
    }
  }
  return form;
}

export type Merge = {
  /** Their version, with what the person had changed put back on it. */
  draft: Form;
  /** Members both changed, differently: the person chooses. `draft` holds mine until they choose theirs. */
  conflicts: string[];
  /** Members only they changed, and which are now in the draft. */
  taken: string[];
};

/**
 * Three versions of a form: what was read (`base`), what the person has (`mine`) and what is there now (`theirs`).
 * Nothing the person typed is dropped; nothing of theirs is overwritten without the person seeing it. A member the
 * person did not touch is theirs, the ones the page does not draw included.
 */
export function merge(base: Form, mine: Form, theirs: Form): Merge {
  let draft = { ...theirs };
  const conflicts: string[] = [];
  const taken: string[] = [];
  for (const key of new Set([...Object.keys(base), ...Object.keys(mine), ...Object.keys(theirs)])) {
    const typed = !same(base[key], mine[key]);
    const moved = !same(base[key], theirs[key]);
    if (typed) {
      draft = withMember(draft, key, mine[key]);
      if (moved && !same(mine[key], theirs[key])) conflicts.push(key);
    } else if (moved) {
      taken.push(key);
    }
  }
  return { draft, conflicts, taken };
}

/** Where a base URL's loaded value holds what could be a credential: it is kept, and never put on the screen. */
export const hasHiddenParts = (address: unknown): boolean =>
  typeof address === "string" && safeUrl(address) !== address;

export const pickOf = (v: unknown): { secret: string; key: string } | undefined => {
  const { secret, key } = (v ?? {}) as { secret?: unknown; key?: unknown };
  return typeof secret === "string" && typeof key === "string" ? { secret, key } : undefined;
};

export type Header = { prefix?: string | null; secret?: unknown };

export const headersOf = (value: unknown): [string, Header][] =>
  Object.entries((value ?? {}) as Record<string, Header>);

/** A header prefix that is one: an authentication scheme and one space. Anything else could be a pasted token. */
export const isScheme = (prefix: unknown): boolean =>
  typeof prefix === "string" && /^[A-Za-z][A-Za-z0-9-]{0,31} $/.test(prefix);

/** Whether the form names a Secret: the API then asks for `platform:secrets.pick` to save it, unchanged or not. */
export const namesSecret = (fields: readonly EditField[], form: Form): boolean =>
  fields.some((f) => {
    if (f.type === "secret") return form[f.key] !== undefined && form[f.key] !== null;
    if (f.type === "headers") return headersOf(form[f.key]).length > 0;
    const address = form[f.key] as Form | undefined;
    return f.type === "address" && pickOf(address?.secret) !== undefined;
  });

const secretWords = (v: unknown) => {
  const pick = pickOf(v);
  return pick ? `Secret ${pick.secret}, key ${pick.key}` : "Nothing";
};

const headerWords = ([name, { prefix, secret }]: [string, Header]) => {
  const how = !prefix ? "" : isScheme(prefix) ? `${prefix.trim()} ` : "(hidden prefix) ";
  return `${name}: ${how}${secretWords(secret)}`;
};

const itemWords = (field: EditField, value: unknown) =>
  (field.items ?? [])
    .filter((item) => item.key !== "name" && getAt(value, item.key) !== undefined)
    .map(
      (item) =>
        `${item.label} ${say(item.type === "select" ? undefined : item, getAt(value, item.key))}`,
    )
    .join(", ");

const envWords = (value: unknown) => {
  if (value === undefined) return "Nothing";
  if (isKeptValue(value)) return "A value that is not shown here";
  const { value: plain, secret } = value as { value?: string; secret?: unknown };
  return secret ? secretWords(secret) : (plain ?? "Nothing");
};

/** One member as words, for the conflict screen. Nothing that could be a credential is said. */
export function say(field: EditField | undefined, member: unknown): string {
  const value = field && field.type !== "lines" ? heldBy(field, member) : member;
  if (isKeptList(value)) return "A list that is not shown here";
  if (field?.type === "shared" && typeof value === "object" && value) return "Set inline";
  if (field?.type === "env") return envWords(value);
  if (field?.type === "flag") return value ? "Yes" : "No";
  if (value === undefined || value === null || value === "") return "Nothing";
  if (field?.type === "image") return safeImage(value) ?? "Nothing";
  if (field?.type === "number") return String(value);
  if (field?.type === "group") return itemWords(field, value) || "Nothing";
  if (field?.type === "list" || field?.type === "map") {
    const rows = namedRows(field, value).map(([name, row]) => `${name} (${itemWords(field, row)})`);
    return rows.join("; ") || "Nothing";
  }
  if (field?.type === "secret") return secretWords(value);
  if (field?.type === "url") return safeUrl(value) ?? "Nothing";
  if (field?.type === "address") {
    const address = value as { value?: unknown; secret?: unknown };
    return address.secret ? secretWords(address.secret) : (safeUrl(address.value) ?? "Nothing");
  }
  if (field?.type === "lines") return linesOf(field, value).join(", ") || "Nothing";
  if (field?.type === "headers") return headersOf(value).map(headerWords).join("; ") || "Nothing";
  return typeof value === "string" ? value : "Changed";
}

export type Refusal = {
  /** The 422's messages by the drawn field they are about. */
  fields: Record<string, string[]>;
  /** What no drawn field takes. */
  rest: string[];
  /** No answer says whether the write happened: it must not be called refused. */
  unsure: boolean;
  /** The line the summary leads with. */
  line: string;
  /** Agents that stand in the way (409). */
  agents: string[];
  signIn: boolean;
};

const about = (error: FieldError, key: string) =>
  error.field === key || error.field.startsWith(`${key}.`) || error.field.startsWith(`${key}[`);

/**
 * A refused or failed write in words. The API's own sentence is shown where it says more than ours. `place` says a
 * refused field as the page names it.
 */
export function refusalOf(
  error: unknown,
  keys: readonly string[],
  place: (field: string) => string = (field) => field,
): Refusal {
  const e = error instanceof PlatformError ? error : undefined;
  const fields: Record<string, string[]> = {};
  const rest: string[] = [];
  for (const refused of e?.fieldErrors ?? []) {
    const one = { ...refused, field: place(refused.field) };
    const key = keys.find((k) => about(one, k));
    const at = one.field && one.field !== key ? `${one.field}: ` : "";
    if (key) {
      fields[key] ??= [];
      fields[key].push(`${at}${one.message}`);
    } else rest.push(`${at}${one.message}`);
  }
  return {
    fields,
    rest,
    agents: e?.agents ?? [],
    signIn: e?.kind === "unauthorized",
    // only a 4xx, or the API's own 503 problem, surely refused
    unsure: !e || !((e.status >= 400 && e.status < 500) || (e.status === 503 && e.slug)),
    line: lineOf(e, error),
  };
}

function lineOf(e: PlatformError | undefined, error: unknown): string {
  if (!e) return error instanceof Error ? error.message : "This could not be saved.";
  if (e.kind === "unauthorized") {
    return "The Platform API did not accept your sign-in. Sign in, then save again.";
  }
  if (e.kind === "forbidden") {
    return `You may not do this: it needs the permission ${e.permission ?? "for it"}.`;
  }
  if (e.kind === "unavailable") return "The Platform API cannot answer right now. Try again.";
  if (e.kind === "unreachable") {
    return e.status >= 200 && e.status < 300
      ? "The answer was not the Platform API's."
      : "The Platform API cannot be reached.";
  }
  if (e.slug === "not-found") return "It is not there any more: it was deleted.";
  return e.message;
}
