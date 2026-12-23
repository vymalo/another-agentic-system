import type { AgentSummary, SharedObject } from "@/lib/platform/types";
import { isCloudAgent, OWNER_WORDS, reachWords } from "./audience";

export const NO_FORM_WORDS = "Not known: its policy has no form";
export const UNREAD_WORDS = "Not known: the policies could not be read";

/**
 * Who may use one agent, in words, and the policy that says it. The list of agents does not carry a policy's
 * audience, so the policies say which agents name them; `undefined`: they were not read. An agent with an audience
 * of its own names no policy (the Platform API allows one of the two).
 */
export function accessOf(
  agent: Pick<AgentSummary, "name" | "audience">,
  policies: readonly SharedObject[] | undefined,
): { words: string; policy?: SharedObject } {
  if (isCloudAgent(agent.name)) return { words: OWNER_WORDS };
  const policy = policies?.find((p) => p.usedBy.includes(agent.name));
  if (policy) {
    const { representation } = policy;
    return {
      words: "form" in representation ? reachWords(representation.form.audience) : NO_FORM_WORDS,
      policy,
    };
  }
  if (!policies && agent.audience === null) return { words: UNREAD_WORDS };
  return { words: reachWords(agent.audience) };
}
