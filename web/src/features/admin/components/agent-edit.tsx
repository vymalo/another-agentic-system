"use client";

import { useCan, useList, useOne } from "@refinedev/core";
import type { ReactNode } from "react";
import { LoadingStatus } from "@/components/inline-status";
import type { PlatformError } from "@/lib/platform/client";
import type { AgentDetail, Info, SharedObject } from "@/lib/platform/types";
import { EditPage, type EditTarget, type Version } from "../edit/edit-page";
import {
  type AgentFormKind,
  agentFields,
  agentUndrawn,
  envKeys,
  flatten,
  isFormKind,
  unflatten,
} from "../lib/agent-form";
import { formOf } from "../lib/agents";
import { platformDataProvider } from "../lib/data-provider";
import type { Form } from "../lib/kinds";
import { peopleWidening, pickFields, refusedTogether, withPicks } from "../lib/shared-picks";
import { AddFile, AddVariable, FileActions, VariableActions } from "./agent-extras";
import { PlatformProblem } from "./platform-problem";
import { useSharedPicks } from "./use-shared-picks";

const NEEDS =
  "needs the permission platform:secrets.pick, which you do not have. An administrator can give it to you.";

export const PICK_BLOCKED_LINE = `A coder names the GitHub App's private key, so saving it ${NEEDS}`;
export const SECRET_BLOCKED_LINE = `This form names a Secret, so saving it ${NEEDS}`;

export const KIND_WORDS: Record<AgentFormKind, string> = {
  coder: "coder",
  folder: "folder agent",
  a2a: "A2A agent",
};

const INTRO: Partial<Record<AgentFormKind, ReactNode>> = {
  folder: (
    <>
      The files are the agent&apos;s instructions: instructions.md is needed. There is no mcp.json:
      tools come from the tool servers below. Names that start with a dot at the top belong to the
      deployment. At most 1 MiB in all.
    </>
  ),
  a2a: (
    <>
      The image serves the agent and reads every variable below. A plain value can be read by anyone
      who may see the agent: a secret belongs in a Secret.
    </>
  ),
};

/** What a new agent of a kind starts with: nothing that was not filled in is sent. */
export const newAgent = (kind: AgentFormKind) => ({
  name: "",
  title: "",
  agent: { kind, ...(kind === "folder" ? { files: { "instructions.md": "" } } : {}) },
});

type Read = AgentDetail & { id: string; etag: string };

/** Whether this page can change the agent: one the dashboard manages, of a kind it has a form for. */
export const editableForm = (agent: AgentDetail) =>
  isFormKind(agent.kind) && agent.managedBy === "dashboard" && !agent.deleting
    ? formOf(agent)
    : undefined;

/** Whether the draft names a Secret, which the API lets only some people save. */
const namesAKey = (draft: Form) =>
  Boolean(draft["a2aCardSigning.key"]) ||
  envKeys(draft).some((k) => (draft[k] as { secret?: unknown } | undefined)?.secret !== undefined);

/** `agent.env[1].secret` as the variable the page draws. */
function placeVariable(field: string, sent: Form) {
  const env = (sent.agent as { env?: { name: string }[] } | undefined)?.env;
  return field.replace(/^agent\.env\[(\d+)\]/, (all, i) => {
    const name = env?.[Number(i)]?.name;
    return name === undefined ? all : `agent.env[${name}]`;
  });
}

/** The edit screen of one agent, or of a new one: what the choices are is read here. */
export function AgentEdit({ name, version }: { name?: string; version: Version }) {
  const picks = useCan({ resource: "secret-keys", action: "list" });
  const models = useList<SharedObject & { id: string }, PlatformError>({
    resource: "models",
    pagination: { mode: "off" },
    errorNotification: false,
  });
  const info = useOne<Info & { id: string }, PlatformError>({
    resource: "info",
    id: "deployment",
    errorNotification: false,
  });
  const catalogs = useSharedPicks();
  if (models.query.isPending || info.query.isPending || picks.isPending) {
    return <LoadingStatus>Loading</LoadingStatus>;
  }
  const failed = models.query.error ?? info.query.error;
  if (failed) {
    return (
      <PlatformProblem
        error={failed}
        retry={() => void Promise.all([models.query.refetch(), info.query.refetch()])}
      />
    );
  }
  const offered = {
    endpoints: models.result.data.map((m) => m.name),
    classes: info.result?.runPodSizeClasses ?? [],
    maxTier: info.result?.defaults?.maxAccessTier,
    images: info.result?.defaults?.allowedImageRegistries?.length !== 0,
  };
  const view = (agent: string) => `/admin/agent?name=${encodeURIComponent(agent)}`;
  const kind = (version.form.agent as { kind: AgentFormKind }).kind;
  const mayPick = picks.data?.can === true;
  const blocked = (draft: Form) => {
    if (mayPick) return undefined;
    if (kind === "coder") return PICK_BLOCKED_LINE;
    return namesAKey(draft) ? SECRET_BLOCKED_LINE : undefined;
  };
  const target: EditTarget = {
    resource: "agents",
    one: KIND_WORDS[kind],
    name,
    fields: (draft, base = version.form) =>
      withPicks(agentFields(draft, offered), pickFields(kind, draft, base, catalogs, info.result)),
    undrawn: (fields, form) => agentUndrawn(form, fields),
    send: unflatten,
    more: (base, draft) => peopleWidening(base, draft, catalogs.policy),
    refuses: (draft) => refusedTogether(kind, draft, catalogs.environment),
    reread: async () => {
      const { data } = await platformDataProvider.getOne<Read>({
        resource: "agents",
        id: name as string,
      });
      const form = editableForm(data);
      return form && data.kind === kind
        ? { form: flatten(form), etag: data.etag, seen: data }
        : null;
    },
    back: name === undefined ? "/admin" : view(name),
    view,
    blocked,
    intro: INTRO[kind],
    extra: (field, draft, change) =>
      kind === "folder" ? (
        <FileActions field={field} draft={draft} change={change} />
      ) : kind === "a2a" ? (
        <VariableActions field={field} draft={draft} change={change} />
      ) : null,
    after: (draft, change) =>
      kind === "folder" ? (
        <AddFile draft={draft} change={change} />
      ) : kind === "a2a" && !(draft.agent as Form).env ? (
        // a list the page could not take apart takes no variable beside it
        <AddVariable draft={draft} change={change} />
      ) : null,
    place: kind === "a2a" ? placeVariable : undefined,
  };
  return <EditPage target={target} version={version} />;
}
