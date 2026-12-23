"use client";

import { useOne } from "@refinedev/core";
import { ArrowLeftIcon } from "lucide-react";
import Link from "next/link";
import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { Badge } from "@/components/ui/badge";
import type { PlatformError } from "@/lib/platform/client";
import type { SharedObject } from "@/lib/platform/types";
import type { SharedKind } from "../lib/kinds";
import { Conditions } from "./conditions";
import { PlatformProblem } from "./platform-problem";

export const SHARED_GITOPS_LINE = "GitOps manages this object: it is read only here.";
export const SHARED_YAML_ONLY_LINE = "Parts of this object have no form, so they are not shown.";
export const NOT_USED_LINE = "No agent uses it.";

const agentLink = (name: string) => (
  <Link href={`/admin/agent?name=${encodeURIComponent(name)}`} prefetch={false}>
    {name}
  </Link>
);

function Probe({ probe }: { probe: NonNullable<NonNullable<SharedObject["status"]>["probe"]> }) {
  const more = probe.toolsMore ? ` and ${probe.toolsMore} more` : "";
  return (
    <section className="flex flex-col gap-1 text-sm">
      <h3 className="font-medium">Tools the server lists</h3>
      <p className="break-all">
        {probe.tools.join(", ") || "None"}
        {more}
        {probe.incomplete ? " (at least)" : ""}
      </p>
    </section>
  );
}

function Found({ kind, object }: { kind: SharedKind; object: SharedObject }) {
  const form = "form" in object.representation ? object.representation.form : null;
  const reasons = "yamlOnly" in object.representation ? object.representation.yamlOnly : [];
  const fields = [{ term: "Name", values: [object.name] }, ...(form ? kind.fields(form) : [])];
  return (
    <>
      <div className="flex flex-wrap items-start justify-between gap-x-3 gap-y-1">
        <h2 className="text-lg font-medium break-words">{object.title || object.name}</h2>
        {object.deleting ? <Badge variant="outline">Deleting</Badge> : null}
      </div>
      {object.managedBy === "gitops" ? <InlineStatus>{SHARED_GITOPS_LINE}</InlineStatus> : null}
      {reasons.length > 0 ? (
        <div className="text-sm">
          <p>{SHARED_YAML_ONLY_LINE}</p>
          <ul className="mt-1 list-disc ps-5 text-muted-foreground">
            {reasons.map((r) => (
              <li key={`${r.object} ${r.path}`} className="break-words">
                {r.object} {r.path}: {r.reason}
              </li>
            ))}
          </ul>
        </div>
      ) : null}
      <dl className="grid grid-cols-1 gap-x-4 gap-y-1 text-sm sm:grid-cols-[auto_1fr]">
        {fields.map((f) => (
          <div key={f.term} className="contents">
            <dt className="text-muted-foreground max-sm:mt-1">{f.term}</dt>
            <dd className="min-w-0">
              {f.values.map((value) => (
                <p key={value} className="break-all">
                  {"agent" in f ? agentLink(value) : value}
                </p>
              ))}
            </dd>
          </div>
        ))}
      </dl>
      {kind.usedByAgents ? (
        <section className="flex flex-col gap-1 text-sm">
          <h3 className="font-medium">Used by</h3>
          {object.usedBy.length === 0 ? (
            <p className="text-muted-foreground">
              {object.usedByCount === 0 ? NOT_USED_LINE : `${object.usedByCount} agents`}
            </p>
          ) : (
            <ul className="flex flex-wrap gap-x-3">
              {object.usedBy.map((name) => (
                <li key={name}>{agentLink(name)}</li>
              ))}
            </ul>
          )}
        </section>
      ) : null}
      {object.status?.probe ? <Probe probe={object.status.probe} /> : null}
      <Conditions title="Conditions" conditions={object.status?.conditions ?? []} />
    </>
  );
}

/** One object of a shared kind, read only. */
export function SharedDetail({ kind, name }: { kind: SharedKind; name: string }) {
  const { query, result } = useOne<SharedObject & { id: string }, PlatformError>({
    resource: kind.slug,
    id: name,
    errorNotification: false,
  });
  return (
    <>
      <Link
        href={`/admin/${kind.slug}`}
        prefetch={false}
        className="inline-flex items-center gap-1 self-start text-sm"
      >
        <ArrowLeftIcon aria-hidden="true" className="size-4" />
        All {kind.label.toLowerCase()}
      </Link>
      {query.isPending ? <LoadingStatus>Loading</LoadingStatus> : null}
      {query.isError ? (
        <PlatformProblem error={query.error} retry={() => void query.refetch()} what={kind.one} />
      ) : null}
      {result && !query.isError ? <Found kind={kind} object={result} /> : null}
    </>
  );
}
