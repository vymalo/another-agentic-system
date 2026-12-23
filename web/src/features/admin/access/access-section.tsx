"use client";

import { useCan, useList } from "@refinedev/core";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { LoadingStatus } from "@/components/inline-status";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { PERMISSION_AGENTS_READ, type PlatformError } from "@/lib/platform/client";
import type { SharedObject } from "@/lib/platform/types";
import { NoAccess, PlatformProblem } from "../components/platform-problem";
import { isCloudAgent, OWNER_WORDS, reachWords } from "../lib/audience";
import type { AgentRow } from "../lib/data-provider";
import { AccessEdit } from "./access-edit";

export const RULE_LINE =
  "Administrators of the chat may use every agent here, except a person's own cloud agent. An audience never gives more than a person's chat role allows.";
export const UNKNOWN_WORDS = "Not known: its policy has no form";

const policyLink = (name: string) => (
  <Link href={`/admin/policies?name=${encodeURIComponent(name)}`} prefetch={false}>
    Policy {name}
  </Link>
);

/** One agent: who may use it, where that is set, and the way to change it. */
function Row({
  agent,
  policy,
  mayEdit,
}: {
  agent: AgentRow;
  policy: SharedObject | undefined;
  mayEdit: boolean;
}) {
  const title = agent.title || agent.name;
  const owned = isCloudAgent(agent.name);
  const form = policy && "form" in policy.representation ? policy.representation.form : null;
  const words = owned
    ? OWNER_WORDS
    : policy
      ? form
        ? reachWords(form.audience)
        : UNKNOWN_WORDS
      : reachWords(agent.audience);
  const editable = !owned && !policy && agent.managedBy === "dashboard" && !agent.deleting;
  return (
    <TableRow data-agent={agent.name}>
      <th scope="row" className="p-2 text-left align-top font-medium break-words">
        <Link
          href={`/admin/agent?name=${encodeURIComponent(agent.name)}`}
          prefetch={false}
          className="text-foreground no-underline hover:underline"
        >
          {title}
        </Link>
        {title === agent.name ? null : (
          <p className="font-mono text-xs font-normal break-all text-muted-foreground">
            {agent.name}
          </p>
        )}
      </th>
      <TableCell className="align-top break-words whitespace-normal">
        <p>{words}</p>
        {policy && !owned ? <p className="text-xs">{policyLink(policy.name)}</p> : null}
        {agent.managedBy === "gitops" ? (
          <p className="text-xs text-muted-foreground">GitOps (read only)</p>
        ) : null}
        {editable && mayEdit ? (
          <p className="text-xs">
            <Link
              href={`/admin/access?agent=${encodeURIComponent(agent.name)}`}
              prefetch={false}
              aria-label={`Change who may use ${title}`}
            >
              Change
            </Link>
          </p>
        ) : null}
      </TableCell>
    </TableRow>
  );
}

function AccessTable() {
  const off = { mode: "off" } as const;
  const agents = useList<AgentRow, PlatformError>({
    resource: "agents",
    pagination: off,
    errorNotification: false,
  });
  // the list of agents says nothing of a policy: the policies say which agents name them
  const policies = useList<SharedObject & { id: string }, PlatformError>({
    resource: "policies",
    pagination: off,
    errorNotification: false,
  });
  const mayEdit = useCan({ resource: "agents", action: "edit" }).data?.can === true;
  if (agents.query.isPending || policies.query.isPending) {
    return <LoadingStatus>Loading access</LoadingStatus>;
  }
  const failed = [agents.query, policies.query].find((q) => q.isError);
  if (failed) {
    const retry = () => {
      void agents.query.refetch();
      void policies.query.refetch();
    };
    return <PlatformProblem error={failed.error} retry={retry} />;
  }
  if (agents.result.data.length === 0) {
    return <p className="text-sm text-muted-foreground">There are no agents yet.</p>;
  }
  return (
    <>
      <p className="text-sm text-muted-foreground">{RULE_LINE}</p>
      <div className="rounded-xl border bg-card text-card-foreground">
        <Table className="table-fixed">
          <caption className="sr-only">Who may use each agent</caption>
          <TableHeader>
            <TableRow>
              <TableHead scope="col" className="w-2/5">
                Agent
              </TableHead>
              <TableHead scope="col">Who may use it</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {agents.result.data.map((agent) => (
              <Row
                key={agent.name}
                agent={agent}
                policy={policies.result.data.find((p) => p.usedBy.includes(agent.name))}
                mayEdit={mayEdit}
              />
            ))}
          </TableBody>
        </Table>
      </div>
    </>
  );
}

/** `/admin/access` is the table; `?agent=` changes who may use one agent. */
export function AccessSection() {
  const name = useSearchParams().get("agent");
  const access = useCan({ resource: "agents", action: "list" });
  return (
    <section aria-labelledby="admin-access" className="flex flex-col gap-3">
      <h2 id="admin-access" className="text-sm font-medium break-all">
        {name === null ? "Access" : `Who may use ${name}`}
      </h2>
      {access.isPending ? <LoadingStatus>Loading access</LoadingStatus> : null}
      {access.isError ? (
        <PlatformProblem error={access.error} retry={() => void access.refetch()} />
      ) : null}
      {access.data && !access.data.can ? <NoAccess permission={PERMISSION_AGENTS_READ} /> : null}
      {access.data?.can ? (
        name === null ? (
          <AccessTable />
        ) : (
          <AccessEdit key={name} name={name} />
        )
      ) : null}
    </section>
  );
}
