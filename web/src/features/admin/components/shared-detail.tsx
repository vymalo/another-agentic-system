"use client";

import { useCan, useOne } from "@refinedev/core";
import { ArrowLeftIcon } from "lucide-react";
import Link from "next/link";
import { useState } from "react";
import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import type { PlatformError } from "@/lib/platform/client";
import type { SharedObject } from "@/lib/platform/types";
import { DeleteButton } from "../edit/delete-button";
import { EditPage, type Version } from "../edit/edit-page";
import { namesSecret } from "../edit/form";
import { sharedTarget } from "../edit/shared-target";
import type { SharedKind } from "../lib/kinds";
import { Conditions } from "./conditions";
import { PlatformProblem } from "./platform-problem";

export const SHARED_GITOPS_LINE = "GitOps manages this object: it is read only here.";
export const SHARED_YAML_ONLY_LINE = "Parts of this object have no form, so they are not shown.";
export const NOT_USED_LINE = "No agent uses it.";
export const NEEDS_PICK_LINE =
  "Changing it needs the permission platform:secrets.pick too, because it names a Secret.";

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

/**
 * One object of a shared kind: read only, or its edit form for a person who may change it. The check is a hint for
 * the screen; the Platform API decides every write.
 */
export function SharedDetail({
  kind,
  name,
  editing,
}: {
  kind: SharedKind;
  name: string;
  editing: boolean;
}) {
  const edit = useCan({ resource: kind.slug, action: "edit" });
  const pick = useCan({ resource: "secret-keys", action: "list" });
  const mayEdit = edit.data?.can === true;
  const mayPick = pick.data?.can === true;
  // once the form is open it stays: a read behind it must not take what the person typed off the screen
  const [held, setHeld] = useState<Version>();
  const { query, result } = useOne<SharedObject & { id: string; etag: string }, PlatformError>({
    resource: kind.slug,
    id: name,
    errorNotification: false,
  });
  const form = result && "form" in result.representation ? result.representation.form : undefined;
  // what GitOps manages, what is going away and what no form says is read only, whoever asks
  const writable =
    kind.edit !== undefined &&
    mayEdit &&
    result?.managedBy === "dashboard" &&
    !result.deleting &&
    form !== undefined;
  const needsPick = writable && !mayPick && namesSecret(kind.edit?.fields ?? [], form);
  const editable = writable && !needsPick;
  const settled = !edit.isPending && !pick.isPending && !query.isFetching;
  if (editing && !held && settled && editable && form && result) {
    setHeld({ form, etag: result.etag });
  }
  if (!editing && held) setHeld(undefined);
  const open = editing && held !== undefined;
  const waiting = editing && !held && (!settled || editable);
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
      {query.isPending || (waiting && !query.isError) ? (
        <LoadingStatus>Loading</LoadingStatus>
      ) : null}
      {query.isError && !open ? (
        <PlatformProblem error={query.error} retry={() => void query.refetch()} what={kind.one} />
      ) : null}
      {open ? <EditPage target={sharedTarget(kind, name)} version={held} /> : null}
      {result && !query.isError && !open && !waiting ? (
        <>
          {writable ? (
            <div className="flex flex-wrap gap-2">
              {editable ? (
                <Button asChild variant="outline" size="sm">
                  <Link
                    href={`/admin/${kind.slug}?name=${encodeURIComponent(name)}&edit`}
                    prefetch={false}
                  >
                    Edit
                  </Link>
                </Button>
              ) : null}
              {/* deleting picks no Secret: the write permission is all it needs */}
              <DeleteButton
                kind={kind}
                name={name}
                etag={result.etag}
                onStale={() => void query.refetch()}
              />
            </div>
          ) : null}
          {needsPick ? <p className="text-sm text-muted-foreground">{NEEDS_PICK_LINE}</p> : null}
          <Found kind={kind} object={result} />
        </>
      ) : null}
    </>
  );
}
