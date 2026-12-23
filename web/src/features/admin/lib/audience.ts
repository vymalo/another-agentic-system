/*
 * An agent's audience as the chat reads it (ADR 0045; `AgentAudience::from_values` in the orchestrator): a set of
 * roles-claim values. None, or a list the contract calls malformed, is administrators only; `*` alone is everyone
 * whose role may use agents; else the people who hold one of the values, and administrators. A person's own cloud
 * agent is for that person, whatever its audience says.
 */

export type Reach = { kind: "admins" } | { kind: "everyone" } | { kind: "roles"; roles: string[] };

const VALUE = /^[!-~]{1,64}$/;

export function reachOf(audience: unknown): Reach {
  if (!Array.isArray(audience)) return { kind: "admins" };
  const values = [...new Set(audience as unknown[])];
  if (values.length === 0 || values.length > 32) return { kind: "admins" };
  if (!values.every((v): v is string => typeof v === "string" && VALUE.test(v))) {
    return { kind: "admins" };
  }
  if (!values.includes("*")) return { kind: "roles", roles: values };
  return values.length === 1 ? { kind: "everyone" } : { kind: "admins" };
}

export const ADMINS_WORDS = "Administrators only";
export const EVERYONE_WORDS = "Everyone who may use agents";
export const OWNER_WORDS = "Only the person it belongs to";

export function reachWords(audience: unknown): string {
  const reach = reachOf(audience);
  if (reach.kind === "admins") return ADMINS_WORDS;
  return reach.kind === "everyone" ? EVERYONE_WORDS : reach.roles.join(", ");
}

/** What to say before a change from `before` to `after` is saved, when it lets more people in. */
export function widening(before: unknown, after: unknown): string | null {
  const [was, will] = [reachOf(before), reachOf(after)];
  if (was.kind === "everyone" || will.kind === "admins") return null;
  if (will.kind === "everyone") return "This lets more people in: everyone who may use agents.";
  const held = was.kind === "roles" ? was.roles : [];
  const added = will.roles.filter((role) => !held.includes(role));
  return added.length > 0
    ? `This lets more people in: anyone with the role ${added.join(", ")}.`
    : null;
}

/** `widening` of the `audience` of two forms. */
export const audienceWidening = (
  before: Record<string, unknown>,
  after: Record<string, unknown>,
): string | null => widening(before.audience, after.audience);

/** A person's own cloud agent (`k-<owner>-<suffix>`), which the chat keeps to its owner. */
export const isCloudAgent = (name: string): boolean => /^k-[0-9a-f]{24}-[0-9a-z]{6}$/.test(name);
