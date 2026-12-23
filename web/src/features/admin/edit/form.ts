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

/** What is sent: the draft, the blank lines of a changed list left out. */
export function toSend(fields: readonly EditField[], base: Form, draft: Form): Form {
  let form = draft;
  for (const { key, type } of fields) {
    if (type !== "lines" || same(base[key], draft[key])) continue;
    const lines = (draft[key] ?? []) as string[];
    form = withMember(form, key, lines.map((l) => l.trim()).filter(Boolean));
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

/** Whether the form names a Secret: the API then asks for `platform:secrets.pick` to save it, unchanged or not. */
export const namesSecret = (fields: readonly EditField[], form: Form): boolean =>
  fields.some((f) =>
    f.type === "secret"
      ? form[f.key] !== undefined && form[f.key] !== null
      : f.type === "address" && pickOf((form[f.key] as Form | undefined)?.secret) !== undefined,
  );

/** One member as words, for the conflict screen. An address is drawn without what could be a credential. */
export function say(field: EditField | undefined, value: unknown): string {
  if (value === undefined || value === null || value === "") return "Nothing";
  const secret = (v: unknown) => {
    const pick = pickOf(v);
    return pick ? `Secret ${pick.secret}, key ${pick.key}` : "Nothing";
  };
  if (field?.type === "secret") return secret(value);
  if (field?.type === "address") {
    const address = value as { value?: unknown; secret?: unknown };
    return address.secret ? secret(address.secret) : (safeUrl(address.value) ?? "Nothing");
  }
  if (field?.type === "lines") return (value as string[]).join(", ") || "Nothing";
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
  if (e.slug === "not-found") return "It is not there any more: somebody deleted it.";
  return e.message;
}
