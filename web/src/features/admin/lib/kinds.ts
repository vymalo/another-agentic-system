import { audienceOf } from "./agents";

/*
 * The seven kinds agents share, each as the little that differs between them: where the Platform API lists it and
 * which parts of its form the screens draw. A part that is not named here is never drawn, and a secret is only
 * ever the name of its Secret and key, which is all the API gives.
 */

/** One line of an object. `agent`: the value names an agent, and links to it. */
export type Field = { term: string; values: string[]; agent?: true };

export type SharedKind = {
  /** The path under `/v1` and under `/admin`, and Refine's resource. */
  slug: string;
  /** The member of the list answer. */
  member: string;
  label: string;
  one: string;
  /** Whether agents name it: a route is named by none. */
  usedByAgents: boolean;
  /** What tells two apart in the list. */
  summary: (form: Form) => Field[];
  /** The whole of what the form says. */
  fields: (form: Form) => Field[];
  /** How it is changed. A kind without it is read only. */
  edit?: { permission: string; fields: readonly EditField[]; empty: Form };
};

export type Form = Record<string, unknown>;

/**
 * One member of a form that the edit page draws. The others are sent back as they were read.
 * `address`: `{value}` or `{secret: {secret, key}}`. `secret`: `{secret, key}`, or absent. `url`: a string.
 * `lines`: a list of strings, or with `wrap` the object `{[wrap]: list}`, absent when the list is empty.
 * `flag`: a boolean. `headers`: by header name, `{prefix?, secret: {secret, key}}`.
 */
export type EditField = {
  key: string;
  label: string;
  type: "text" | "lines" | "address" | "secret" | "url" | "flag" | "headers";
  wrap?: string;
  required?: boolean;
  hint?: string;
};

const record = (v: unknown): Form =>
  typeof v === "object" && v !== null && !Array.isArray(v) ? (v as Form) : {};
const entries = (v: unknown) => Object.entries(record(v));
const items = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);
const strings = (v: unknown): string[] => items(v).filter((s) => typeof s === "string");
const text = (v: unknown): string | undefined =>
  typeof v === "string" || typeof v === "number" ? String(v) : undefined;

/**
 * An address without what could carry a credential: the user name, the password, the query and the fragment.
 * Text that is no address and could hold one is not drawn at all (the Platform API's own rule for its logs).
 */
export function safeUrl(value: unknown): string | undefined {
  const raw = text(value);
  if (raw === undefined) return undefined;
  try {
    const url = new URL(raw);
    if (!url.username && !url.password && !url.search && !url.hash) return raw;
    return `${url.protocol}//${url.host}${url.pathname} (parts hidden)`;
  } catch {
    return /[@?#]/.test(raw) ? "(hidden)" : raw;
  }
}

/** A secret as the API names it. */
const secretName = (v: unknown): string | undefined => {
  const { secret, key } = record(v);
  return typeof secret === "string" && typeof key === "string"
    ? `Secret ${secret}, key ${key}`
    : undefined;
};

const field = (term: string, ...values: (string | undefined)[]): Field => ({
  term,
  values: values.filter((v): v is string => v !== undefined && v !== ""),
});

const list = (term: string, values: string[]): Field => ({ term, values });

const yesNo = (term: string, v: unknown): Field =>
  field(term, typeof v === "boolean" ? (v ? "Yes" : "No") : undefined);

const set = (all: Field[]): Field[] => all.filter((f) => f.values.length > 0);

const baseUrl = (form: Form) => {
  const { value, secret } = record(form.baseUrl);
  return field("Base URL", safeUrl(value) ?? secretName(secret));
};

/** `cpu 1, memory 2Gi` */
const quantities = (v: unknown) =>
  entries(v)
    .map(([name, amount]) => `${name} ${text(amount) ?? ""}`.trim())
    .join(", ");

const keywords = (when: unknown) => strings(record(when).keywords);

export const SHARED_KINDS: readonly SharedKind[] = [
  {
    slug: "models",
    member: "models",
    label: "Models",
    one: "model",
    usedByAgents: true,
    edit: {
      permission: "platform:models.write",
      empty: { name: "", title: "", baseUrl: { value: "" }, models: [] },
      fields: [
        { key: "title", label: "Title", type: "text", required: true },
        { key: "baseUrl", label: "Base URL", type: "address", required: true },
        { key: "apiKey", label: "API key", type: "secret" },
        { key: "models", label: "Models", type: "lines", hint: "One alias on each line." },
      ],
    },
    summary: (form) => set([baseUrl(form), list("Models", strings(form.models))]),
    fields: (form) =>
      set([
        baseUrl(form),
        field("API key", secretName(form.apiKey)),
        list("Models", strings(form.models)),
        list(
          "Reasoning",
          entries(form.reasoning).map(([alias, levels]) => {
            const wire = text(record(form.reasoningWires)[alias]);
            const budgets = quantities(record(form.reasoningBudgets)[alias]);
            const how = [wire, budgets].filter(Boolean).join("; ");
            return `${alias}: ${strings(levels).join(", ")}${how ? ` (${how})` : ""}`;
          }),
        ),
      ]),
  },
  {
    slug: "tool-servers",
    member: "toolServers",
    label: "Tool servers",
    one: "tool server",
    usedByAgents: true,
    edit: {
      permission: "platform:toolproviders.write",
      empty: {
        name: "",
        title: "",
        url: "",
        headers: {},
        tools: [],
        optional: true,
        files: false,
      },
      fields: [
        { key: "title", label: "Title", type: "text", required: true },
        { key: "url", label: "URL", type: "url", required: true },
        { key: "headers", label: "Headers", type: "headers" },
        {
          key: "tools",
          label: "Tools",
          type: "lines",
          hint: "One tool on each line. None: every tool of the server.",
        },
        {
          key: "when",
          label: "Load for tasks that mention",
          type: "lines",
          wrap: "keywords",
          hint: "One word on each line. None: loaded for every run.",
        },
        { key: "optional", label: "The agent starts without it when unreachable", type: "flag" },
        { key: "files", label: "Share the files its tools return with the person", type: "flag" },
      ],
    },
    summary: (form) => set([field("URL", safeUrl(form.url))]),
    fields: (form) =>
      set([
        field("URL", safeUrl(form.url)),
        // the header's name and where its value comes from; never a value
        list(
          "Headers",
          entries(form.headers).map(
            ([name, header]) => `${name}: ${secretName(record(header).secret) ?? "set elsewhere"}`,
          ),
        ),
        list("Tools", strings(form.tools)),
        list("Loaded for tasks that mention", keywords(form.when)),
        yesNo("Optional", form.optional),
        yesNo("Shares files", form.files),
      ]),
  },
  {
    slug: "environments",
    member: "environments",
    label: "Environments",
    one: "environment",
    usedByAgents: true,
    summary: (form) => set([field("Image", text(record(form.image).ref))]),
    fields: (form) =>
      set([
        field("Image", text(record(form.image).ref)),
        list(
          "Resources",
          entries(form.resources).map(([name, amounts]) => `${name}: ${quantities(amounts)}`),
        ),
        list(
          "Volumes",
          items(form.volumes).map((v) => {
            const { name, mountPath, scope, source } = record(v);
            const kind = Object.keys(record(source)).join(", ");
            return `${text(name)} at ${text(mountPath)} (${text(scope)}, ${kind})`;
          }),
        ),
        list(
          "Audience tokens",
          items(form.audienceTokens).map((t) => {
            const { name, audience, mountPath, expirationSeconds } = record(t);
            return `${text(name)} for ${text(audience)} at ${text(mountPath)}, ${text(expirationSeconds)} s`;
          }),
        ),
        field("Cache claim", text(record(form.cache).existingClaim)),
        field("Termination grace (s)", text(form.terminationGracePeriodSeconds)),
      ]),
  },
  {
    slug: "security-profiles",
    member: "securityProfiles",
    label: "Security profiles",
    one: "security profile",
    usedByAgents: true,
    summary: (form) => set([field("Runs as user", text(form.runAsUser))]),
    fields: (form) =>
      set([
        field("Runs as user", text(form.runAsUser)),
        field("Runs as group", text(form.runAsGroup)),
        field("File system group", text(form.fsGroup)),
        field("File system group change", text(form.fsGroupChangePolicy)),
        yesNo("Must not run as root", form.runAsNonRoot),
        yesNo("Privileged", form.privileged),
        yesNo("Host network", form.hostNetwork),
        yesNo("Host PID", form.hostPID),
        list("Capabilities dropped", strings(record(form.capabilities).drop)),
        yesNo("Host paths allowed", record(form.filesystem).allowHostPath),
        yesNo("Images need a digest", record(form.images).requireDigest),
        field("Default egress", text(record(form.networking).defaultEgress)),
      ]),
  },
  {
    slug: "tool-universes",
    member: "toolUniverses",
    label: "Tool universes",
    one: "tool universe",
    usedByAgents: true,
    summary: (form) =>
      set([
        list("Servers", Object.keys(record(form.mcpServers))),
        list("Builds on", strings(form.extends)),
      ]),
    fields: (form) =>
      set([
        list("Builds on", strings(form.extends)),
        list(
          "Servers",
          entries(form.mcpServers).map(([name, server]) => {
            const { provider, url, include, optional, files, when } = record(server);
            const more = [
              strings(include).length > 0 ? `tools ${strings(include).join(", ")}` : "",
              optional === true ? "optional" : "",
              files === true ? "shares files" : "",
              keywords(when).length > 0 ? `on demand: ${keywords(when).join(", ")}` : "",
            ].filter(Boolean);
            const from = typeof provider === "string" ? `tool server ${provider}` : safeUrl(url);
            return `${name}: ${[from, ...more].filter(Boolean).join("; ")}`;
          }),
        ),
        list(
          "GitHub tool sidecar",
          entries(form.githubMcp).map(([name, value]) => `${name} ${text(value) ?? String(value)}`),
        ),
        yesNo("Plain HTTP allowed", form.allowInsecureHttp),
      ]),
  },
  {
    slug: "policies",
    member: "policies",
    label: "Policies",
    one: "policy",
    usedByAgents: true,
    edit: {
      permission: "platform:policies.write",
      empty: { name: "", title: "", audience: [] },
      fields: [
        { key: "title", label: "Title", type: "text", required: true },
        {
          key: "audience",
          label: "Audience",
          type: "lines",
          hint: "One role on each line. `*` alone admits everyone. None: administrators only.",
        },
      ],
    },
    summary: (form) => set([field("Audience", audienceOf(strings(form.audience)))]),
    fields: (form) => set([field("Audience", audienceOf(strings(form.audience)))]),
  },
  {
    slug: "routes",
    member: "routes",
    label: "Routes",
    one: "route",
    usedByAgents: false,
    summary: (form) =>
      set([field("Agent", text(form.agent)), list("Hostnames", strings(form.hostnames))]),
    fields: (form) =>
      set([
        { ...field("Agent", text(form.agent)), agent: true },
        field("Provider", text(form.provider)),
        list("Hostnames", strings(form.hostnames)),
        yesNo("Public", form.public ?? false),
        field("TLS Secret", text(form.tlsSecret)),
      ]),
  },
];

export const sharedKind = (slug: string): SharedKind | undefined =>
  SHARED_KINDS.find((k) => k.slug === slug);
