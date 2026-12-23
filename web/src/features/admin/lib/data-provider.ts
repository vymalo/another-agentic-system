import type { BaseRecord, DataProvider } from "@refinedev/core";
import { PlatformError, platformGet } from "@/lib/platform/client";
import type { AgentList, AgentSummary } from "@/lib/platform/types";
import { runtimeConfig } from "@/lib/runtime-config";

/*
 * Refine's data provider over the Platform API (plain REST over Kubernetes objects). Read only so far: each later
 * screen adds its resource here. A list is not paginated: the API answers the whole namespace.
 */

export type AgentRow = AgentSummary & { id: string };

const isAgentList = (v: unknown): v is AgentList =>
  typeof v === "object" && v !== null && Array.isArray((v as AgentList).agents);

const unsupported = async (): Promise<never> => {
  throw new PlatformError("failed", 0, "the admin area cannot do this yet");
};

export const platformDataProvider: DataProvider = {
  getApiUrl: () => `${runtimeConfig().platformApiUrl ?? ""}/v1`,
  getList: async <TData extends BaseRecord = BaseRecord>({ resource }: { resource: string }) => {
    if (resource !== "agents") return unsupported();
    const { data } = await platformGet("/v1/agents", isAgentList);
    const rows: AgentRow[] = data.agents.map((agent) => ({ ...agent, id: agent.name }));
    return { data: rows as unknown as TData[], total: rows.length };
  },
  getOne: unsupported,
  create: unsupported,
  update: unsupported,
  deleteOne: unsupported,
};
