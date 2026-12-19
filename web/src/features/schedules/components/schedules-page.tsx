"use client";

import { ArrowLeftIcon, PlusIcon } from "lucide-react";
import Link from "next/link";
import { useState } from "react";
import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { useAgents } from "@/features/agents/hooks/use-agents";
import { SCHEDULES_LABEL } from "@/features/session/components/account-menu";
import { openSignIn } from "@/lib/api/session";
import type { ApiAgent, ApiCreateSchedule } from "@/lib/api/types";
import { useFollowLimit } from "../hooks/use-follow-limit";
import { useSchedules } from "../hooks/use-schedules";
import { type FormOutcome, ScheduleForm } from "./schedule-form";
import { ScheduleRow } from "./schedule-row";

/**
 * `/schedules`: what a person has the orchestrator send for them, and when (issue #414, docs/api/schedules-v1.md). The
 * list is the person's own and can be narrowed to one agent (`?agent=`). The server enforces everything, so the form
 * offers the agents the person may invoke (`GET /api/agents`) and says each refusal beside its field. A deployment
 * that has no schedules (a 404) says that. The list is read again whenever the window regains focus, which is how a
 * firing (a new chat, a new next time) shows here.
 */
export function SchedulesPage() {
  const [agent, setAgent] = useState("");
  const view = useSchedules(agent);
  const agents = useAgents(true);
  const followHours = useFollowLimit();
  const [adding, setAdding] = useState(false);
  const [added, setAdded] = useState(false);
  const { state } = view;
  const nameOf = (id: string) => agents.agents.find((a: ApiAgent) => a.id === id)?.name ?? id;

  async function add(body: ApiCreateSchedule): Promise<FormOutcome> {
    setAdded(false);
    const result = await view.add(body);
    if (!result.ok) {
      return {
        ok: false,
        message: result.failure.message,
        ...(result.failure.field ? { field: result.failure.field } : {}),
      };
    }
    setAdding(false);
    setAdded(true);
    return { ok: true };
  }

  return (
    <main className="mx-auto flex min-h-dvh w-full max-w-3xl flex-col gap-6 px-4 py-6 md:px-6">
      <header className="flex flex-col gap-3">
        <Button asChild variant="ghost" size="sm" className="-ms-2 self-start">
          <Link href="/">
            <ArrowLeftIcon aria-hidden="true" />
            Back to chat
          </Link>
        </Button>
        <h1 className="text-[1.75rem] leading-tight font-medium tracking-tight">
          {SCHEDULES_LABEL}
        </h1>
        <p className="text-sm text-muted-foreground">
          A schedule sends a prompt to an agent at the times you choose, as if you had typed it.
          Every firing lands in one chat of yours, and the schedule is yours alone.
        </p>
      </header>
      {state.status === "loading" ? <LoadingStatus>Loading your schedules</LoadingStatus> : null}
      {state.status === "off" ? (
        <InlineStatus role="status">This deployment does not offer schedules.</InlineStatus>
      ) : null}
      {state.status === "no-access" ? (
        <InlineStatus role="status">
          Your roles grant no access to this app. Ask whoever runs this deployment for a role.
        </InlineStatus>
      ) : null}
      {state.status === "signed-out" ? (
        <InlineStatus
          role="status"
          action={{
            label: "Sign in",
            onClick: () => {
              if (openSignIn() === "none") view.reload();
            },
          }}
        >
          You are signed out. Sign in to see your schedules.
        </InlineStatus>
      ) : null}
      {state.status === "error" ? (
        <InlineStatus
          tone="error"
          role="alert"
          action={{ label: "Try again", onClick: view.reload }}
        >
          {state.message}
        </InlineStatus>
      ) : null}
      {state.status === "ready" ? (
        <>
          {state.readError ? (
            <InlineStatus
              tone="warning"
              role="status"
              action={{ label: "Try again", onClick: view.reload }}
            >
              The list could not be refreshed: {state.readError} What is shown may be out of date.
            </InlineStatus>
          ) : null}
          {added ? <InlineStatus role="status">Schedule added.</InlineStatus> : null}
          <section aria-labelledby="schedules-list" className="flex flex-col gap-3">
            <div className="flex flex-wrap items-end justify-between gap-3">
              <h2 id="schedules-list" className="text-sm font-medium">
                Your schedules{" "}
                <span className="font-normal text-muted-foreground">
                  ({state.held} of {state.limit})
                </span>
              </h2>
              <div className="flex items-center gap-2">
                <Label htmlFor="schedules-agent" className="text-sm font-normal">
                  Show agent
                </Label>
                <NativeSelect
                  id="schedules-agent"
                  value={agent}
                  className="w-44"
                  onChange={(e) => setAgent(e.target.value)}
                >
                  <NativeSelectOption value="">All agents</NativeSelectOption>
                  {agents.agents.map((a: ApiAgent) => (
                    <NativeSelectOption key={a.id} value={a.id}>
                      {a.name}
                    </NativeSelectOption>
                  ))}
                </NativeSelect>
              </div>
            </div>
            {state.items.length === 0 ? (
              <p className="text-sm text-muted-foreground">
                {agent === ""
                  ? "You have no schedules yet."
                  : `You have no schedules for ${nameOf(agent)}.`}
              </p>
            ) : (
              <ul aria-label="Your schedules" className="flex flex-col gap-3">
                {state.items.map((schedule) => (
                  <ScheduleRow
                    key={schedule.id}
                    schedule={schedule}
                    agentName={nameOf(schedule.agent)}
                    actions={view}
                    followHours={followHours}
                  />
                ))}
              </ul>
            )}
          </section>
          <section aria-labelledby="schedules-add" className="flex flex-col gap-3">
            <h2 id="schedules-add" className="text-sm font-medium">
              Add a schedule
            </h2>
            {state.held >= state.limit ? (
              <p className="text-sm text-muted-foreground">
                You have {state.limit} schedules, the most one person can have. Delete one to add
                another.
              </p>
            ) : adding || state.items.length === 0 ? (
              <div className="rounded-xl border bg-card px-4 py-4">
                <ScheduleForm
                  agents={agents.agents}
                  {...(agent ? { agent } : {})}
                  onSubmit={add}
                  {...(state.items.length > 0 ? { onCancel: () => setAdding(false) } : {})}
                />
              </div>
            ) : (
              <Button
                type="button"
                variant="outline"
                className="self-start"
                onClick={() => {
                  setAdded(false);
                  setAdding(true);
                }}
              >
                <PlusIcon aria-hidden="true" />
                Add a schedule
              </Button>
            )}
          </section>
        </>
      ) : null}
    </main>
  );
}
