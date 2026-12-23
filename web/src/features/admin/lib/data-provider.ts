import type { BaseKey, BaseRecord, DataProvider, MetaQuery } from "@refinedev/core";
import { PlatformError, platformGet, platformGetYaml } from "@/lib/platform/client";
import type {
  AgentDetail,
  AgentEvents,
  AgentList,
  AgentSummary,
  RevisionList,
} from "@/lib/platform/types";
import { runtimeConfig } from "@/lib/runtime-config";

/*
 * Refine's data provider over the Platform API (plain REST over Kubernetes objects). Read only so far: each later
 * screen adds its resource here. A list is not paginated: the API answers the whole namespace.
 */

export type AgentRow = AgentSummary & { id: string };

const isAgentList = (v: unknown): v is AgentList =>
  typeof v === "object" && v !== null && Array.isArray((v as AgentList).agents);

const isAgent = (v: unknown): v is AgentDetail =>
  typeof v === "object" &&
  v !== null &&
  typeof (v as AgentDetail).name === "string" &&
  typeof (v as AgentDetail).representation === "object";

const isEvents = (v: unknown): v is AgentEvents =>
  typeof v === "object" && v !== null && Array.isArray((v as AgentEvents).events);

const isRevisions = (v: unknown): v is RevisionList =>
  typeof v === "object" && v !== null && Array.isArray((v as RevisionList).revisions);

/** A Kubernetes object's name. Anything else (`..`, a slash) never reaches a path of the API. */
export const isAgentName = (name: string): boolean =>
  /^[a-z0-9]([a-z0-9.-]{0,251}[a-z0-9])?$/.test(name);

function agentPath(name: unknown): `/v1/agents/${string}` {
  if (typeof name !== "string" || !isAgentName(name)) {
    throw new PlatformError("failed", 404, "that is no agent's name", { slug: "not-found" });
  }
  return `/v1/agents/${name}`;
}

const unsupported = async (): Promise<never> => {
  throw new PlatformError("failed", 0, "the admin area cannot do this yet");
};

export const platformDataProvider: DataProvider = {
  getApiUrl: () => `${runtimeConfig().platformApiUrl ?? ""}/v1`,
  getList: async <TData extends BaseRecord = BaseRecord>({
    resource,
    meta,
  }: {
    resource: string;
    meta?: MetaQuery;
  }) => {
    const list = <T>(rows: T[], more: object = {}) => ({
      data: rows as unknown as TData[],
      total: rows.length,
      ...more,
    });
    if (resource === "agents") {
      const { data } = await platformGet("/v1/agents", isAgentList);
      return list(data.agents.map((agent): AgentRow => ({ ...agent, id: agent.name })));
    }
    if (resource === "agent-events") {
      const { data } = await platformGet(`${agentPath(meta?.agent)}/events`, isEvents);
      return list(data.events, { incomplete: data.incomplete });
    }
    if (resource === "agent-revisions") {
      const { data } = await platformGet(`${agentPath(meta?.agent)}/revisions`, isRevisions);
      return list(data.revisions.map((revision) => ({ ...revision, id: revision.name })));
    }
    return unsupported();
  },
  getOne: async <TData extends BaseRecord = BaseRecord>({
    resource,
    id,
  }: {
    resource: string;
    id: BaseKey;
  }) => {
    if (resource === "agents") {
      const { data, etag } = await platformGet(agentPath(id), isAgent);
      // the ETag is what a later save or delete names
      return { data: { ...data, id, etag } as unknown as TData };
    }
    if (resource === "agent-yaml") {
      const { data } = await platformGetYaml(`${agentPath(id)}/yaml`);
      return { data: { id, yaml: data } as unknown as TData };
    }
    return unsupported();
  },
  create: unsupported,
  update: unsupported,
  deleteOne: unsupported,
};
