"use client";

import { useCan, useList } from "@refinedev/core";
import Link from "next/link";
import { LoadingStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { PERMISSION_AGENTS_READ, type PlatformError } from "@/lib/platform/client";
import { KINDS, reasonOf } from "../lib/agents";
import type { AgentRow } from "../lib/data-provider";
import { NoAccess, PlatformProblem } from "./platform-problem";
import { StateBadge } from "./state-badge";
import { useAccess } from "./use-access";

export const NO_AGENTS_LINE = "There are no agents yet.";

function Row({ agent, audience }: { agent: AgentRow; audience: string }) {
  const reason = reasonOf(agent);
  const title = agent.title || agent.name;
  return (
    <li className="flex flex-col gap-2 px-4 py-3" data-agent={agent.name}>
      <div className="flex flex-wrap items-start justify-between gap-x-3 gap-y-1">
        <div className="min-w-0">
          <h3 className="text-sm font-medium break-words">
            <Link
              href={`/admin/agent?name=${encodeURIComponent(agent.name)}`}
              className="text-foreground no-underline hover:underline"
            >
              {title}
            </Link>
          </h3>
          {title === agent.name ? null : (
            <p className="font-mono text-xs break-all text-muted-foreground">{agent.name}</p>
          )}
        </div>
        <StateBadge state={agent.state} />
      </div>
      {agent.description ? (
        <p className="text-sm break-words text-muted-foreground">{agent.description}</p>
      ) : null}
      {reason ? <p className="text-sm break-words text-foreground">{reason}</p> : null}
      <dl className="flex flex-wrap gap-x-4 gap-y-1 text-xs">
        {[
          ["Kind", agent.kind ? KINDS[agent.kind] : "Unknown"],
          ["Audience", audience],
          ["Managed by", agent.managedBy === "gitops" ? "GitOps (read only)" : "Dashboard"],
          ...(agent.tags.length > 0 ? [["Tags", agent.tags.join(", ")]] : []),
        ].map(([term, value]) => (
          <div key={term} className="flex min-w-0 gap-1">
            <dt className="text-muted-foreground">{term}</dt>
            <dd className="break-words">{value}</dd>
          </div>
        ))}
      </dl>
    </li>
  );
}

function Rows() {
  const { query, result } = useList<AgentRow, PlatformError>({
    resource: "agents",
    pagination: { mode: "off" },
    errorNotification: false,
  });
  const access = useAccess(result.data);
  if (query.isPending || access.pending) return <LoadingStatus>Loading agents</LoadingStatus>;
  if (query.isError) {
    return <PlatformProblem error={query.error} retry={() => void query.refetch()} />;
  }
  if (result.data.length === 0) {
    return <p className="text-sm text-muted-foreground">{NO_AGENTS_LINE}</p>;
  }
  return (
    <ul className="flex flex-col divide-y divide-border rounded-xl border bg-card text-card-foreground">
      {result.data.map((agent) => (
        <Row key={agent.name} agent={agent} audience={access.of(agent).words} />
      ))}
    </ul>
  );
}

const NEW_AGENTS = [
  ["/admin/agent?new", "coder"],
  ["/admin/agent?new=folder", "folder agent"],
  ["/admin/agent?new=a2a", "A2A agent"],
] as const;

/** The agents, drawn only for a person `GET /v1/me` says may read them. */
export function AgentsList() {
  const access = useCan({ resource: "agents", action: "list" });
  // a hint for the screen: the Platform API decides every write
  const create = useCan({ resource: "agents", action: "create" });
  return (
    <section aria-labelledby="admin-agents" className="flex flex-col gap-3">
      <h2 id="admin-agents" className="text-sm font-medium">
        Agents
      </h2>
      {access.isPending ? <LoadingStatus>Loading agents</LoadingStatus> : null}
      {access.isError ? (
        <PlatformProblem error={access.error} retry={() => void access.refetch()} />
      ) : null}
      {access.data && !access.data.can ? <NoAccess permission={PERMISSION_AGENTS_READ} /> : null}
      {access.data?.can && create.data?.can ? (
        <div className="flex flex-wrap gap-2">
          {NEW_AGENTS.map(([href, words]) => (
            <Button key={href} asChild variant="outline" size="sm">
              <Link href={href} prefetch={false}>
                New {words}
              </Link>
            </Button>
          ))}
        </div>
      ) : null}
      {access.data?.can ? <Rows /> : null}
    </section>
  );
}
