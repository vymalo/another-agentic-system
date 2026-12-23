"use client";

import { useCan, useOne, useUpdate } from "@refinedev/core";
import { ArrowLeftIcon } from "lucide-react";
import Link from "next/link";
import { type FormEvent, useEffect, useRef, useState } from "react";
import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { PlatformError } from "@/lib/platform/client";
import type { AgentDetail } from "@/lib/platform/types";
import { NoAccess, PlatformProblem } from "../components/platform-problem";
import { merge, type Refusal, refusalOf, same, withMember } from "../edit/form";
import { useLeaveGuard } from "../edit/leave-guard";
import {
  CHOOSE_LINE,
  Conflicts,
  GONE_READ_ONLY_LINE,
  type Loaded,
  RefusalSummary,
  type Side,
  STATUS_ONLY_LINE,
  Stale,
} from "../edit/notices";
import type { SeenAgent } from "../lib/agent-write";
import { formOf, namesAgentSecret } from "../lib/agents";
import { isCloudAgent, OWNER_WORDS, reachOf, reachWords, widening } from "../lib/audience";
import { platformDataProvider } from "../lib/data-provider";
import type { Form } from "../lib/kinds";

export const NO_ROLE_LINE = "With no role, only administrators may use it.";
export const NEEDS_PICK_LINE =
  "Saving needs the permission platform:secrets.pick too, because this agent names a Secret.";

type Agent = AgentDetail & { etag: string };
type Mode = "admins" | "everyone" | "roles";
type Choice = { mode: Mode; text: string };
type After412 =
  | { step: "stale" }
  | { step: "status-only" }
  | ({ step: "merged" } & Loaded)
  | { step: "read-only" };

const MODES: readonly [Mode, string][] = [
  ["admins", "Administrators only"],
  ["everyone", "Everyone who may use agents"],
  ["roles", "People with these roles"],
];

/** Why the audience cannot be set here, or nothing. */
function fixed(agent: Agent): React.ReactNode {
  if (isCloudAgent(agent.name)) return `${OWNER_WORDS}: the chat ignores an audience here.`;
  if (agent.managedBy === "gitops") return "GitOps manages this agent: it is read only here.";
  if (agent.deleting) return "It is being deleted.";
  const form = formOf(agent);
  if (!form) return "No form can save this agent, so its audience cannot be changed here.";
  if (typeof form.policy === "string") {
    return (
      <>
        Its audience is set by the policy{" "}
        <Link href={`/admin/policies?name=${encodeURIComponent(form.policy)}`} prefetch={false}>
          policy {form.policy}
        </Link>
        . A change there reaches every agent that names it.
      </>
    );
  }
  return null;
}

const choiceOf = (audience: unknown): Choice => {
  const reach = reachOf(audience);
  return { mode: reach.kind, text: reach.kind === "roles" ? reach.roles.join("\n") : "" };
};

/** The audience a choice says; `undefined` is no member: administrators only. */
function audienceFrom({ mode, text }: Choice): string[] | undefined {
  if (mode === "everyone") return ["*"];
  if (mode === "admins") return undefined;
  const lines = text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
  return lines.length ? lines : undefined;
}

/** The version the editor works on: the form, its tag, and the agent they were read from. */
type Held = { form: Form; etag: string; seen: SeenAgent };

/**
 * Who may use one agent. The whole form that was read is sent back with the audience changed, conditional on that
 * version: nothing is written over another person's change.
 */
function Editor({ name, loaded }: { name: string; loaded: Held }) {
  const [base, setBase] = useState(loaded);
  const [choice, setChoice] = useState(() => choiceOf(loaded.form.audience));
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const [conflict, setConflict] = useState<After412 | null>(null);
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState(false);
  const done = useRef<HTMLParagraphElement>(null);
  const mayPick = useCan({ resource: "secret-keys", action: "list" }).data?.can === true;
  const { mutateAsync: update } = useUpdate();

  const audience = audienceFrom(choice);
  // said the same way, the member is sent as it was read
  const draft = same(choiceOf(base.form.audience), choice)
    ? base.form
    : withMember(base.form, "audience", audience);
  const dirty = reachWords(draft.audience) !== reachWords(base.form.audience);
  const guard = useLeaveGuard(dirty);
  const more = widening(base.form.audience, draft.audience);
  const secret = namesAgentSecret(base.form) && !mayPick;
  const undecided =
    conflict?.step === "merged" && conflict.conflicts.some((k) => !conflict.choices[k]);
  const blocked =
    secret || undecided || conflict?.step === "stale" || conflict?.step === "read-only";

  useEffect(() => {
    if (saved) done.current?.focus();
  }, [saved]);

  const choose = (next: Choice) => {
    setChoice(next);
    setSaved(false);
    // typing is keeping mine
    setConflict((c) =>
      c?.step === "merged" && c.conflicts.includes("audience")
        ? {
            ...c,
            mine: withMember(c.mine, "audience", audienceFrom(next)),
            choices: { ...c.choices, audience: "mine" },
          }
        : c,
    );
  };

  const save = async (event: FormEvent) => {
    event.preventDefault();
    if (busy || blocked || !dirty) return;
    setBusy(true);
    setRefusal(null);
    try {
      const { data } = await update({
        resource: "agents",
        id: name,
        values: draft,
        meta: { etag: base.etag, seen: base.seen },
        successNotification: false,
        errorNotification: false,
      });
      const answer = data as unknown as Agent;
      const form = formOf(answer) ?? draft;
      setBase({ form, etag: answer.etag, seen: answer });
      setChoice(choiceOf(form.audience));
      setConflict(null);
      setSaved(true);
    } catch (error) {
      if (error instanceof PlatformError && error.slug === "stale") {
        setConflict({ step: "stale" });
      } else setRefusal(refusalOf(error, ["audience"]));
    } finally {
      setBusy(false);
    }
  };

  /** Reads the agent again and puts the person's change on what is there now. */
  const load = async () => {
    setBusy(true);
    setRefusal(null);
    try {
      const { data } = await platformDataProvider.getOne<Agent>({ resource: "agents", id: name });
      const theirs = formOf(data);
      if (!theirs || fixed(data) !== null) {
        setConflict({ step: "read-only" });
        return;
      }
      if (same(theirs, base.form)) {
        setConflict({ step: "status-only" });
      } else {
        const merged = merge(base.form, draft, theirs);
        setChoice(choiceOf(merged.draft.audience));
        setConflict({ step: "merged", mine: draft, theirs, choices: {}, ...merged });
      }
      setBase({ form: theirs, etag: data.etag, seen: data });
    } catch (error) {
      setRefusal(refusalOf(error, ["audience"]));
    } finally {
      setBusy(false);
    }
  };

  const take = (side: Side) => {
    if (conflict?.step !== "merged") return;
    setChoice(choiceOf(conflict[side].audience));
    setConflict({ ...conflict, choices: { ...conflict.choices, audience: side } });
  };

  const errors = refusal?.fields.audience ?? [];
  const described = errors.length > 0 ? "access-error" : undefined;
  return (
    <form className="flex flex-col gap-4" onSubmit={(e) => void save(e)} noValidate>
      {refusal ? <RefusalSummary refusal={refusal} /> : null}
      {conflict?.step === "stale" ? <Stale onLoad={() => void load()} busy={busy} /> : null}
      {conflict?.step === "status-only" ? (
        <p role="status" className="text-sm">
          {STATUS_ONLY_LINE}
        </p>
      ) : null}
      {conflict?.step === "read-only" ? (
        <p role="alert" className="text-sm">
          {GONE_READ_ONLY_LINE}
        </p>
      ) : null}
      {conflict?.step === "merged" ? (
        <Conflicts
          key={base.etag}
          // the two sides in words: an absent audience is not "nothing"
          merged={{
            ...conflict,
            mine: { ...conflict.mine, audience: reachWords(conflict.mine.audience) },
            theirs: { ...conflict.theirs, audience: reachWords(conflict.theirs.audience) },
          }}
          fields={[{ key: "audience", label: "Who may use it", type: "text" }]}
          onChoose={(_, side) => take(side)}
        />
      ) : null}
      <fieldset className="flex flex-col gap-1 text-sm" aria-describedby={described}>
        <legend className="font-medium">Who may use it</legend>
        {MODES.map(([mode, label]) => (
          <label key={mode} className="flex items-center gap-1.5">
            <input
              type="radio"
              name="access-mode"
              checked={choice.mode === mode}
              onChange={() => choose({ ...choice, mode })}
            />
            {label}
          </label>
        ))}
      </fieldset>
      {choice.mode === "roles" ? (
        <div className="flex flex-col gap-1.5">
          <label htmlFor="access-roles" className="text-sm font-medium">
            Roles
          </label>
          <textarea
            id="access-roles"
            className="min-h-24 w-full rounded-md border border-input bg-transparent px-2.5 py-1.5 font-mono text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 aria-invalid:border-destructive dark:bg-input/30"
            spellCheck={false}
            aria-describedby={described ?? "access-hint"}
            aria-invalid={described ? true : undefined}
            value={choice.text}
            onChange={(event) => choose({ ...choice, text: event.target.value })}
          />
          <p id="access-hint" className="text-xs break-words text-muted-foreground">
            One role on each line, as the sign-in issuer names it. By convention agent.use:{name}.
          </p>
          {audience === undefined ? <p className="text-sm">{NO_ROLE_LINE}</p> : null}
        </div>
      ) : null}
      {described ? (
        <ul id={described} className="text-sm text-destructive">
          {errors.map((message) => (
            <li key={message} className="break-words">
              {message}
            </li>
          ))}
        </ul>
      ) : null}
      <p id="access-more" aria-live="polite" className="text-sm font-medium break-words">
        {more}
      </p>
      {secret ? <p className="text-sm">{NEEDS_PICK_LINE}</p> : null}
      {saved ? (
        <p ref={done} tabIndex={-1} role="status" className="text-sm">
          Saved.
        </p>
      ) : null}
      <div className="flex flex-wrap items-center gap-3 border-t pt-3">
        <Button
          type="submit"
          disabled={busy || blocked || !dirty}
          aria-describedby={more ? "access-more" : undefined}
        >
          {busy ? "Saving" : "Save"}
        </Button>
        <p className="text-sm text-muted-foreground" aria-live="polite">
          {dirty ? "Unsaved changes" : "No changes"}
        </p>
        {undecided ? <p className="w-full text-sm">{CHOOSE_LINE}</p> : null}
      </div>
      {guard.dialog}
    </form>
  );
}

/** What was read, or why there is nothing to change. */
export function AccessEdit({ name }: { name: string }) {
  const { query, result } = useOne<Agent, PlatformError>({
    resource: "agents",
    id: name,
    errorNotification: false,
  });
  const edit = useCan({ resource: "agents", action: "edit" });
  // the version the editor starts from is the first one read: a later read never moves it
  const [first, setFirst] = useState<Agent>();
  useEffect(() => {
    if (result && !first && !query.isFetching) setFirst(result);
  }, [result, first, query.isFetching]);

  let body: React.ReactNode;
  if (query.isError && !first) {
    body = <PlatformProblem error={query.error} retry={() => void query.refetch()} />;
  } else if (!first || edit.isPending) {
    body = <LoadingStatus>Loading</LoadingStatus>;
  } else {
    const why = fixed(first);
    const form = formOf(first);
    if (why !== null || !form) body = <InlineStatus>{why}</InlineStatus>;
    else if (!edit.data?.can) body = <NoAccess permission="platform:agents.write" />;
    else body = <Editor name={name} loaded={{ form, etag: first.etag, seen: first }} />;
  }
  return (
    <div className="flex flex-col gap-4">
      <Button asChild variant="ghost" size="sm" className="-ms-2 self-start">
        <Link href="/admin/access" prefetch={false}>
          <ArrowLeftIcon aria-hidden="true" />
          Access
        </Link>
      </Button>
      {body}
    </div>
  );
}
