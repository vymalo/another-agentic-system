/*
 * What the mock's Platform API knows about writing a model (`platform.ts`): the offered Secret keys and the
 * checks of the form, each at the field the real API names.
 */
import type { FieldError, OfferedSecret } from "../src/lib/platform/types";

export const OFFER_LABEL = "agents.vymalo.com/offer";

export const SECRET_KEYS: OfferedSecret[] = [
  { externalSecret: "agent-models", secret: "agent-models", key: "GATEWAY_API_KEY" },
  { externalSecret: "local-model", secret: "local-model", key: "URL" },
  { externalSecret: "vault", secret: "vault", key: null },
];

type Pick = { secret?: string; key?: string };

export function validate(form: Record<string, unknown>, offered: OfferedSecret[]): FieldError[] {
  const errors: FieldError[] = [];
  const add = (field: string, message: string) => errors.push({ field, message });
  const title = typeof form.title === "string" ? form.title.trim() : "";
  if (!/^[a-z][a-z0-9-]{0,62}$/.test(String(form.name))) {
    add("name", "is 1 to 63 characters: a lower-case letter, then letters, digits and `-`");
  }
  if (!title || title.length > 128) add("title", "is 1 to 128 characters");
  const pick = (field: string, p: Pick) => {
    const known = offered.some(
      (o) => o.secret === p.secret && (o.key === null ? Boolean(p.key) : o.key === p.key),
    );
    if (!known) add(field, "is not an offered Secret key");
  };
  const base = (form.baseUrl ?? {}) as { value?: string; secret?: Pick };
  if (base.secret) pick("baseUrl.secret", base.secret);
  else {
    const url = URL.canParse(base.value ?? "") ? new URL(base.value ?? "") : null;
    if (!url) add("baseUrl.value", "is not a URL");
    else if (url.username || url.password || url.search || url.hash) {
      add("baseUrl.value", "has no user name, password, query or fragment in it");
    }
  }
  if (form.apiKey) pick("apiKey", form.apiKey as Pick);
  ((form.models ?? []) as string[]).forEach((alias, i) => {
    if (!alias.trim()) add(`models[${i}]`, "name an alias, or take the line out");
  });
  return errors;
}
