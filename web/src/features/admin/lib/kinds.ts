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
  edit?: { permission: string; fields: readonly EditField[]; empty: Form; intro?: string };
};

export type Form = Record<string, unknown>;

/**
 * One member of a form that the edit page draws. The others are sent back as they were read.
 * `address`: `{value}` or `{secret: {secret, key}}`. `secret`: `{secret, key}`, or absent. `url`: a string.
 * `lines`: a list of strings, or with `wrap` the object `{[wrap]: list}`, absent when the list is empty.
 * `flag`: a boolean. `headers`: by header name, `{prefix?, secret: {secret, key}}`. `number`, `select`: what
 * they say. `shared`: the name of a shared object, or absent (`pick` says what can be chosen). `image`: a reference. `group`: an object of `items`; `list`: an array of objects of `items`, each item's
 * `key` a dotted path. `wrap` (text, image, flag, lines): the value is that member of an object.
 */
export type FieldType =
  | "text"
  | "number"
  | "select"
  | "lines"
  | "address"
  | "secret"
  | "url"
  | "image"
  | "flag"
  | "headers"
  | "group"
  | "list"
  | "map"
  | "shared"
  | "file"
  | "env";

export type EditField = {
  key: string;
  label: string;
  type: FieldType;
  wrap?: string;
  items?: readonly EditField[];
  /** A `select`'s values and their words. */
  options?: readonly (readonly [string, string])[];
  /** A `list`: what one row is called, and a new one. */
  row?: string;
  blank?: Form;
  /** A `flag`: what being off weakens, said beside it. */
  offNote?: string;
  /** A `flag` in an optional member: off again, a member that was not there is not sent. */
  absentWhenOff?: true;
  required?: boolean;
  hint?: string;
  /** Said under the hint when what is chosen gives more reach. */
  note?: string;
  /** A `shared`: the names to choose from, and whether they could be read. */
  pick?: {
    state: "loading" | "ready" | "forbidden" | "failed";
    names: readonly string[];
    retry: () => void;
  };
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
    // `user:password@host` reads as the scheme `user:`: only http and https have their parts where they look.
    if (!/^https?:$/.test(url.protocol)) return /[@?#]/.test(raw) ? "(hidden)" : raw;
    if (!url.username && !url.password && !url.search && !url.hash) return raw;
    return `${url.protocol}//${url.host}${url.pathname} (parts hidden)`;
  } catch {
    return /[@?#]/.test(raw) ? "(hidden)" : raw;
  }
}

/**
 * A list that was read with something in it that may be a credential. It stays in the draft in this shape, which no
 * control draws and no typing makes, so only what was read is ever hidden.
 */
export type KeptList = { keptHidden: unknown[] };

export const isKeptList = (v: unknown): v is KeptList => Array.isArray(record(v).keptHidden);

/** A variable's plain value as it was read: it may be a credential, so it stays in this shape until replaced. */
export type KeptValue = { keptValue: string };

export const isKeptValue = (v: unknown): v is KeptValue => typeof record(v).keptValue === "string";

/**
 * An image reference, drawn only when it is one: a repository, an optional tag and digest. Anything else (a user
 * name in front of an `@`, a query) could hold a credential and is not drawn.
 */
export const isImageRef = (v: unknown): boolean =>
  typeof v === "string" && /^[A-Za-z0-9._\-/:]*(@sha256:[0-9a-f]{64})?$/.test(v);

export const safeImage = (v: unknown): string | undefined => {
  const raw = text(v);
  return raw === undefined || isImageRef(raw) ? raw : "(hidden)";
};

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
    edit: {
      permission: "platform:environments.write",
      empty: { name: "", volumes: [] },
      fields: [
        { key: "image", label: "Image", type: "image", wrap: "ref", hint: "None: the operator's." },
        {
          key: "resources",
          label: "Resources",
          type: "group",
          items: [
            { key: "requests.cpu", label: "CPU request", type: "text" },
            { key: "requests.memory", label: "Memory request", type: "text" },
            { key: "limits.cpu", label: "CPU limit", type: "text" },
            { key: "limits.memory", label: "Memory limit", type: "text" },
          ],
        },
        { key: "cache", label: "Cache claim", type: "text", wrap: "existingClaim" },
        {
          key: "volumes",
          label: "Volumes",
          type: "list",
          row: "volume",
          blank: {
            name: "",
            scope: "agent",
            mountPath: "",
            source: { persistent: { size: "" } },
          },
          items: [
            { key: "name", label: "Name", type: "text", required: true },
            {
              key: "scope",
              label: "Shared by",
              type: "select",
              required: true,
              options: [["agent", "The runs of one agent"]],
            },
            { key: "mountPath", label: "Mount path", type: "text", required: true },
            { key: "source.persistent.size", label: "Size", type: "text", required: true },
            { key: "source.persistent.storageClass", label: "Storage class", type: "text" },
            { key: "source.persistent.perReplica", label: "One claim per replica", type: "flag" },
          ],
        },
        {
          key: "audienceTokens",
          label: "Audience tokens",
          type: "list",
          row: "token",
          blank: { name: "", audience: "", expirationSeconds: 3600, mountPath: "" },
          items: [
            { key: "name", label: "Name", type: "text", required: true },
            { key: "audience", label: "Audience", type: "text", required: true },
            { key: "expirationSeconds", label: "Lifetime (s)", type: "number", required: true },
            { key: "mountPath", label: "Mount path", type: "text", required: true },
          ],
        },
        {
          key: "terminationGracePeriodSeconds",
          label: "Termination grace (s)",
          type: "number",
        },
      ],
    },
    summary: (form) => set([field("Image", safeImage(record(form.image).ref))]),
    fields: (form) =>
      set([
        field("Image", safeImage(record(form.image).ref)),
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
    edit: {
      permission: "platform:securityprofiles.write",
      empty: { name: "", title: "" },
      // the operator's fixed hardening, in words: the form cannot loosen it, so it has no control for it
      intro:
        "Every agent runs as a non-root user, never privileged, with all capabilities dropped, without the host's network, processes or files. A profile cannot loosen this. What an agent may reach is not limited by its network policy.",
      fields: [
        { key: "title", label: "Title", type: "text", required: true },
        { key: "runAsUser", label: "Runs as user", type: "number", hint: "None: 10001." },
        { key: "runAsGroup", label: "Runs as group", type: "number", hint: "None: 10001." },
        { key: "fsGroup", label: "File system group", type: "number", hint: "None: 10001." },
        {
          key: "fsGroupChangePolicy",
          label: "File system group change",
          type: "select",
          options: [
            ["OnRootMismatch", "Only when the top folder does not match"],
            ["Always", "Always"],
          ],
        },
        {
          key: "images",
          label: "Images need a digest",
          type: "flag",
          wrap: "requireDigest",
          offNote: "Off: agents may run an image that is not pinned to a @sha256 digest.",
        },
      ],
    },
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
    edit: {
      permission: "platform:tooluniverses.write",
      empty: { name: "", extends: [], mcpServers: {}, allowInsecureHttp: false },
      intro:
        "A change reaches every agent that uses this universe, and every universe that builds on it.",
      fields: [
        {
          key: "extends",
          label: "Builds on",
          type: "lines",
          hint: "One universe on each line, in the order they apply: a later one wins. Every server of these universes comes with this one.",
        },
        {
          key: "githubMcp",
          label: "GitHub tool sidecar",
          type: "flag",
          wrap: "sidecar",
          absentWhenOff: true,
          hint: "On: every agent that uses this universe gets the read-only GitHub tool server.",
        },
        {
          key: "mcpServers",
          label: "Servers",
          type: "map",
          row: "server",
          blank: {},
          items: [
            {
              key: "provider",
              label: "Tool server",
              type: "text",
              hint: "By name. The agents get its tools and send it their calls. Give this or an address.",
            },
            {
              key: "url",
              label: "Address",
              type: "url",
              hint: "The agents call this address and read what it answers. A server that needs a header is a tool server.",
            },
            {
              key: "include",
              label: "Tools to keep",
              type: "lines",
              hint: "One on each line, with a tool server only. Empty: every tool the tool server offers.",
            },
            {
              key: "optional",
              label: "Optional",
              type: "flag",
              hint: "On: an agent starts without it when it cannot be reached.",
            },
            {
              key: "files",
              label: "Share files",
              type: "flag",
              hint: "On: images, audio and files it returns are shared with the person as files of the run.",
            },
            {
              key: "when.keywords",
              label: "Words that load it",
              type: "lines",
              hint: "One on each line. Empty: loaded for every run.",
            },
          ],
        },
        {
          key: "allowInsecureHttp",
          label: "Allow plain http:// addresses",
          type: "flag",
          hint: "On: plain http:// is accepted for every MCP server of an agent that names this universe, and credentials can cross the network unencrypted. It is not inherited from a universe built on.",
        },
      ],
    },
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
          entries(form.githubMcp).map(
            ([name, value]) =>
              `${name} ${(name === "host" ? safeUrl(value) : text(value)) ?? String(value)}`,
          ),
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
    edit: {
      permission: "platform:routes.write",
      empty: { name: "", agent: "", provider: "", hostnames: [], public: false },
      fields: [
        {
          key: "agent",
          label: "Agent",
          type: "text",
          required: true,
          hint: "The agent these hostnames reach. It must serve A2A with a bearer token, which callers still need.",
        },
        {
          key: "provider",
          label: "Route provider",
          type: "text",
          required: true,
          hint: "A name from the operator's file. The provider decides what stands in front of the agent.",
        },
        {
          key: "hostnames",
          label: "Hostnames",
          type: "lines",
          hint: "One on each line, 1 to 8. Anyone who can reach these names reaches the agent.",
        },
        {
          key: "public",
          label: "Public",
          type: "flag",
          hint: "On: reachable beyond the cluster's own network; refused unless the provider allows it. Off does not by itself keep it inside: the provider's ingress decides.",
        },
        {
          key: "tlsSecret",
          label: "TLS Secret",
          type: "text",
          hint: "The name of a TLS Secret of the namespace, never its contents.",
        },
      ],
    },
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
