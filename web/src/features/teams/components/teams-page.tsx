"use client";

import { ArrowLeftIcon, PlusIcon } from "lucide-react";
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { useAgents } from "@/features/agents/hooks/use-agents";
import { useUiConfig } from "@/features/chat/hooks/use-ui-config";
import { TEAMS_LABEL } from "@/features/session/components/account-menu";
import { openSignIn } from "@/lib/api/session";
import type { ApiTeamSummary } from "@/lib/api/types";
import { useTeams } from "../hooks/use-teams";
import { blankTeam, fieldsOf, type TeamFields } from "../lib/editor";
import { type FormOutcome, TeamForm } from "./team-form";
import { TeamRow } from "./team-row";

type Limits = NonNullable<ReturnType<typeof useUiConfig>["config"]["teams"]>;

type View =
  | { kind: "list" }
  | { kind: "opening" }
  | {
      kind: "form";
      mode: "create" | "edit";
      heading: string;
      initial: TeamFields;
      /** Edit: the id and the revision the form was opened at, which a save is based on. */
      base?: { id: string; revision: string };
      /** A new token remounts the form, so "Load the current version" starts it again from what was read. */
      token: number;
    };

/**
 * `/teams`: a person's saved team presets (ADR 0074, docs/api/teams-v1.md). The page lists them, makes and edits one in a
 * form (offered when `GET /api/config` has `teams`, which also gives the limits the form shows) and deletes one behind a
 * confirmation. The picker at a new chat is a later slice of the web (T8). A deployment that has no presets (a 404) says
 * that. The server judges every value; the form draws its answers beside the field.
 */
export function TeamsPage() {
  const view = useTeams();
  const ui = useUiConfig();
  const limits = ui.config.teams;
  const { state } = view;
  const [shown, setShown] = useState<View>({ kind: "list" });
  const [notice, setNotice] = useState<{ text: string; tone: "muted" | "warning" } | null>(null);
  const opener = useRef<string | null>(null);
  const tokens = useRef(0);
  // the opening that is current: an answer for an earlier one is ignored
  const opening = useRef(0);
  const editing = shown.kind === "form";
  const agents = useAgents(editing);

  // when the list is back, the focus returns to the button that opened what was closed (or the list, if that is gone)
  const listing = shown.kind === "list";
  useEffect(() => {
    if (!listing || state.status !== "ready") return;
    const key = opener.current;
    opener.current = null;
    if (!key) return;
    const target =
      document.querySelector<HTMLElement>(`[data-opener="${key}"]`) ??
      document.getElementById("teams-list");
    target?.focus();
  }, [listing, state.status]);

  const close = (text?: string) => {
    opening.current++;
    setNotice(text ? { text, tone: "muted" } : null);
    setShown({ kind: "list" });
  };

  function create(l: Limits) {
    opener.current = "new";
    opening.current++;
    setNotice(null);
    setShown({
      kind: "form",
      mode: "create",
      heading: "New team",
      initial: blankTeam(l),
      token: ++tokens.current,
    });
  }

  async function edit(summary: ApiTeamSummary) {
    opener.current = `edit:${summary.id}`;
    const mine = ++opening.current;
    setNotice(null);
    setShown({ kind: "opening" });
    const result = await view.get(summary.id);
    if (mine !== opening.current) return;
    if (!result.ok) {
      setNotice({ text: result.failure.message, tone: "warning" });
      setShown({ kind: "list" });
      if (result.failure.reread) view.reload();
      return;
    }
    const team = result.value;
    setShown({
      kind: "form",
      mode: "edit",
      heading: `Edit “${team.title}”`,
      initial: fieldsOf(team),
      base: { id: team.id, revision: team.revision },
      token: ++tokens.current,
    });
  }

  /** "Load the current version": the preset is read again and the form starts from it. Answers why it could not. */
  async function loadCurrent(): Promise<string | null> {
    if (shown.kind !== "form" || !shown.base) return null;
    const mine = opening.current;
    const result = await view.get(shown.base.id);
    // cancelled, or another form opened, while it was read: the answer is for a form that is gone
    if (mine !== opening.current) return null;
    if (!result.ok) {
      if (result.failure.gone) {
        setNotice({ text: result.failure.message, tone: "warning" });
        setShown({ kind: "list" });
        view.reload();
      }
      return result.failure.message;
    }
    const team = result.value;
    setShown({
      kind: "form",
      mode: "edit",
      heading: `Edit “${team.title}”`,
      initial: fieldsOf(team),
      base: { id: team.id, revision: team.revision },
      token: ++tokens.current,
    });
    return null;
  }

  async function save(input: Parameters<typeof view.create>[0], l: Limits): Promise<FormOutcome> {
    if (shown.kind !== "form") return { ok: true };
    const ctx = { ...l, name: input.name };
    const result =
      shown.mode === "edit" && shown.base
        ? await view.replace(shown.base.id, shown.base.revision, input, ctx)
        : await view.create(input, ctx);
    if (!result.ok) return result;
    close(`Saved “${result.value.title}”.`);
    return { ok: true };
  }

  const agentsNote = editing
    ? agents.error
      ? "Your agents could not be read, so the list below may be missing some. Try again in a moment."
      : agents.loading && agents.agents.length === 0
        ? "Loading your agents."
        : null
    : null;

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
          {notice ? (
            <InlineStatus tone={notice.tone} role="status">
              {notice.text}
            </InlineStatus>
          ) : null}
          {shown.kind === "opening" ? <LoadingStatus>Loading the team</LoadingStatus> : null}
          {shown.kind === "form" && limits ? (
            <TeamForm
              key={shown.token}
              heading={shown.heading}
              mode={shown.mode}
              initial={shown.initial}
              limits={limits}
              agents={agents.agents}
              agentsNote={agentsNote}
              onSubmit={(input) => save(input, limits)}
              onCancel={() => close()}
              {...(shown.base ? { onLoadCurrent: loadCurrent } : {})}
            />
          ) : null}
          {shown.kind !== "list" ? null : state.readError ? (
            <InlineStatus
              tone="warning"
              role="status"
              action={{ label: "Try again", onClick: view.reload }}
            >
              The list could not be refreshed: {state.readError} What is shown may be out of date.
            </InlineStatus>
          ) : null}
          {shown.kind === "list" ? (
            <section aria-labelledby="teams-list" className="flex flex-col gap-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h2 id="teams-list" tabIndex={-1} className="text-sm font-medium outline-none">
                  Your teams{" "}
                  <span className="font-normal text-muted-foreground">
                    ({state.held} of {state.limit})
                  </span>
                </h2>
                {limits ? (
                  <Button
                    type="button"
                    size="sm"
                    data-opener="new"
                    disabled={state.held >= state.limit}
                    onClick={() => create(limits)}
                  >
                    <PlusIcon aria-hidden="true" />
                    New team
                  </Button>
                ) : null}
              </div>
              {limits && state.held >= state.limit ? (
                <p className="text-sm text-muted-foreground">
                  You have {state.limit} teams, the most one person can have. Delete one to add
                  another.
                </p>
              ) : null}
              {state.items.length === 0 ? (
                <p className="text-sm text-muted-foreground">You have no saved teams yet.</p>
              ) : (
                <ul aria-label="Your teams" className="flex flex-col gap-3">
                  {state.items.map((team) => (
                    <TeamRow
                      key={team.id}
                      team={team}
                      actions={view}
                      {...(limits ? { onEdit: () => edit(team) } : {})}
                    />
                  ))}
                </ul>
              )}
            </section>
          ) : null}
        </>
      ) : null}
    </main>
  );
}
