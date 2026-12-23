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
