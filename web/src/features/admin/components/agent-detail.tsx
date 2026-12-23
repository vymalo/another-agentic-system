"use client";

import { useCan, useList, useOne } from "@refinedev/core";
import { ArrowLeftIcon } from "lucide-react";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import type { ReactNode } from "react";
import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { PERMISSION_AGENTS_READ, type PlatformError } from "@/lib/platform/client";
import type {
  AgentDetail as Agent,
  AgentEvent,
  Condition,
  RevisionSummary,
} from "@/lib/platform/types";
import { audienceOf, KINDS, moment, reasonOf } from "../lib/agents";
import { NoAccess, PlatformProblem } from "./platform-problem";
import { StateBadge } from "./state-badge";

export const NO_EVENTS_LINE = "The cluster holds no events about this agent.";
export const NO_REVISIONS_LINE = "No revisions. Only an agent with release channels has them.";
export const INCOMPLETE_LINE = "The cluster holds more events than were read.";
export const GITOPS_LINE = "GitOps manages this agent: it is read only here.";
export const YAML_ONLY_LINE =
  "Parts of this agent have no form, so it can only be changed as YAML.";

type Read<T> = {
  query: { isPending: boolean; isError: boolean; error: unknown; refetch: () => unknown };
  children: () => T;
};

/** Loading and failure of one read, in the words every tab shares. */
function Reading({ query, children }: Read<ReactNode>) {
  if (query.isPending) return <LoadingStatus>Loading</LoadingStatus>;
  if (query.isError) {
    return <PlatformProblem error={query.error} retry={() => void query.refetch()} />;
  }
  return children();
}

const quiet = "text-sm text-muted-foreground";
const card = "flex flex-col divide-y divide-border rounded-xl border bg-card text-card-foreground";

function Conditions({ title, conditions }: { title: string; conditions: Condition[] }) {
  if (conditions.length === 0) return null;
  return (
    <section className="flex flex-col gap-2">
      <h3 className="text-sm font-medium">{title}</h3>
      <ul className={card}>
        {conditions.map((c) => (
          <li key={c.type} className="flex flex-col gap-0.5 px-4 py-2 text-sm">
            <p>
              <span className="font-medium">{c.type}</span>{" "}
              <span className={c.status === "False" ? "text-destructive" : "text-muted-foreground"}>
                {c.status}
              </span>
              <span className="text-muted-foreground"> · {c.reason}</span>
            </p>
            {c.message ? <p className="break-words">{c.message}</p> : null}
            <p className="text-xs text-muted-foreground">Since {moment(c.lastTransitionTime)}</p>
          </li>
        ))}
      </ul>
    </section>
  );
}

function Status({ agent }: { agent: Agent }) {
  const endpoints = Object.entries(agent.status?.endpoints ?? {}).filter(
    (entry): entry is [string, string] => typeof entry[1] === "string",
  );
  const rows: [string, string][] = [
    ["Name", agent.name],
    ["Kind", agent.kind ? KINDS[agent.kind] : "Unknown"],
    ["Audience", audienceOf(agent.audience)],
    ["Managed by", agent.managedBy === "gitops" ? "GitOps" : "Dashboard"],
    ...(agent.tags.length > 0 ? [["Tags", agent.tags.join(", ")] as [string, string]] : []),
    ...(agent.configDigest ? [["Configuration", agent.configDigest] as [string, string]] : []),
    ...endpoints,
  ];
  return (
    <div className="flex flex-col gap-4">
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
        {rows.map(([term, value]) => (
          <div key={term} className="contents">
            <dt className="text-muted-foreground">{term}</dt>
            <dd className="break-all">{value}</dd>
          </div>
        ))}
      </dl>
      <Conditions title="Agent conditions" conditions={agent.conditions} />
      <Conditions
        title="Configuration conditions"
        conditions={agent.configStatus?.conditions ?? []}
      />
    </div>
  );
}

function Events({ name }: { name: string }) {
  const { query, result } = useList<AgentEvent, PlatformError>({
    resource: "agent-events",
    meta: { agent: name },
    pagination: { mode: "off" },
    errorNotification: false,
  });
  return (
    <Reading query={query}>
      {() => (
        <div className="flex flex-col gap-2">
          {(result as { incomplete?: boolean }).incomplete ? (
            <p className={quiet}>{INCOMPLETE_LINE}</p>
          ) : null}
          {result.data.length === 0 ? (
            <p className={quiet}>{NO_EVENTS_LINE}</p>
          ) : (
            <ul className={card}>
              {result.data.map((e, i) => (
                <li
                  // biome-ignore lint/suspicious/noArrayIndexKey: two events may say the same; the API's order is the identity
                  key={i}
                  className="flex flex-col gap-0.5 px-4 py-2 text-sm"
                >
                  <p>
                    <span
                      className={e.type === "Warning" ? "text-warning" : "text-muted-foreground"}
                    >
                      {e.type}
                    </span>{" "}
                    <span className="font-medium">{e.reason}</span>
                  </p>
                  <p className="break-words">{e.message}</p>
                  <p className="text-xs break-all text-muted-foreground">
                    {e.object.kind} {e.object.name} · {e.count}× · last {moment(e.lastSeen)}
                  </p>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </Reading>
  );
}

function Revisions({ name }: { name: string }) {
  const { query, result } = useList<RevisionSummary & { id: string }, PlatformError>({
    resource: "agent-revisions",
    meta: { agent: name },
    pagination: { mode: "off" },
    errorNotification: false,
  });
  return (
    <Reading query={query}>
      {() =>
        result.data.length === 0 ? (
          <p className={quiet}>{NO_REVISIONS_LINE}</p>
        ) : (
          <ul className={card}>
            {result.data.map((r) => {
              const reproducible = r.conditions.find((c) => c.type === "Reproducible");
              return (
                <li key={r.name} className="flex flex-col gap-0.5 px-4 py-2 text-sm">
                  <p className="font-medium break-all">{r.name}</p>
                  <p className="text-xs break-all text-muted-foreground">
                    {[r.harness, r.image, r.digest].filter(Boolean).join(" · ")}
                  </p>
                  {reproducible ? (
                    <p className="text-xs text-muted-foreground">
                      {reproducible.status === "True" ? "Reproducible" : "Not reproducible"}:{" "}
                      {reproducible.message}
                    </p>
                  ) : null}
                </li>
              );
            })}
          </ul>
        )
      }
    </Reading>
  );
}

function Yaml({ name }: { name: string }) {
  const { query, result } = useOne<{ id: string; yaml: string }, PlatformError>({
    resource: "agent-yaml",
    id: name,
    errorNotification: false,
  });
  return (
    <Reading query={query}>
      {() => (
        <section
          aria-label={`YAML of ${name}`}
          // a long line scrolls inside the box, which the keyboard must reach
          // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrollable region
          tabIndex={0}
          className="overflow-x-auto rounded-xl border bg-muted p-3"
        >
          <pre className="font-mono text-xs">{result?.yaml}</pre>
        </section>
      )}
    </Reading>
  );
}

function Found({ agent }: { agent: Agent }) {
  const reason = reasonOf(agent);
  const reasons = "yamlOnly" in agent.representation ? agent.representation.yamlOnly : [];
  return (
    <>
      <div className="flex flex-wrap items-start justify-between gap-x-3 gap-y-1">
        <h2 className="text-lg font-medium break-words">{agent.title || agent.name}</h2>
        <StateBadge state={agent.state} />
      </div>
      {agent.description ? <p className={quiet}>{agent.description}</p> : null}
      {reason ? <p className="text-sm break-words">{reason}</p> : null}
      {agent.managedBy === "gitops" ? <InlineStatus>{GITOPS_LINE}</InlineStatus> : null}
      {reasons.length > 0 ? (
        <div className="text-sm">
          <p>{YAML_ONLY_LINE}</p>
          <ul className="mt-1 list-disc ps-5 text-muted-foreground">
            {reasons.map((r) => (
              <li key={`${r.object} ${r.path}`} className="break-words">
                {r.object} {r.path}: {r.reason}
              </li>
            ))}
          </ul>
        </div>
      ) : null}
      <Tabs defaultValue="status" className="gap-4">
        <TabsList aria-label="About this agent" className="h-9 border-b">
          <TabsTrigger value="status">Status</TabsTrigger>
          <TabsTrigger value="events">Events</TabsTrigger>
          <TabsTrigger value="revisions">Revisions</TabsTrigger>
          <TabsTrigger value="yaml">YAML</TabsTrigger>
        </TabsList>
        {/* a tab reads when it is opened, not before */}
        <TabsContent value="status">
          <Status agent={agent} />
        </TabsContent>
        <TabsContent value="events">
          <Events name={agent.name} />
        </TabsContent>
        <TabsContent value="revisions">
          <Revisions name={agent.name} />
        </TabsContent>
        <TabsContent value="yaml">
          <Yaml name={agent.name} />
        </TabsContent>
      </Tabs>
    </>
  );
}

function One({ name }: { name: string }) {
  const { query, result } = useOne<Agent & { id: string }, PlatformError>({
    resource: "agents",
    id: name,
    errorNotification: false,
  });
  return <Reading query={query}>{() => (result ? <Found agent={result} /> : null)}</Reading>;
}

/** `/admin/agent?name=…`: one agent, read only, for a person `GET /v1/me` says may read agents. */
export function AgentDetail() {
  const name = useSearchParams().get("name") ?? "";
  const access = useCan({ resource: "agents", action: "show" });
  return (
    <div className="flex flex-col gap-4">
      <Link href="/admin" className="inline-flex items-center gap-1 self-start text-sm">
        <ArrowLeftIcon aria-hidden="true" className="size-4" />
        All agents
      </Link>
      {access.isPending ? <LoadingStatus>Loading</LoadingStatus> : null}
      {access.isError ? (
        <PlatformProblem error={access.error} retry={() => void access.refetch()} />
      ) : null}
      {access.data && !access.data.can ? <NoAccess permission={PERMISSION_AGENTS_READ} /> : null}
      {access.data?.can ? <One key={name} name={name} /> : null}
    </div>
  );
}
