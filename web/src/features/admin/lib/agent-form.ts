import { type EditField, type Form, isKeptList, isKeptValue, safeUrl } from "./kinds";

/*
 * The agent forms on the edit page. The Platform API's form is nested; the page's is flat, one member for each box,
 * one for each file of a folder and one for each variable of an A2A image, so that a conflict and a refusal are
 * said box by box. What no box draws stays where it was.
 */

export type AgentFormKind = "coder" | "folder" | "a2a";

export const isFormKind = (v: unknown): v is AgentFormKind =>
  v === "coder" || v === "folder" || v === "a2a";

const record = (v: unknown): Form =>
  typeof v === "object" && v !== null && !Array.isArray(v) ? (v as Form) : {};
const at = (value: unknown, path: string) =>
  path.split(".").reduce<unknown>((v, key) => record(v)[key], value);

/** `form` with the value at `path`; `undefined` takes it out, and the objects that leaves empty. */
function put(form: Form, path: string, value: unknown): Form {
  const [key = "", ...rest] = path.split(".");
  const next = rest.length ? put(record(form[key]), rest.join("."), value) : value;
  const result = { ...form };
  if (next === undefined || (rest.length && Object.keys(record(next)).length === 0)) {
    delete result[key];
  } else result[key] = next;
  return result;
}

const number = (key: string, label: string, hint?: string): EditField => ({
  key,
  label,
  type: "number",
  hint,
});
const onOff = (key: string, label: string, hint: string): EditField => ({
  key,
  label,
  type: "select",
  options: [
    ["true", "On"],
    ["false", "Off"],
  ],
  hint,
});

/** The members the form keeps as words, and the API as booleans. */
const BOOLEANS = ["agent.prDraft", "agent.languageServers"];

const EVERY: readonly EditField[] = [
  { key: "title", label: "Title", type: "text", required: true },
  { key: "description", label: "Description", type: "text" },
  { key: "tags", label: "Tags", type: "lines", hint: "One on each line: words joined by `-`." },
  {
    key: "model.endpoint",
    label: "Model endpoint",
    type: "select",
    hint: "The model service. It receives the agent's prompts, the code it reads included.",
  },
  {
    key: "model.model",
    label: "Model alias",
    type: "text",
    required: true,
    hint: "A name the endpoint offers.",
  },
  {
    key: "agent.github.appId",
    label: "GitHub App client ID",
    type: "text",
    required: true,
    hint: "Public, not a secret.",
  },
  {
    key: "agent.github.privateKey",
    label: "GitHub App private key",
    type: "secret",
    required: true,
    hint: "Picked by name. The coder holds it, and with it what the App may do.",
  },
  {
    key: "agent.github.owners",
    label: "Owners",
    type: "lines",
    hint: "One GitHub login on each line. The coder may act on their repositories that the App is installed on.",
  },
  {
    key: "agent.createRepoOwners",
    label: "May create repositories under",
    type: "lines",
    hint: "Owners from the list above. Empty: it cannot create repositories.",
  },
  {
    key: "agent.maxAccessTier",
    label: "Highest access a person may pick",
    type: "select",
    options: [
      ["plan", "Plan"],
      ["edits", "Edits"],
      ["auto", "Auto"],
      ["bypass", "Bypass"],
    ],
    hint: "None: auto, or the deployment's limit when lower. Plan only reads. Edits also pushes and opens pull requests. Auto also merges and creates repositories. Bypass also renames and deletes them, with no consent form.",
  },
  {
    key: "agent.runPodSizeClass",
    label: "Run pods",
    type: "select",
    hint: "A size: commands run in pods of their own. None: they run next to the App's private key, and the access levels are no boundary against a command.",
  },
  {
    key: "agent.references.from",
    label: "Reference repositories",
    type: "select",
    options: [
      ["configMap", "Listed in a ConfigMap"],
      ["secret", "Listed in a Secret"],
    ],
    hint: "Repositories the coder may read and never write.",
  },
  { key: "agent.references.name", label: "ConfigMap", type: "text", required: true },
  { key: "agent.references.key", label: "Key in the ConfigMap", type: "text", required: true },
  {
    key: "agent.references.secret",
    label: "Secret with the references",
    type: "secret",
    required: true,
  },
  {
    key: "toolServers",
    label: "Tool servers",
    type: "lines",
    hint: "One name on each line. The agent gets each one's tools and sends it its calls.",
  },
  {
    key: "allowInsecureHttp",
    label: "Allow plain http:// tool servers",
    type: "flag",
    hint: "On: every tool server of this agent may use plain http://, and credentials can cross the network unencrypted.",
  },
  {
    key: "audience",
    label: "Who may use it",
    type: "lines",
    hint: "One role on each line, such as agent.use:<name>. `*` alone admits everyone. None: administrators only.",
  },
  {
    key: "image",
    label: "Image",
    type: "image",
    hint: "None: the operator's coder image. Whatever runs here holds the App's private key.",
  },
  onOff("agent.languageServers", "Language server tools", "None: on."),
  onOff("agent.prDraft", "Pull requests as drafts", "None: the coder's own."),
  number("agent.workers", "Runs at once", "1 to 16."),
  { key: "agent.opencodeModel", label: "OpenCode model", type: "text" },
  number("maxParallelToolCalls", "Tool calls at once", "1 to 32."),
  number("sessions.maxOpen", "Sessions open at once"),
  number("sessions.maxWorking", "Rounds working at once"),
  number("sessions.maxRounds", "Rounds in one session"),
  number("sessions.idleDays", "Days an idle session is kept"),
  number("uploadsInlineMaxBytes", "Largest file sent inline (bytes)"),
  {
    key: "idleTimeout",
    label: "Sleep when idle for",
    type: "text",
    hint: "1m to 24h, such as 10m. None: it never sleeps.",
  },
  {
    key: "a2aPush.allowedUrls",
    label: "Webhooks a client may name",
    type: "lines",
    hint: "One https prefix or host on each line. The agent sends task notifications there. Empty: off.",
  },
  number("a2aPush.giveUpAfterSecs", "Give up on a webhook after (s)"),
  number("a2aPush.requestTimeoutSecs", "Webhook timeout (s)"),
  {
    key: "a2aCardSigning.key",
    label: "Card signing key",
    type: "secret",
    hint: "The private key that signs the agent's card. None: the card is not signed.",
  },
  { key: "a2aCardSigning.keyId", label: "Signing key ID", type: "text" },
  { key: "a2aCardSigning.jku", label: "Key set address", type: "url" },
];

/** The boxes of the other two kinds that a coder has none of. */
const OWN: readonly EditField[] = [
  {
    key: "agent.maxAccessTier",
    label: "Highest access a person may pick",
    type: "select",
    options: [
      ["plan", "Plan"],
      ["edits", "Edits"],
      ["auto", "Auto"],
      ["bypass", "Bypass"],
    ],
    hint: "How far a person may let it act on its own in one message. None: auto, or the deployment's limit when lower.",
  },
  {
    key: "agent.image",
    label: "Image",
    type: "image",
    required: true,
    hint: "It serves the agent and reads every variable below. Name a tag or a digest.",
  },
  { key: "agent.port", label: "Port", type: "number", hint: "None: 8080." },
  {
    key: "agent.cardPath",
    label: "Card path",
    type: "text",
    hint: "Where it serves its agent card. None: the platform's default.",
  },
  {
    key: "agent.healthPath",
    label: "Health path",
    type: "text",
    hint: "Answers 200 while it serves.",
  },
];

const keys = (...lists: string[][]) => lists.flat();
const BASE = ["title", "description", "tags"];
const ADAM = EVERY.map((f) => f.key).filter((k) => !k.startsWith("agent.") && !BASE.includes(k));

/** The boxes of each kind, in the order they are drawn. */
const KIND_KEYS: Record<AgentFormKind, readonly string[]> = {
  coder: EVERY.map((f) => f.key),
  folder: keys(BASE, ["model.endpoint", "model.model", "agent.maxAccessTier"], ADAM.slice(2)),
  a2a: keys(BASE, ["audience", "agent.image", "agent.port", "agent.cardPath", "agent.healthPath"]),
};

const FOLDER_HINTS: Record<string, string> = {
  image: "None: the operator's agent image. It runs the agent and sees what the agent sees.",
  "model.endpoint": "The model service. It receives the agent's prompts and files.",
};

/** The fields of a kind, before anything is taken away. */
const fieldsOfKind = (kind: AgentFormKind): EditField[] =>
  KIND_KEYS[kind].map((key) => {
    const own = kind === "coder" ? undefined : OWN.find((f) => f.key === key);
    const field = own ?? (EVERY.find((f) => f.key === key) as EditField);
    const hint = kind === "folder" ? FOLDER_HINTS[key] : undefined;
    return hint ? { ...field, hint } : field;
  });

export const FILE_PREFIX = "agent.files[";
export const ENV_PREFIX = "agent.env[";
/** The name inside `agent.files[…]` or `agent.env[…]`. */
export const inside = (key: string) => key.slice(key.indexOf("[") + 1, -1);

const fileField = (key: string): EditField => ({
  key,
  label: `File ${inside(key)}`,
  type: "file",
});

const envField = (key: string): EditField => ({
  key,
  label: `Variable ${inside(key)}`,
  type: "env",
});

export const fileKeys = (draft: Form) =>
  Object.keys(draft).filter((k) => k.startsWith(FILE_PREFIX));
export const envKeys = (draft: Form) => Object.keys(draft).filter((k) => k.startsWith(ENV_PREFIX));

/** A variable as the page holds it. */
function envValue({ value, secret }: Form): unknown {
  if (secret !== undefined && secret !== null) return { secret };
  return typeof value === "string" ? { keptValue: value } : { value: "" };
}

/** Every name once: otherwise two variables would become one. */
const named = (env: unknown[]) => {
  const names = env.map((v) => record(v).name);
  return names.every((n) => typeof n === "string") && new Set(names).size === names.length;
};

const WEBHOOKS = "a2aPush.allowedUrls";

/** A webhook address with a user name or a query in it could hold a credential: the list read is then not drawn. */
const holdsHidden = (urls: unknown) => Array.isArray(urls) && urls.some((u) => safeUrl(u) !== u);

const kindOf = (form: Form): AgentFormKind => {
  const kind = at(form, "agent.kind");
  return isFormKind(kind) ? kind : "coder";
};

/** The API's form as the page's. A member a box draws moves to its own key; `null` is the same as absent. */
export function flatten(form: Form): Form {
  const kind = kindOf(form);
  let rest = form;
  const flat: Form = {};
  for (const key of KIND_KEYS[kind]) {
    const value = at(form, key);
    if (value === undefined) continue;
    rest = put(rest, key, undefined);
    if (value === null) continue;
    flat[key] = BOOLEANS.includes(key) ? String(value) : value;
    if (key === WEBHOOKS && holdsHidden(value)) flat[key] = { keptHidden: value };
  }
  const files = at(form, "agent.files");
  if (kind === "folder" && files !== undefined) {
    rest = put(rest, "agent.files", undefined);
    // the instructions first, then by name: the answer's own order is the wire's
    const first = (path: string) => (path === "instructions.md" ? 0 : 1);
    const sorted = Object.entries(record(files)).sort(
      ([a], [b]) => first(a) - first(b) || a.localeCompare(b),
    );
    for (const [path, content] of sorted) {
      flat[`${FILE_PREFIX}${path}]`] = content;
    }
  }
  const env = at(form, "agent.env");
  if (kind === "a2a" && Array.isArray(env) && named(env)) {
    rest = put(rest, "agent.env", undefined);
    for (const variable of env.map(record)) {
      flat[`${ENV_PREFIX}${variable.name}]`] = envValue(variable);
    }
  }
  return { ...rest, ...flat };
}

/** The variables as the API takes them, in the page's order. */
const envOf = (flat: Form) =>
  envKeys(flat).map((key) => {
    const value = flat[key];
    return {
      name: inside(key),
      ...(isKeptValue(value) ? { value: value.keptValue } : record(value)),
    };
  });

/** The page's form as the API's. */
export function unflatten(flat: Form): Form {
  const kind = kindOf(flat);
  const drawn = KIND_KEYS[kind];
  const own = (k: string) =>
    !drawn.includes(k) && !k.startsWith(FILE_PREFIX) && !k.startsWith(ENV_PREFIX);
  let form = Object.fromEntries(Object.entries(flat).filter(([k]) => own(k)));
  form = put(form, "agent.kind", kind);
  const from = flat["agent.references.from"];
  if (kind === "coder" && from === undefined) form = put(form, "agent.references", undefined);
  for (const key of drawn) {
    let value = flat[key];
    if (value === undefined) continue;
    if (key.startsWith("agent.references.") && key !== "agent.references.from") {
      if ((key === "agent.references.secret") !== (from === "secret") || from === undefined) {
        continue;
      }
    }
    if (BOOLEANS.includes(key)) value = value === "true";
    if (isKeptList(value)) value = value.keptHidden;
    // an address or image emptied, and a list of webhooks emptied: not sent; the API names a missing A2A image
    if (value === "" && (key === "a2aCardSigning.jku" || key === "image")) continue;
    if (key === WEBHOOKS && Array.isArray(value) && value.length === 0) continue;
    form = put(form, key, value);
  }
  // not by path: a file's name has dots in it
  const agent = () => record(form.agent);
  if (kind === "folder") {
    const files = fileKeys(flat).map((k) => [inside(k), flat[k]]);
    form = { ...form, agent: { ...agent(), files: Object.fromEntries(files) } };
  }
  if (kind === "a2a") {
    if (agent().image === undefined) form = put(form, "agent.image", "");
    // a list that was not taken apart is kept: nothing beside it replaces it
    if (envKeys(flat).length && agent().env === undefined) {
      form = { ...form, agent: { ...agent(), env: envOf(flat) } };
    }
  }
  return form;
}

/** A shared object stands for these: the Platform API refuses both, so there is no box. */
const STOOD_FOR: Record<string, readonly string[]> = {
  environment: ["image"],
  toolUniverse: ["toolServers", "allowInsecureHttp"],
  policy: ["audience"],
};

export type Offered = {
  endpoints: readonly string[];
  classes: readonly string[];
  /** The deployment's highest access tier: the Platform API refuses a higher one. */
  maxTier?: string;
  /** Whether an agent may pin an image at all. */
  images?: boolean;
};

const TIERS = ["plan", "edits", "auto", "bypass"];

/** The boxes of this draft, with what can be chosen now. */
export function agentFields(draft: Form, offered: Offered): EditField[] {
  const stood = Object.entries(STOOD_FOR).flatMap(([member, keys]) => (draft[member] ? keys : []));
  const from = draft["agent.references.from"];
  const kind = kindOf(draft);
  const boxes = fieldsOfKind(kind)
    .filter(({ key }) => {
      if (stood.includes(key)) return false;
      if (key === "image") return offered.images !== false || draft[key] !== undefined;
      // the two numbers beside it hide nothing, and stay
      if (key === WEBHOOKS && isKeptList(draft[key])) return false;
      if (key === "agent.references.name" || key === "agent.references.key")
        return from === "configMap";
      if (key === "agent.references.secret") return from === "secret";
      // nothing to choose and nothing chosen: no box
      if (key === "agent.runPodSizeClass") {
        return offered.classes.length > 0 || draft[key] !== undefined;
      }
      return true;
    })
    .map((field) => {
      if (field.key === "model.endpoint") {
        return { ...field, options: offered.endpoints.map((e) => [e, e] as const) };
      }
      if (field.key === "agent.runPodSizeClass") {
        return { ...field, options: offered.classes.map((c) => [c, c] as const) };
      }
      if (field.key === "agent.maxAccessTier") {
        const cap = TIERS.indexOf(offered.maxTier ?? "auto");
        return { ...field, options: field.options?.filter(([tier]) => TIERS.indexOf(tier) <= cap) };
      }
      return field;
    });
  if (kind === "folder") return [...fileKeys(draft).map(fileField), ...boxes];
  if (kind === "a2a") return [...boxes, ...envKeys(draft).map(envField)];
  return boxes;
}

/** The names of what no box draws, down to the values, as paths. */
export function agentUndrawn(flat: Form, fields: readonly EditField[]): string[] {
  const drawn = new Set(fields.map((f) => f.key));
  // drawn file by file and variable by variable, a removed one included
  const kind = kindOf(flat);
  if (kind === "folder") drawn.add("agent.files");
  if (kind === "a2a" && !at(flat, "agent.env")) drawn.add("agent.env");
  const names: string[] = [];
  const walk = (value: unknown, path: string) => {
    if (value === null || value === undefined || drawn.has(path)) return;
    const members = Object.entries(record(value));
    if (members.length === 0) names.push(path);
    else for (const [key, child] of members) walk(child, `${path}.${key}`);
  };
  for (const [key, value] of Object.entries(unflatten(flat))) {
    if (key !== "name") walk(value, key);
  }
  return names.filter((n) => n !== "agent.kind");
}
