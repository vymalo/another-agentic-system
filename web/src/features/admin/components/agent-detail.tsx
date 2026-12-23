"use client";

import { useCan, useList, useOne } from "@refinedev/core";
import { ArrowLeftIcon } from "lucide-react";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { type ReactNode, useState } from "react";
import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { PERMISSION_AGENTS_READ, type PlatformError } from "@/lib/platform/client";
import type { AgentDetail as Agent, AgentEvent, RevisionSummary } from "@/lib/platform/types";
import type { Version } from "../edit/edit-page";
import { flatten, isFormKind } from "../lib/agent-form";
import { KINDS, moment, reasonOf } from "../lib/agents";
import { AgentActions } from "./agent-actions";
import { AgentEdit, editableForm, newAgent } from "./agent-edit";
import { Conditions, card } from "./conditions";
import { NoAccess, PlatformProblem } from "./platform-problem";
import { StateBadge } from "./state-badge";
import { useAccess } from "./use-access";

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

function Status({ agent }: { agent: Agent }) {
  const access = useAccess([agent]);
  const endpoints = Object.entries(agent.status?.endpoints ?? {}).filter(
    (entry): entry is [string, string] => typeof entry[1] === "string",
  );
  const rows: [string, string][] = [
    ["Name", agent.name],
    ["Kind", agent.kind ? KINDS[agent.kind] : "Unknown"],
    ["Audience", access.of(agent).words],
    ["Managed by", agent.managedBy === "gitops" ? "GitOps" : "Dashboard"],
    ...(agent.tags.length > 0 ? [["Tags", agent.tags.join(", ")] as [string, string]] : []),
    ...(agent.configDigest ? [["Configuration", agent.configDigest] as [string, string]] : []),
    ...endpoints,
  ];
  if (access.pending) return <LoadingStatus>Loading</LoadingStatus>;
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

export const SAVING_LINE = "The change is saved. The operator has not acted on it yet.";
export const SUSPENDING_LINE = "Suspend is asked for, and not done yet.";
export const DELETING_LINE = "Delete is asked for, and not done yet.";
export const STOPPED_LINE = "It is stopped. It stays stopped until its settings are fixed.";

/** A blocked agent never reaches the state `suspended`: only the runtime's phase says it is stopped. */
const stoppedBlocked = (agent: Agent) =>
  agent.state === "blocked" && agent.status?.runtime?.phase === "Suspended";

/** What the API says is asked and not done. A sleeping agent is `suspended` with no suspend asked: nothing to say. */
function pendingOf(agent: Agent): string | null {
  if (agent.deleting || agent.state === "deleting") return DELETING_LINE;
  if (agent.state === "saving") return SAVING_LINE;
  if (stoppedBlocked(agent)) return null;
  return agent.suspend && agent.state !== "suspended" ? SUSPENDING_LINE : null;
}

function Found({
  agent,
  reload,
}: {
  agent: Agent & { etag: string };
  reload: () => Promise<void>;
}) {
  const reason = reasonOf(agent);
  const writes = useCan({ resource: "agents", action: "edit" });
  const reasons = "yamlOnly" in agent.representation ? agent.representation.yamlOnly : [];
  const pending = pendingOf(agent);
  return (
    <>
      <div className="flex flex-wrap items-start justify-between gap-x-3 gap-y-1">
        <h2 className="text-lg font-medium break-words">{agent.title || agent.name}</h2>
        <StateBadge state={agent.state} />
      </div>
      {agent.description ? <p className={quiet}>{agent.description}</p> : null}
      {reason ? <p className="text-sm break-words">{reason}</p> : null}
      {stoppedBlocked(agent) && !agent.deleting ? (
        <InlineStatus>{STOPPED_LINE}</InlineStatus>
      ) : null}
      {agent.managedBy === "gitops" ? <InlineStatus>{GITOPS_LINE}</InlineStatus> : null}
      {pending ? (
        <div className="flex flex-wrap items-center gap-2">
          <InlineStatus>{pending}</InlineStatus>
          <Button type="button" variant="outline" size="sm" onClick={() => void reload()}>
            Read again
          </Button>
        </div>
      ) : null}
      {writes.data?.can && editableForm(agent) ? (
        <Button asChild variant="outline" size="sm" className="self-start">
          <Link href={`/admin/agent?name=${encodeURIComponent(agent.name)}&edit`} prefetch={false}>
            Edit
          </Link>
        </Button>
      ) : null}
      <AgentActions agent={agent} reload={reload} />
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
  const { query, result } = useOne<Agent & { id: string; etag: string }, PlatformError>({
    resource: "agents",
    id: name,
    errorNotification: false,
  });
  const reload = async () => {
    await query.refetch();
  };
  // a read again that fails leaves the page, and what was said about a write, unless the agent is gone
  const gone = (query.error as PlatformError | null)?.slug === "not-found";
  const editing = useSearchParams().has("edit");
  const writes = useCan({ resource: "agents", action: "edit" });
  // what was on screen when the edit began: a read behind it changes nothing typed
  const [held, setHeld] = useState<Version | null>(null);
  const form = result ? editableForm(result) : undefined;
  if (editing && !held && result && form && writes.data?.can && !query.isFetching) {
    setHeld({ form: flatten(form), etag: result.etag, seen: result });
  }
  if (!editing && held) setHeld(null);
  if (editing && held) return <AgentEdit name={name} version={held} />;
  if (result && !gone) return <Found agent={result} reload={reload} />;
  return <Reading query={query}>{() => null}</Reading>;
}

/** `/admin/agent?name=…`: one agent, for a person `GET /v1/me` says may read agents. */
export function AgentDetail() {
  const params = useSearchParams();
  const name = params.get("name") ?? "";
  const creating = !params.has("name") && params.has("new");
  // `?new` alone is a coder
  const asked = params.get("new");
  const kind = isFormKind(asked) ? asked : "coder";
  const access = useCan({ resource: "agents", action: "show" });
  const create = useCan({ resource: "agents", action: "create" });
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
      {access.data?.can && !creating ? <One key={name} name={name} /> : null}
      {access.data?.can && creating && create.data?.can ? (
        <AgentEdit key={kind} version={{ form: flatten(newAgent(kind)), etag: null }} />
      ) : null}
      {access.data?.can && creating && create.data && !create.data.can ? (
        <NoAccess permission="platform:agents.write" />
      ) : null}
    </div>
  );
}
