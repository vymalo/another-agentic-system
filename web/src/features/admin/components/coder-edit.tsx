"use client";

import { useCan, useList, useOne } from "@refinedev/core";
import { LoadingStatus } from "@/components/inline-status";
import type { PlatformError } from "@/lib/platform/client";
import type { AgentDetail, Info, SharedObject } from "@/lib/platform/types";
import { EditPage, type EditTarget, type Version } from "../edit/edit-page";
import { formOf } from "../lib/agents";
import { coderFields, coderUndrawn, flatten, unflatten } from "../lib/coder";
import { platformDataProvider } from "../lib/data-provider";
import { peopleWidening, pickFields, refusedTogether, withPicks } from "../lib/shared-picks";
import { PlatformProblem } from "./platform-problem";
import { useSharedPicks } from "./use-shared-picks";

export const PICK_BLOCKED_LINE =
  "A coder names the GitHub App's private key, so saving it needs the permission platform:secrets.pick, which you do not have. An administrator can give it to you.";

type Read = AgentDetail & { id: string; etag: string };

/** Whether this page can change the agent: a coder the dashboard manages, with a form. */
export const coderFormOf = (agent: AgentDetail) =>
  agent.kind === "coder" && agent.managedBy === "dashboard" && !agent.deleting
    ? formOf(agent)
    : undefined;

/** The edit screen of one coder, or of a new one: what the choices are is read here. */
export function CoderEdit({ name, version }: { name?: string; version: Version }) {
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
  const target: EditTarget = {
    resource: "agents",
    one: "coder",
    name,
    fields: (draft, base = version.form) =>
      withPicks(coderFields(draft, offered), pickFields(draft, base, catalogs, info.result)),
    undrawn: (fields, form) => coderUndrawn(form, fields),
    send: unflatten,
    more: (base, draft) => peopleWidening(base, draft, catalogs.policy),
    refuses: refusedTogether,
    reread: async () => {
      const { data } = await platformDataProvider.getOne<Read>({
        resource: "agents",
        id: name as string,
      });
      const form = coderFormOf(data);
      return form ? { form: flatten(form), etag: data.etag } : null;
    },
    back: name === undefined ? "/admin" : view(name),
    view,
    blocked: picks.data?.can ? undefined : PICK_BLOCKED_LINE,
  };
  return <EditPage target={target} version={version} />;
}
