import type { BaseKey, BaseRecord, DataProvider, MetaQuery } from "@refinedev/core";
import {
  PlatformError,
  platformDelete,
  platformGet,
  platformGetYaml,
  platformPut,
} from "@/lib/platform/client";
import type {
  AgentDetail,
  AgentEvents,
  AgentList,
  AgentSummary,
  Info,
  RevisionList,
  SecretKeys,
  SharedObject,
} from "@/lib/platform/types";
import { runtimeConfig } from "@/lib/runtime-config";
import { type SeenAgent, writeAgent } from "./agent-write";
import { sharedKind } from "./kinds";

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

const isShared = (v: unknown): v is SharedObject =>
  typeof v === "object" &&
  v !== null &&
  typeof (v as SharedObject).name === "string" &&
  Array.isArray((v as SharedObject).usedBy) &&
  typeof (v as SharedObject).representation === "object";

/** A list of a shared kind is one member, named by the kind. */
const isSharedList =
  (member: string) =>
  (v: unknown): v is Record<string, SharedObject[]> => {
    const rows = (v as Record<string, unknown> | null)?.[member];
    return Array.isArray(rows) && rows.every(isShared);
  };

const isInfo = (v: unknown): v is Info =>
  typeof v === "object" &&
  v !== null &&
  typeof (v as Info).version === "string" &&
  Array.isArray((v as Info).runPodSizeClasses) &&
  Array.isArray((v as Info).reasoningEfforts) &&
  typeof (v as Info).defaults === "object" &&
  (v as Info).defaults !== null;

const isSecretKeys = (v: unknown): v is SecretKeys =>
  typeof v === "object" && v !== null && Array.isArray((v as SecretKeys).keys);

/** A Kubernetes object's name. Anything else (`..`, a slash) never reaches a path of the API. */
export const isObjectName = (name: string): boolean =>
  /^[a-z0-9]([a-z0-9.-]{0,251}[a-z0-9])?$/.test(name);

function objectPath(collection: string, name: unknown): `/v1/${string}` {
  if (typeof name !== "string" || !isObjectName(name)) {
    throw new PlatformError("failed", 404, "that is no object's name", { slug: "not-found" });
  }
  return `/v1/${collection}/${name}`;
}
const agentPath = (name: unknown) => objectPath("agents", name);

/** A save or a delete of one agent, on the version `meta` names; `meta.seen` is the agent the person saw then. */
const agentWrite = <T>(
  id: BaseKey,
  etag: string,
  meta: MetaQuery,
  write: (tag: string) => Promise<T>,
) =>
  writeAgent(
    write,
    () => platformGet(agentPath(id), isAgent),
    etag,
    meta.seen as SeenAgent | undefined,
  );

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
    if (resource === "secret-keys") {
      const { data } = await platformGet("/v1/secret-keys", isSecretKeys);
      return list(data.keys);
    }
    const kind = sharedKind(resource);
    if (kind) {
      const { data } = await platformGet(`/v1/${kind.slug}`, isSharedList(kind.member));
      return list((data[kind.member] ?? []).map((row) => ({ ...row, id: row.name })));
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
    if (resource === "info") {
      const { data } = await platformGet("/v1/info", isInfo);
      return { data: { ...data, id } as unknown as TData };
    }
    if (resource === "agent-yaml") {
      const { data } = await platformGetYaml(`${agentPath(id)}/yaml`);
      return { data: { id, yaml: data } as unknown as TData };
    }
    if (sharedKind(resource)) {
      const { data, etag } = await platformGet(objectPath(resource, id), isShared);
      return { data: { ...data, id, etag } as unknown as TData };
    }
    return unsupported();
  },
  // a whole form under the name it says; refused when the name is taken
  create: async <TData extends BaseRecord = BaseRecord, TVariables = object>({
    resource,
    variables,
  }: {
    resource: string;
    variables: TVariables;
  }) => {
    const { name } = variables as { name?: unknown };
    const is = resource === "agents" ? isAgent : sharedKind(resource) ? isShared : undefined;
    if (!is) return unsupported();
    const { data, etag } = await platformPut(
      objectPath(resource, name),
      variables,
      { create: true },
      is as (v: unknown) => v is AgentDetail | SharedObject,
    );
    return { data: { ...data, id: data.name, etag } as unknown as TData };
  },
  // a whole form, conditional on the version that was read (`meta.etag`)
  update: async <TData extends BaseRecord = BaseRecord, TVariables = object>({
    resource,
    id,
    variables,
    meta,
  }: {
    resource: string;
    id: BaseKey;
    variables: TVariables;
    meta?: MetaQuery;
  }) => {
    if (typeof meta?.etag !== "string") return unsupported();
    if (resource === "agents") {
      const { data, etag } = await agentWrite(id, meta.etag, meta, (tag) =>
        platformPut(agentPath(id), variables, { etag: tag }, isAgent),
      );
      return { data: { ...data, id, etag } as unknown as TData };
    }
    if (!sharedKind(resource)) return unsupported();
    const { data, etag } = await platformPut(
      objectPath(resource, id),
      variables,
      { etag: meta.etag },
      isShared,
    );
    return { data: { ...data, id, etag } as unknown as TData };
  },
  deleteOne: async <TData extends BaseRecord = BaseRecord, TVariables = object>({
    resource,
    id,
    meta,
  }: {
    resource: string;
    id: BaseKey;
    variables?: TVariables;
    meta?: MetaQuery;
  }) => {
    if (typeof meta?.etag !== "string") return unsupported();
    if (resource !== "agents" && !sharedKind(resource)) return unsupported();
    const path = objectPath(resource, id);
    const status =
      resource === "agents"
        ? await agentWrite(id, meta.etag, meta, (tag) => platformDelete(path, tag))
        : await platformDelete(path, meta.etag);
    // an agent the operator still releases is answered 202: asked, not done
    return { data: { id, gone: status !== 202 } as unknown as TData };
  },
};
