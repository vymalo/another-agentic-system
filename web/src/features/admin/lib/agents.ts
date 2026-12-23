import type { AgentKind, AgentSummary } from "@/lib/platform/types";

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
