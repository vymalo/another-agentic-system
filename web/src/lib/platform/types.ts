/*
 * The shapes of the Platform API that the web reads, written by hand from its OpenAPI document. The mock's answers
 * are typed with these and checked against that document (`mock/platform.test.ts`).
 */

export type Me = {
  /** The token's `platform:*` roles: a hint for what to draw, never a check. */
  permissions: string[];
};

export type Condition = {
  type: string;
  status: "True" | "False" | "Unknown";
  reason: string;
  message: string;
  lastTransitionTime: string;
  observedGeneration?: number;
};

export type AgentKind = "coder" | "folder" | "a2a";

export type AgentState = "saving" | "blocked" | "degraded" | "ready" | "suspended" | "deleting";

export type AgentSummary = {
  name: string;
  title: string | null;
  description: string | null;
  kind: AgentKind | null;
  state: AgentState;
  suspend: boolean;
  deleting: boolean;
  managedBy: "dashboard" | "gitops";
  /** Who may use it; `null` is administrators only. */
  audience: string[] | null;
  tags: string[];
  conditions: Condition[];
  configDigest: string | null;
};

export type AgentList = { agents: AgentSummary[] };

/** A form cannot say this part of the object, so it can only be read as YAML. */
export type Unrepresentable = { object: string; path: string; reason: string };

export type AgentDetail = AgentSummary & {
  /** The operator's own status, passed through: any of its members may be absent. */
  status: {
    conditions?: Condition[];
    endpoints?: Record<string, unknown>;
    runtime?: { phase?: string; replicas?: number };
  } | null;
  configStatus: { conditions?: Condition[]; observedGeneration?: number } | null;
  /** The form is for the edit screens: the read screens only tell the two apart. */
  representation: { form: Record<string, unknown> } | { yamlOnly: Unrepresentable[] };
};

export type AgentEvent = {
  type: string;
  reason: string;
  /** The cluster's own text: untrusted, drawn as text only. */
  message: string;
  object: { kind: string; name: string };
  by: "uid" | "name";
  count: number;
  firstSeen: string;
  lastSeen: string;
};

export type AgentEvents = { events: AgentEvent[]; incomplete: boolean };

export type RevisionSummary = {
  name: string;
  number: number;
  service: string;
  configRef: string | null;
  digest: string | null;
  harness: string | null;
  image: string | null;
  conditions: Condition[];
};

export type RevisionList = { revisions: RevisionSummary[] };

/** One object of a kind that agents share (a model, a tool server, …), as its `GET` and its list answer it. */
export type SharedObject = {
  name: string;
  title: string | null;
  managedBy: "dashboard" | "gitops";
  deleting: boolean;
  /** The agents that name it. A route is named by none. */
  usedBy: string[];
  usedByCount: number;
  /** What the operator observed; absent before it wrote anything. */
  status?: {
    conditions: Condition[];
    usedBy: string[];
    observedGeneration?: number;
    /** The tools of a tool server the deployment probes. */
    probe?: { tools: string[]; toolsMore?: number; incomplete?: boolean };
  };
  /** The form, whose shape is the kind's, or why the object has none. A secret is in it by name only. */
  representation: { form: Record<string, unknown> } | { yamlOnly: Unrepresentable[] };
};

/** A form field the API refused (422), by its path in the form: `title`, `baseUrl.value`, `models[1]`. */
export type FieldError = { field: string; message: string };

/** A Secret key the forms may name. Never a value. `key` null: the Secret takes any key name, typed by hand. */
export type OfferedSecret = { externalSecret: string; secret: string; key: string | null };

export type SecretKeys = { offerLabel: string; keys: OfferedSecret[] };

/** `GET /v1/info`: what this deployment offers. A Secret is in it by name only. */
export type Info = {
  version: string;
  namespace: string;
  offerLabel: string;
  /** The deployment's defaults for a new agent, as its configuration says them: the other members are read one by one. */
  defaults: {
    maxAccessTier?: string;
    allowedImageRegistries?: string[] | null;
    [member: string]: unknown;
  };
  runPodSizeClasses: string[];
  reasoningEfforts: string[];
  limits: { maxBodyBytes: number };
};
