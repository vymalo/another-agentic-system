import { PlatformError } from "@/lib/platform/client";
import type { FieldError } from "@/lib/platform/types";
import { type EditField, type Form, safeUrl } from "../lib/kinds";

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

/** What is sent: the draft, the blank lines of a changed list left out. */
export function toSend(fields: readonly EditField[], base: Form, draft: Form): Form {
  let form = draft;
  for (const field of fields) {
    const { key, type } = field;
    if (type !== "lines" || same(base[key], draft[key])) continue;
    const lines = linesOf(field, draft[key])
      .map((l) => l.trim())
      .filter(Boolean);
    form = withMember(form, key, withLines(field, draft[key], lines));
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

/** One member as words, for the conflict screen. Nothing that could be a credential is said. */
export function say(field: EditField | undefined, value: unknown): string {
  if (value === undefined || value === null || value === "") return "Nothing";
  if (field?.type === "secret") return secretWords(value);
  if (field?.type === "url") return safeUrl(value) ?? "Nothing";
  if (field?.type === "address") {
    const address = value as { value?: unknown; secret?: unknown };
    return address.secret ? secretWords(address.secret) : (safeUrl(address.value) ?? "Nothing");
  }
  if (field?.type === "lines") return linesOf(field, value).join(", ") || "Nothing";
  if (field?.type === "headers") return headersOf(value).map(headerWords).join("; ") || "Nothing";
  if (field?.type === "flag") return value ? "Yes" : "No";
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

/** A refused or failed write in words. The API's own sentence is shown where it says more than ours. */
export function refusalOf(error: unknown, keys: readonly string[]): Refusal {
  const e = error instanceof PlatformError ? error : undefined;
  const fields: Record<string, string[]> = {};
  const rest: string[] = [];
  for (const one of e?.fieldErrors ?? []) {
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
