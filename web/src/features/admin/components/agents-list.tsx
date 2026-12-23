"use client";

import { useCan, useList } from "@refinedev/core";
import { LoadingStatus } from "@/components/inline-status";
import { Badge } from "@/components/ui/badge";
import { PERMISSION_AGENTS_READ, type PlatformError } from "@/lib/platform/client";
import type { AgentKind, AgentState } from "@/lib/platform/types";
import { cn } from "@/lib/utils";
import type { AgentRow } from "../lib/data-provider";
import { NoAccess, PlatformProblem } from "./platform-problem";

export const NO_AGENTS_LINE = "There are no agents yet.";

const KINDS: Record<AgentKind, string> = {
  coder: "Coder",
  folder: "Folder agent",
  a2a: "A2A image",
};

const STATES: Record<AgentState, { label: string; tone: string }> = {
  ready: { label: "Ready", tone: "border-success/40 text-success" },
  saving: { label: "Saving", tone: "border-border text-muted-foreground" },
  degraded: { label: "Degraded", tone: "border-warning/40 text-warning" },
  blocked: { label: "Blocked", tone: "border-destructive/40 text-destructive" },
  suspended: { label: "Suspended", tone: "border-border text-muted-foreground" },
  deleting: { label: "Deleting", tone: "border-warning/40 text-warning" },
};

/** Why an agent is not ready: the first condition that is false (the API's own order). */
export function reasonOf(agent: AgentRow): string | null {
  if (agent.state === "ready" || agent.state === "suspended") return null;
  const condition = agent.conditions.find((c) => c.status === "False");
  return condition ? condition.message || condition.reason : null;
}

export function audienceOf(audience: string[] | null): string {
  if (audience === null || audience.length === 0) return "Administrators only";
  return audience.includes("*") ? "Everyone" : audience.join(", ");
}

function Row({ agent }: { agent: AgentRow }) {
  const state = STATES[agent.state] ?? { label: agent.state, tone: "border-border" };
  const reason = reasonOf(agent);
  const title = agent.title || agent.name;
  return (
    <li className="flex flex-col gap-2 px-4 py-3" data-agent={agent.name}>
      <div className="flex flex-wrap items-start justify-between gap-x-3 gap-y-1">
        <div className="min-w-0">
          <h3 className="text-sm font-medium break-words">{title}</h3>
          {title === agent.name ? null : (
            <p className="font-mono text-xs break-all text-muted-foreground">{agent.name}</p>
          )}
        </div>
        <Badge variant="outline" className={cn(state.tone)}>
          <span className="sr-only">Status: </span>
          {state.label}
        </Badge>
      </div>
      {agent.description ? (
        <p className="text-sm break-words text-muted-foreground">{agent.description}</p>
      ) : null}
      {reason ? <p className="text-sm break-words text-foreground">{reason}</p> : null}
      <dl className="flex flex-wrap gap-x-4 gap-y-1 text-xs">
        {[
          ["Kind", agent.kind ? KINDS[agent.kind] : "Unknown"],
          ["Audience", audienceOf(agent.audience)],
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
  if (query.isPending) return <LoadingStatus>Loading agents</LoadingStatus>;
  if (query.isError) {
    return <PlatformProblem error={query.error} retry={() => void query.refetch()} />;
  }
  if (result.data.length === 0) {
    return <p className="text-sm text-muted-foreground">{NO_AGENTS_LINE}</p>;
  }
  return (
    <ul className="flex flex-col divide-y divide-border rounded-xl border bg-card text-card-foreground">
      {result.data.map((agent) => (
        <Row key={agent.name} agent={agent} />
      ))}
    </ul>
  );
}

/** The agents, drawn only for a person `GET /v1/me` says may read them. */
export function AgentsList() {
  const access = useCan({ resource: "agents", action: "list" });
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
      {access.data?.can ? <Rows /> : null}
    </section>
  );
}
