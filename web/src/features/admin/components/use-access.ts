import { useList } from "@refinedev/core";
import type { PlatformError } from "@/lib/platform/client";
import type { AgentSummary, SharedObject } from "@/lib/platform/types";
import { accessOf } from "../lib/agent-access";

/** `accessOf` for these agents. The policies are read only when one of them could name one. */
export function useAccess(agents: readonly AgentSummary[]) {
  const needed = agents.some((agent) => agent.audience === null);
  const { query, result } = useList<SharedObject & { id: string }, PlatformError>({
    resource: "policies",
    pagination: { mode: "off" },
    errorNotification: false,
    queryOptions: { enabled: needed },
  });
  const policies = query.isSuccess ? result.data : undefined;
  return {
    pending: needed && query.isPending,
    of: (agent: AgentSummary) => accessOf(agent, policies),
  };
}
