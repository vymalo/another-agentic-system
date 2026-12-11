"use client";

import { ArrowLeftIcon } from "lucide-react";
import Link from "next/link";
import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { TEAMS_LABEL } from "@/features/session/components/account-menu";
import { openSignIn } from "@/lib/api/session";
import { useTeams } from "../hooks/use-teams";
import { TeamRow } from "./team-row";

/**
 * `/teams`: a person's saved team presets (ADR 0074, docs/api/teams-v1.md). The page lists them and deletes one behind a
 * confirmation. The editor and the picker at a new chat are later slices of the web (T8), so a preset is made through the
 * API until then. A deployment that has no presets (a 404) says that.
 */
export function TeamsPage() {
  const view = useTeams();
  const { state } = view;
  return (
    <main className="mx-auto flex min-h-dvh w-full max-w-3xl flex-col gap-6 px-4 py-6 md:px-6">
      <header className="flex flex-col gap-3">
        <Button asChild variant="ghost" size="sm" className="-ms-2 self-start">
          <Link href="/">
            <ArrowLeftIcon aria-hidden="true" />
            Back to chat
          </Link>
        </Button>
        <h1 className="text-[1.75rem] leading-tight font-medium tracking-tight">{TEAMS_LABEL}</h1>
        <p className="text-sm text-muted-foreground">
          A team is a lead and other agents that work in one chat and hand work to each other. A
          saved team is yours alone.
        </p>
      </header>
      {state.status === "loading" ? <LoadingStatus>Loading your teams</LoadingStatus> : null}
      {state.status === "off" ? (
        <InlineStatus role="status">This deployment does not offer teams.</InlineStatus>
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
          You are signed out. Sign in to see your teams.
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
          <section aria-labelledby="teams-list" className="flex flex-col gap-3">
            <h2 id="teams-list" className="text-sm font-medium">
              Your teams{" "}
              <span className="font-normal text-muted-foreground">
                ({state.held} of {state.limit})
              </span>
            </h2>
            {state.items.length === 0 ? (
              <p className="text-sm text-muted-foreground">You have no saved teams yet.</p>
            ) : (
              <ul aria-label="Your teams" className="flex flex-col gap-3">
                {state.items.map((team) => (
                  <TeamRow key={team.id} team={team} actions={view} />
                ))}
              </ul>
            )}
          </section>
        </>
      ) : null}
    </main>
  );
}
