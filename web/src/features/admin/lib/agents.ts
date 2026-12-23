import type { AgentDetail, AgentKind, AgentSummary } from "@/lib/platform/types";

/* The words of an agent that the list and the agent's page both say. */

export const KINDS: Record<AgentKind, string> = {
  coder: "Coder",
  folder: "Folder agent",
  a2a: "A2A image",
};

/** Why an agent is not ready: the first condition that is false (the API's own order). */
export function reasonOf(agent: AgentSummary): string | null {
  if (agent.state === "ready" || agent.state === "suspended") return null;
  const condition = agent.conditions.find((c) => c.status === "False");
  return condition ? condition.message || condition.reason : null;
}

export function audienceOf(audience: string[] | null): string {
  if (audience === null || audience.length === 0) return "Administrators only";
  return audience.includes("*") ? "Everyone" : audience.join(", ");
}

/** `2026-11-14T10:00:05Z` as `2026-11-14 10:00 UTC`; the same for every reader. */
export function moment(iso: string): string {
  const at = new Date(iso);
  return Number.isNaN(at.getTime())
    ? iso
    : `${at.toISOString().slice(0, 16).replace("T", " ")} UTC`;
}

type Form = Record<string, unknown>;

const record = (v: unknown): Form | undefined =>
  typeof v === "object" && v !== null && !Array.isArray(v) ? (v as Form) : undefined;

/** The agent's form as the API gave it, every member of it: what a save sends back. None: YAML only. */
export function formOf(agent: AgentDetail): Form | undefined {
  if (!("form" in agent.representation)) return undefined;
  return record(record(agent.representation.form)?.form);
}

/** Whether the form names a Secret key, at the places the API looks: a save then needs `platform:secrets.pick`. */
export function namesAgentSecret(form: Form): boolean {
  const kind = record(form.agent);
  const env = Array.isArray(kind?.env) ? kind.env : [];
  return [
    record(kind?.github)?.privateKey,
    record(kind?.references)?.secret,
    ...env.map((entry) => record(entry)?.secret),
    record(form.a2aCardSigning)?.key,
  ].some((pick) => record(pick) !== undefined);
}
