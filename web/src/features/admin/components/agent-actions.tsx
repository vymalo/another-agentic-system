"use client";

import { useCan, useDelete, useUpdate } from "@refinedev/core";
import { useRouter } from "next/navigation";
import { useRef, useState } from "react";
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { PlatformError } from "@/lib/platform/client";
import type { AgentDetail } from "@/lib/platform/types";
import { type Refusal, refusalOf } from "../edit/form";
import { RefusalSummary } from "../edit/notices";
import { formOf, namesAgentSecret } from "../lib/agents";

export const CHANGED_SINCE_LINE =
  "It changed since this page was read, so nothing was written. Look at it again, then ask again.";
export const SIGN_IN_LINE =
  "The Platform API did not accept your sign-in. Sign in, then ask again.";
export const NO_FORM_LINE =
  "Suspend and resume need a form, so they are not offered for this agent.";
export const NEEDS_PICK_LINE =
  "This agent names a Secret: suspending or resuming it also needs the permission platform:secrets.pick.";

/* What the platform does, in its own code: suspend scales the workloads to zero; a delete keeps the data. */
export const SUSPEND_LINES = [
  "The platform stops the agent: it scales it to zero.",
  "Work that runs now is not waited for: it has only the time a stopping pod gets.",
  "The agent takes no requests until you resume it. Its settings, database and volumes stay.",
];
export const DELETE_LINES = [
  "This removes the agent and its configuration, and stops what it runs, work in progress too.",
  "Conversations in the chat are not deleted. The models, tool servers and Secrets it uses stay.",
];
export const KEPT_LINE =
  "Its database and work volumes are kept. The operator deletes kept data later: by default after 90 days.";
export const UNKNOWN_DATA_LINE =
  "This page cannot tell whether its data is kept: see deletionPolicy in its YAML. This cannot be undone.";

type Props = { agent: AgentDetail & { etag: string }; reload: () => Promise<void> };

function refused(error: unknown): Refusal {
  const refusal = refusalOf(error, []);
  if (!(error instanceof PlatformError)) return refusal;
  if (error.slug === "stale") return { ...refusal, line: CHANGED_SINCE_LINE };
  return error.kind === "unauthorized" ? { ...refusal, line: SIGN_IN_LINE } : refusal;
}

const isStale = (error: unknown) => error instanceof PlatformError && error.slug === "stale";

/** What a person was asked about: the agent on screen then, and its form. */
type Asked = { agent: Props["agent"]; form: Record<string, unknown> };

/** Suspend, or resume: the whole form as it was read, with `suspend` set, conditional on that version. */
function SuspendButton({ agent, form, reload }: Props & { form: Record<string, unknown> }) {
  const suspended = agent.suspend;
  const action = suspended ? "resume" : "suspend";
  const { mutateAsync: update } = useUpdate();
  const button = useRef<HTMLButtonElement>(null);
  // what the person was asked about: the version that was on screen when the dialog opened
  const [asked, setAsked] = useState<Asked | null>(null);
  const [refusal, setRefusal] = useState<{ of: "suspend" | "resume"; why: Refusal } | null>(null);
  const [stale, setStale] = useState(false);
  const [busy, setBusy] = useState(false);

  const write = async (seen: Asked) => {
    if (busy) return;
    setBusy(true);
    setRefusal(null);
    try {
      await update({
        resource: "agents",
        id: agent.name,
        values: { ...seen.form, suspend: !suspended },
        meta: { etag: seen.agent.etag, seen: seen.agent },
        successNotification: false,
        errorNotification: false,
      });
      setAsked(null);
      await reload();
    } catch (error) {
      setRefusal({ of: action, why: refused(error) });
      if (isStale(error)) setStale(true);
      // what is there now, so that the person asks about that
      await reload();
    } finally {
      setBusy(false);
    }
  };

  const summary = refusal ? <RefusalSummary refusal={refusal.why} action={refusal.of} /> : null;
  return (
    <>
      <Button
        ref={button}
        type="button"
        variant="outline"
        size="sm"
        // not `disabled`: the focus stays on it while the API answers
        aria-disabled={busy}
        onClick={() => {
          if (busy) return;
          setRefusal(null);
          setStale(false);
          if (suspended) void write({ agent, form });
          else setAsked({ agent, form });
        }}
      >
        {suspended ? (busy ? "Resuming" : "Resume") : "Suspend"}
      </Button>
      {asked === null && summary ? <div className="basis-full">{summary}</div> : null}
      <AlertDialog
        open={asked !== null}
        onOpenChange={(open) => {
          if (open) return;
          setAsked(null);
          setRefusal(null);
        }}
      >
        <AlertDialogContent
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            button.current?.focus();
          }}
        >
          <AlertDialogHeader>
            <AlertDialogTitle>Suspend {agent.name}?</AlertDialogTitle>
            <AlertDialogDescription asChild>
              <div className="flex flex-col gap-2">
                {SUSPEND_LINES.map((line) => (
                  <p key={line}>{line}</p>
                ))}
              </div>
            </AlertDialogDescription>
          </AlertDialogHeader>
          {summary}
          <AlertDialogFooter>
            <AlertDialogCancel type="button">Keep it running</AlertDialogCancel>
            {/* after a stale answer the dialog is opened again, on what is there now */}
            <Button
              type="button"
              disabled={busy || stale}
              onClick={() => asked && void write(asked)}
            >
              {busy ? "Suspending" : "Suspend"}
            </Button>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}

/** Delete, after the agent's name is typed; it names the version that was on screen when the dialog opened. */
function DeleteAgent({ agent, reload }: Props) {
  const router = useRouter();
  const { mutateAsync } = useDelete();
  const [asked, setAsked] = useState<Props["agent"] | null>(null);
  const [typed, setTyped] = useState("");
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const [stale, setStale] = useState(false);
  const [busy, setBusy] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const ready = typed === agent.name && !busy && !stale;

  const remove = async (seen: Props["agent"]) => {
    setBusy(true);
    setRefusal(null);
    try {
      const { data } = await mutateAsync({
        resource: "agents",
        id: agent.name,
        meta: { etag: seen.etag, seen },
        successNotification: false,
        errorNotification: false,
      });
      if ((data as { gone?: boolean } | undefined)?.gone) return router.replace("/admin");
      setAsked(null);
      await reload();
    } catch (error) {
      setRefusal(refused(error));
      if (isStale(error)) setStale(true);
      await reload();
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <Button
        ref={button}
        type="button"
        variant="outline"
        size="sm"
        className="text-destructive"
        onClick={() => {
          setTyped("");
          setRefusal(null);
          setStale(false);
          setAsked(agent);
        }}
      >
        Delete
      </Button>
      <AlertDialog open={asked !== null} onOpenChange={(open) => !open && setAsked(null)}>
        <AlertDialogContent
          onCloseAutoFocus={(event) => {
            event.preventDefault();
            button.current?.focus();
          }}
        >
          <form
            className="flex min-w-0 flex-col gap-4"
            onSubmit={(event) => {
              event.preventDefault();
              if (ready && asked !== null) void remove(asked);
            }}
          >
            <AlertDialogHeader>
              <AlertDialogTitle>Delete agent {agent.name}?</AlertDialogTitle>
              <AlertDialogDescription asChild>
                <div className="flex flex-col gap-2">
                  {[...DELETE_LINES, formOf(agent) ? KEPT_LINE : UNKNOWN_DATA_LINE].map((line) => (
                    <p key={line}>{line}</p>
                  ))}
                </div>
              </AlertDialogDescription>
            </AlertDialogHeader>
            {refusal ? <RefusalSummary refusal={refusal} action="delete" /> : null}
            <div className="flex flex-col gap-1 text-sm">
              <label htmlFor="delete-agent-name">
                Type <span className="font-mono">{agent.name}</span> to confirm
              </label>
              <Input
                id="delete-agent-name"
                value={typed}
                autoComplete="off"
                spellCheck={false}
                onChange={(event) => setTyped(event.target.value)}
              />
            </div>
            <AlertDialogFooter>
              <AlertDialogCancel type="button">Keep it</AlertDialogCancel>
              <Button type="submit" variant="destructive" disabled={!ready}>
                {busy ? "Deleting" : "Delete"}
              </Button>
            </AlertDialogFooter>
          </form>
        </AlertDialogContent>
      </AlertDialog>
    </>
  );
}

/**
 * What a person may do to an agent. Nothing without `platform:agents.write`, and nothing to one GitOps manages or
 * one being deleted: the Platform API refuses those anyway, and stays the judge of every request.
 */
export function AgentActions({ agent, reload }: Props) {
  const writes = useCan({ resource: "agents", action: "edit" });
  const picks = useCan({ resource: "secret-keys", action: "list" });
  if (!writes.data?.can) return null;
  if (agent.managedBy !== "dashboard" || agent.deleting || agent.state === "deleting") return null;
  const form = formOf(agent);
  const needsPick = form !== undefined && namesAgentSecret(form) && !picks.data?.can;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-2">
        {form && !needsPick ? (
          <SuspendButton key={agent.name} agent={agent} form={form} reload={reload} />
        ) : null}
        <DeleteAgent agent={agent} reload={reload} />
      </div>
      {form === undefined ? <p className="text-sm text-muted-foreground">{NO_FORM_LINE}</p> : null}
      {needsPick && picks.data ? (
        <p className="text-sm text-muted-foreground">{NEEDS_PICK_LINE}</p>
      ) : null}
    </div>
  );
}
