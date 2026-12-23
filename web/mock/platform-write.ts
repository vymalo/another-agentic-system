/*
 * What the mock's Platform API knows about writing (`platform.ts`): the offered Secret keys and, per kind, the
 * permission, the members, the Secret picks and the checks, each at the field the real API names.
 */
import type { FieldError, OfferedSecret } from "../src/lib/platform/types";

export const OFFER_LABEL = "agents.vymalo.com/offer";

export const SECRET_KEYS: OfferedSecret[] = [
  { externalSecret: "agent-models", secret: "agent-models", key: "GATEWAY_API_KEY" },
  { externalSecret: "local-model", secret: "local-model", key: "URL" },
  { externalSecret: "search-key", secret: "search-key", key: "TOKEN" },
  { externalSecret: "vault", secret: "vault", key: null },
];

type Pick = { secret?: string; key?: string };

type Add = (field: string, message: string) => void;
type Body = Record<string, unknown>;

export type Writable = {
  permission: string;
  /** Absent: the kind has a title. */
  untitled?: true;
  members: string[];
  picks: (form: Body) => Pick[];
  check: (form: Body, add: Add, pick: (field: string, p: Pick) => void) => void;
};

const checkUrl = (add: Add, field: string, value: unknown) => {
  const text = typeof value === "string" ? value : "";
  const url = URL.canParse(text) ? new URL(text) : null;
  if (!url) add(field, "is not a URL");
  else if (url.username || url.password || url.search || url.hash) {
    add(field, "has no user name, password, query or fragment in it");
  }
};

const lines = (add: Add, field: string, list: unknown, message: string, ok: RegExp) => {
  ((list ?? []) as string[]).forEach((one, i) => {
    if (!ok.test(one)) add(`${field}[${i}]`, message);
  });
};

const headersOf = (form: Body) =>
  Object.entries((form.headers ?? {}) as Record<string, { prefix?: string | null; secret: Pick }>);

export const WRITABLE: Record<string, Writable> = {
  models: {
    permission: "platform:models.write",
    members: ["baseUrl", "apiKey", "models", "reasoning", "reasoningWires", "reasoningBudgets"],
    picks: (form) =>
      [form.apiKey, (form.baseUrl as { secret?: unknown } | undefined)?.secret].filter(
        Boolean,
      ) as Pick[],
    check: (form, add, pick) => {
      const base = (form.baseUrl ?? {}) as { value?: string; secret?: Pick };
      if (base.secret) pick("baseUrl.secret", base.secret);
      else checkUrl(add, "baseUrl.value", base.value);
      if (form.apiKey) pick("apiKey", form.apiKey as Pick);
      lines(add, "models", form.models, "name an alias, or take the line out", /\S/);
    },
  },
  "tool-servers": {
    permission: "platform:toolproviders.write",
    members: ["url", "headers", "tools", "optional", "when", "files"],
    picks: (form) => headersOf(form).map(([, header]) => header.secret),
    check: (form, add, pick) => {
      checkUrl(add, "url", form.url);
      for (const [name, { prefix, secret }] of headersOf(form)) {
        pick(`headers[${name}].secret`, secret);
        if (prefix && !/^[A-Za-z][A-Za-z0-9-]{0,31} $/.test(prefix)) {
          add(`headers[${name}].prefix`, "is an authentication scheme and one space, or nothing");
        }
      }
      lines(add, "tools", form.tools, "name a tool, or take the line out", /\S/);
      const when = form.when as { keywords?: string[] } | undefined;
      if (when && !when.keywords?.length) add("when.keywords", "name 1 to 16 words");
      lines(add, "when.keywords", when?.keywords, "is 1 to 64 characters", /^.{1,64}$/);
    },
  },
  environments: {
    permission: "platform:environments.write",
    untitled: true,
    members: [
      "image",
      "resources",
      "cache",
      "volumes",
      "terminationGracePeriodSeconds",
      "audienceTokens",
    ],
    picks: () => [],
    check: (form, add) => {
      const image = (form.image as { ref?: string } | undefined)?.ref;
      if (image !== undefined && !/^\S+$/.test(image)) add("image.ref", "no space, and not empty");
      for (const volume of (form.volumes ?? []) as { name: string; mountPath: string }[]) {
        if (!volume.mountPath.startsWith("/")) {
          add(`volumes[${volume.name}].mountPath`, "an absolute path");
        }
      }
      type Token = { name: string; expirationSeconds: number };
      for (const token of (form.audienceTokens ?? []) as Token[]) {
        if (token.expirationSeconds < 600 || token.expirationSeconds > 86400) {
          add(`audienceTokens[${token.name}].expirationSeconds`, "600 to 86400");
        }
      }
    },
  },
  "security-profiles": {
    permission: "platform:securityprofiles.write",
    members: [
      "runAsUser",
      "runAsGroup",
      "fsGroup",
      "fsGroupChangePolicy",
      "runAsNonRoot",
      "capabilities",
      "privileged",
      "hostNetwork",
      "hostPID",
      "filesystem",
      "networking",
      "images",
    ],
    picks: () => [],
    check: (form, add) => {
      for (const field of ["runAsUser", "runAsGroup", "fsGroup"]) {
        if (form[field] !== undefined && !(Number(form[field]) >= 1)) add(field, "is 1 or more");
      }
      for (const field of ["privileged", "hostNetwork", "hostPID"]) {
        if (form[field] === true) add(field, "is a value the operator never allows");
      }
    },
  },
  policies: {
    permission: "platform:policies.write",
    members: ["audience"],
    picks: () => [],
    check: (form, add) => {
      const audience = (form.audience ?? []) as string[];
      lines(add, "audience", audience, "is 1 to 64 visible ASCII characters", /^[!-~]{1,64}$/);
      if (audience.includes("*") && audience.length > 1) {
        add("audience", "the value `*` is only allowed alone");
      }
    },
  },
  "tool-universes": {
    permission: "platform:tooluniverses.write",
    untitled: true,
    members: ["extends", "githubMcp", "mcpServers", "allowInsecureHttp"],
    picks: () => [],
    check: (form, add) => {
      lines(add, "extends", form.extends, "is the name of a universe", /^[a-z][a-z0-9-]{0,62}$/);
      type Server = {
        provider?: string;
        url?: string;
        include?: string[];
        when?: { keywords?: string[] };
      };
      for (const [name, server] of Object.entries(
        (form.mcpServers ?? {}) as Record<string, Server>,
      )) {
        const at = `mcpServers[${name}]`;
        if (!/^[a-z][a-z0-9-]{0,30}$/.test(name)) add(at, "the name is 1 to 31 characters");
        if (Boolean(server.provider) === (server.url !== undefined)) {
          add(at, "has exactly one of provider and url");
        } else if (server.url !== undefined) checkUrl(add, `${at}.url`, server.url);
        if (server.include?.length && !server.provider) add(`${at}.include`, "needs a provider");
        lines(add, `${at}.include`, server.include, "is 1 to 64 characters", /^.{1,64}$/);
        if (server.when && !server.when.keywords?.length)
          add(`${at}.when.keywords`, "1 to 16 words");
      }
    },
  },
  routes: {
    permission: "platform:routes.write",
    untitled: true,
    members: ["agent", "hostnames", "provider", "public", "tlsSecret"],
    picks: () => [],
    check: (form, add) => {
      const label = /^[a-z][a-z0-9-]{0,62}$/;
      for (const field of ["agent", "provider"]) {
        if (!label.test(String(form[field] ?? ""))) add(field, "is a DNS label");
      }
      if (
        form.tlsSecret !== undefined &&
        !/^[a-z0-9]([a-z0-9.-]*[a-z0-9])?$/.test(String(form.tlsSecret))
      ) {
        add("tlsSecret", "is the name of a Secret");
      }
      const hosts = (form.hostnames ?? []) as string[];
      if (hosts.length < 1 || hosts.length > 8) add("hostnames", "1 to 8 hostnames");
      lines(
        add,
        "hostnames",
        hosts,
        "is a lowercase DNS name of two or more labels",
        /^([a-z0-9]([a-z0-9-]*[a-z0-9])?\.)+[a-z0-9]([a-z0-9-]*[a-z0-9])?$/,
      );
    },
  },
};

export function validate(kind: Writable, form: Body, offered: OfferedSecret[]): FieldError[] {
  const errors: FieldError[] = [];
  const add: Add = (field, message) => errors.push({ field, message });
  const title = typeof form.title === "string" ? form.title.trim() : "";
  if (!/^[a-z][a-z0-9-]{0,62}$/.test(String(form.name))) {
    add("name", "is 1 to 63 characters: a lower-case letter, then letters, digits and `-`");
  }
  if (!kind.untitled && (!title || title.length > 128)) add("title", "is 1 to 128 characters");
  kind.check(form, add, (field, p) => {
    const known = offered.some(
      (o) => o.secret === p?.secret && (o.key === null ? Boolean(p.key) : o.key === p.key),
    );
    if (!known) add(field, "is not an offered Secret key");
  });
  return errors;
}
