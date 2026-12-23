"use client";

import { useList } from "@refinedev/core";
import Link from "next/link";
import { LoadingStatus } from "@/components/inline-status";
import { Badge } from "@/components/ui/badge";
import type { PlatformError } from "@/lib/platform/client";
import type { SharedObject } from "@/lib/platform/types";
import type { SharedKind } from "../lib/kinds";
import { card } from "./conditions";
import { PlatformProblem } from "./platform-problem";

export const noObjectsLine = (kind: SharedKind) => `There are no ${kind.label.toLowerCase()} yet.`;
export const YAML_ONLY_ROW = "YAML only: no form says this object.";

const usedBy = (n: number) => (n === 1 ? "1 agent" : `${n} agents`);

function Row({ kind, object }: { kind: SharedKind; object: SharedObject }) {
  const title = object.title || object.name;
  const failing = object.status?.conditions.find((c) => c.status === "False");
  const terms = [
    ...("form" in object.representation ? kind.summary(object.representation.form) : []),
    {
      term: "Managed by",
      values: [object.managedBy === "gitops" ? "GitOps (read only)" : "Dashboard"],
    },
    ...(kind.usedByAgents ? [{ term: "Used by", values: [usedBy(object.usedByCount)] }] : []),
  ];
  return (
    <li className="flex flex-col gap-2 px-4 py-3">
      <div className="flex flex-wrap items-start justify-between gap-x-3 gap-y-1">
        <div className="min-w-0">
          <h3 className="text-sm font-medium break-words">
            <Link
              href={`/admin/${kind.slug}?name=${encodeURIComponent(object.name)}`}
              prefetch={false}
              className="text-foreground no-underline hover:underline"
            >
              {title}
            </Link>
          </h3>
          {title === object.name ? null : (
            <p className="font-mono text-xs break-all text-muted-foreground">{object.name}</p>
          )}
        </div>
        {object.deleting ? <Badge variant="outline">Deleting</Badge> : null}
      </div>
      {failing ? <p className="text-sm break-words">{failing.message || failing.reason}</p> : null}
      {"yamlOnly" in object.representation ? (
        <p className="text-sm text-muted-foreground">{YAML_ONLY_ROW}</p>
      ) : null}
      <dl className="flex flex-wrap gap-x-4 gap-y-1 text-xs">
        {terms.map(({ term, values }) => (
          <div key={term} className="flex min-w-0 gap-1">
            <dt className="shrink-0 text-muted-foreground">{term}</dt>
            <dd className="break-all">{values.join(", ")}</dd>
          </div>
        ))}
      </dl>
    </li>
  );
}

/** Every object of one shared kind, in the API's order. */
export function SharedList({ kind }: { kind: SharedKind }) {
  const { query, result } = useList<SharedObject & { id: string }, PlatformError>({
    resource: kind.slug,
    pagination: { mode: "off" },
    errorNotification: false,
  });
  if (query.isPending)
    return <LoadingStatus>{`Loading ${kind.label.toLowerCase()}`}</LoadingStatus>;
  if (query.isError) {
    return (
      <PlatformProblem error={query.error} retry={() => void query.refetch()} what={kind.one} />
    );
  }
  if (result.data.length === 0) {
    return <p className="text-sm text-muted-foreground">{noObjectsLine(kind)}</p>;
  }
  return (
    <ul className={card}>
      {result.data.map((object) => (
        <Row key={object.name} kind={kind} object={object} />
      ))}
    </ul>
  );
}
