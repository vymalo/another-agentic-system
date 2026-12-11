"use client";

import { PlusIcon, Trash2Icon } from "lucide-react";
import { type FormEvent, useEffect, useId, useRef, useState } from "react";
import { InlineStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import type { TeamsLimits } from "@/features/chat/hooks/use-ui-config";
import { slugName } from "@/features/prompts/lib/library";
import type { ApiAgent, ApiTeamInput } from "@/lib/api/types";
import {
  type Approval,
  blankMember,
  buildInput,
  byteLength,
  type Failure,
  freeName,
  type History,
  type MemberFields,
  type MemberPart,
  type TeamFields,
  withoutMember,
} from "../lib/editor";

export type FormOutcome = { ok: true } | { ok: false; failure: Failure };

type Props = {
  /** The heading: "New team", "Edit “Review crew”". */
  heading: string;
  mode: "create" | "edit";
  initial: TeamFields;
  limits: TeamsLimits;
  /** The agents the person may use, for the members' choice; empty while they load or when they could not be read. */
  agents: readonly ApiAgent[];
  agentsNote: string | null;
  onSubmit: (input: ApiTeamInput, fields: TeamFields) => Promise<FormOutcome>;
  onCancel: () => void;
  /** Edit only: reads the preset again and starts the form from it. Answers why it could not, else null. */
  onLoadCurrent?: () => Promise<string | null>;
};

const joined = (...ids: (string | false | null | undefined)[]): string | undefined => {
  const out = ids.filter(Boolean).join(" ");
  return out === "" ? undefined : out;
};

const TEXTAREA =
  "w-full rounded-md border border-input bg-transparent px-2.5 py-2 text-base shadow-xs transition-[color,box-shadow] outline-none selection:bg-primary selection:text-primary-foreground placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 aria-invalid:border-destructive aria-invalid:ring-3 aria-invalid:ring-destructive/20 md:text-sm dark:bg-input/30 dark:aria-invalid:border-destructive/50 dark:aria-invalid:ring-destructive/40";

const HISTORY_WORDS: Record<History, string> = {
  "agent-keeps": "The agent keeps its own history",
  "orchestrator-sends": "The app sends what it missed each turn",
};

/**
 * The form of a team preset (create and edit): title, name, members, lead, charter, how hand-offs are approved, the pause
 * rules, the cap and the history budget. **The server judges every value**: the form bounds only what it must to send
 * a number, shows what the server answered where it says (`at`), with the words under the field, `aria-invalid` and
 * `aria-describedby` on it and the focus on it. A stale edit keeps everything typed and offers the current version; it is never sent
 * again with a newer revision, so it can never overwrite.
 */
export function TeamForm({
  heading,
  mode,
  initial,
  limits,
  agents,
  agentsNote,
  onSubmit,
  onCancel,
  onLoadCurrent,
}: Props) {
  const id = useId();
  const headingRef = useRef<HTMLHeadingElement>(null);
  const [fields, setFields] = useState<TeamFields>(initial);
  const [nameTouched, setNameTouched] = useState(mode !== "create" || initial.name !== "");
  const [pending, setPending] = useState(false);
  const [loading, setLoading] = useState(false);
  const [failure, setFailure] = useState<Failure | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [focusNew, setFocusNew] = useState<string | null>(null);

  const patch = (change: Partial<TeamFields>) => setFields((f) => ({ ...f, ...change }));
  const setMember = (key: string, change: Partial<MemberFields>) =>
    setFields((f) => ({
      ...f,
      members: f.members.map((m) => (m.key === key ? { ...m, ...change } : m)),
    }));

  useEffect(() => {
    headingRef.current?.focus();
  }, []);

  // a new member puts the focus on its own first control
  useEffect(() => {
    if (focusNew) document.getElementById(`${id}-${focusNew}-agentId`)?.focus();
  }, [focusNew, id]);

  // a refusal moves the focus to what it is about (a new refusal about the same field moves it again)
  // biome-ignore lint/correctness/useExhaustiveDependencies: `failure` is a new object for every refusal
  useEffect(() => {
    if (!failure) return;
    const t = failure.target;
    if (t.field === "member") {
      const m = fields.members[t.index];
      if (!m) return;
      document.getElementById(`${id}-${m.key}-${t.part ?? "name"}`)?.focus();
    } else if (t.field === "form") {
      document.getElementById(`${id}-form-error`)?.focus();
    } else {
      document.getElementById(`${id}-${t.field}`)?.focus();
    }
  }, [failure]);

  const own = (name: string) => (failure && failure.target.field === name ? failure.message : null);
  const ownMember = (key: string, part: MemberPart): string | null => {
    if (failure?.target.field !== "member") return null;
    const m = fields.members[failure.target.index];
    if (!m || m.key !== key) return null;
    // a problem about the member as a whole is shown on its name
    return (failure.target.part ?? "name") === part ? failure.message : null;
  };
  const errorId = (name: string) => `${id}-${name}-error`;
  const bytes = byteLength(fields.charter);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (pending || loading) return;
    setFailure(null);
    const built = buildInput(fields);
    if (!built.ok) {
      setFailure(built.failure);
      return;
    }
    setPending(true);
    const outcome = await onSubmit(built.input, fields);
    setPending(false);
    if (!outcome.ok) setFailure(outcome.failure);
  }

  async function loadCurrent() {
    if (!onLoadCurrent) return;
    setLoading(true);
    setLoadError(null);
    const error = await onLoadCurrent();
    setLoading(false);
    if (error) setLoadError(error);
  }

  function addMember() {
    const added = blankMember();
    setFields((f) => ({ ...f, members: [...f.members, added] }));
    setFocusNew(added.key);
  }

  function chooseAgent(m: MemberFields, agentId: string) {
    const others = fields.members.filter((x) => x.key !== m.key).map((x) => x.name.trim());
    const follows = !m.nameTouched && agentId !== "";
    setMember(m.key, {
      agentId,
      // a release belongs to an agent
      release: agentId === m.agentId ? m.release : "",
      ...(follows ? { name: freeName(slugName(agentId) || "member", others) } : {}),
    });
  }

  const form = failure && failure.target.field === "form" ? failure : null;
  const atMax = fields.members.length >= limits.maxMembers;
  const atMin = fields.members.length <= limits.minMembers;
  const known = new Set(agents.map((a) => a.id));
  const label = (m: MemberFields, i: number) => m.name.trim() || `Member ${i + 1}`;

  return (
    <form
      onSubmit={submit}
      noValidate
      data-slot="team-form"
      data-mode={mode}
      aria-labelledby={`${id}-heading`}
      className="flex flex-col gap-5"
    >
      <h2
        id={`${id}-heading`}
        ref={headingRef}
        tabIndex={-1}
        className="text-lg leading-tight font-medium outline-none"
      >
        {heading}
      </h2>

      {form ? (
        <div className="flex flex-col gap-2">
          <div id={`${id}-form-error`} tabIndex={-1} className="outline-none">
            <InlineStatus tone={form.stale ? "warning" : "error"} role="alert">
              {form.message}
            </InlineStatus>
          </div>
          {form.stale && onLoadCurrent ? (
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="self-start"
              disabled={loading}
              onClick={loadCurrent}
            >
              {loading ? "Loading…" : "Load the current version"}
            </Button>
          ) : null}
          {loadError ? (
            <InlineStatus tone="error" role="alert">
              {loadError}
            </InlineStatus>
          ) : null}
        </div>
      ) : null}

      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`${id}-title`}>Title</Label>
        <Input
          id={`${id}-title`}
          value={fields.title}
          autoComplete="off"
          aria-invalid={own("title") ? true : undefined}
          aria-describedby={joined(own("title") && errorId("title"))}
          onChange={(e) => {
            patch({
              title: e.target.value,
              ...(nameTouched ? {} : { name: slugName(e.target.value) }),
            });
          }}
        />
        <Words id={errorId("title")} text={own("title")} />
      </div>

      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`${id}-name`}>Name</Label>
        <Input
          id={`${id}-name`}
          value={fields.name}
          autoComplete="off"
          autoCapitalize="none"
          spellCheck={false}
          className="font-mono"
          aria-invalid={own("name") ? true : undefined}
          aria-describedby={joined(`${id}-name-help`, own("name") && errorId("name"))}
          onChange={(e) => {
            patch({ name: e.target.value });
            setNameTouched(true);
          }}
        />
        <p id={`${id}-name-help`} className="text-xs text-muted-foreground">
          Lowercase letters, digits and hyphens. It is unique among your teams.
        </p>
        <Words id={errorId("name")} text={own("name")} />
      </div>

      <section aria-labelledby={`${id}-members`} className="flex flex-col gap-3">
        <h3 id={`${id}-members`} tabIndex={-1} className="text-sm font-medium outline-none">
          Members{" "}
          <span className="font-normal text-muted-foreground">
            ({fields.members.length} of {limits.maxMembers})
          </span>
        </h3>
        <p className="text-sm text-muted-foreground">
          Each member is an agent you may use. Two members may be the same agent, with different
          roles. A team has {limits.minMembers} to {limits.maxMembers} members.
        </p>
        {agentsNote ? (
          <InlineStatus tone="warning" role="status">
            {agentsNote}
          </InlineStatus>
        ) : null}
        <Words id={errorId("members")} text={own("members")} />
        <ol aria-label="Members" className="flex flex-col gap-3">
          {fields.members.map((m, i) => {
            const base = `${id}-${m.key}`;
            const nameError = ownMember(m.key, "name");
            const agentError = ownMember(m.key, "agentId");
            const releaseError = ownMember(m.key, "release");
            const roleError = ownMember(m.key, "role");
            return (
              <li
                key={m.key}
                data-slot="team-member"
                aria-label={`Member ${i + 1}`}
                className="flex flex-col gap-3 rounded-xl border bg-card px-4 py-4 text-card-foreground"
              >
                <div className="flex items-center justify-between gap-2">
                  <h4 className="text-sm font-medium">Member {i + 1}</h4>
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    className="text-destructive hover:text-destructive"
                    disabled={atMin || pending}
                    aria-label={`Remove member ${i + 1}`}
                    onClick={() => setFields((f) => withoutMember(f, m.key))}
                  >
                    <Trash2Icon aria-hidden="true" />
                    Remove
                  </Button>
                </div>
                <div className="flex flex-col gap-1.5">
                  <Label htmlFor={`${base}-agentId`}>Agent</Label>
                  <NativeSelect
                    id={`${base}-agentId`}
                    className="w-full"
                    value={m.agentId}
                    aria-invalid={agentError ? true : undefined}
                    aria-describedby={joined(agentError && errorId(`${m.key}-agentId`))}
                    onChange={(e) => chooseAgent(m, e.target.value)}
                  >
                    <NativeSelectOption value="">Choose an agent</NativeSelectOption>
                    {m.agentId !== "" && !known.has(m.agentId) ? (
                      <NativeSelectOption value={m.agentId}>{m.agentId}</NativeSelectOption>
                    ) : null}
                    {agents.map((a) => (
                      <NativeSelectOption key={a.id} value={a.id}>
                        {a.name}
                      </NativeSelectOption>
                    ))}
                  </NativeSelect>
                  <Words id={errorId(`${m.key}-agentId`)} text={agentError} />
                </div>
                <div className="flex flex-col gap-1.5">
                  <Label htmlFor={`${base}-name`}>Name in the team</Label>
                  <Input
                    id={`${base}-name`}
                    value={m.name}
                    autoComplete="off"
                    autoCapitalize="none"
                    spellCheck={false}
                    className="font-mono"
                    aria-invalid={nameError ? true : undefined}
                    aria-describedby={joined(nameError && errorId(`${m.key}-name`))}
                    onChange={(e) => setMember(m.key, { name: e.target.value, nameTouched: true })}
                  />
                  <Words id={errorId(`${m.key}-name`)} text={nameError} />
                </div>
                <div className="flex flex-col gap-1.5">
                  <Label htmlFor={`${base}-role`}>Role (optional)</Label>
                  <textarea
                    id={`${base}-role`}
                    value={m.role}
                    rows={2}
                    spellCheck
                    data-slot="textarea"
                    aria-invalid={roleError ? true : undefined}
                    aria-describedby={joined(roleError && errorId(`${m.key}-role`))}
                    className={TEXTAREA}
                    onChange={(e) => setMember(m.key, { role: e.target.value })}
                  />
                  <Words id={errorId(`${m.key}-role`)} text={roleError} />
                </div>
                <div className="grid gap-3 sm:grid-cols-2">
                  <div className="flex flex-col gap-1.5">
                    <Label htmlFor={`${base}-release`}>Release (optional)</Label>
                    <Input
                      id={`${base}-release`}
                      value={m.release}
                      autoComplete="off"
                      autoCapitalize="none"
                      spellCheck={false}
                      aria-invalid={releaseError ? true : undefined}
                      aria-describedby={joined(releaseError && errorId(`${m.key}-release`))}
                      onChange={(e) => setMember(m.key, { release: e.target.value })}
                    />
                    <Words id={errorId(`${m.key}-release`)} text={releaseError} />
                  </div>
                  <div className="flex flex-col gap-1.5">
                    <Label htmlFor={`${base}-history`}>History</Label>
                    <NativeSelect
                      id={`${base}-history`}
                      className="w-full"
                      value={m.history}
                      onChange={(e) => setMember(m.key, { history: e.target.value as History })}
                    >
                      {(Object.keys(HISTORY_WORDS) as History[]).map((h) => (
                        <NativeSelectOption key={h} value={h}>
                          {HISTORY_WORDS[h]}
                        </NativeSelectOption>
                      ))}
                    </NativeSelect>
                  </div>
                </div>
              </li>
            );
          })}
        </ol>
        {atMax ? (
          <p className="text-sm text-muted-foreground">
            A team has at most {limits.maxMembers} members.
          </p>
        ) : (
          <Button type="button" variant="outline" className="self-start" onClick={addMember}>
            <PlusIcon aria-hidden="true" />
            Add a member
          </Button>
        )}
      </section>

      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`${id}-lead`}>Lead</Label>
        <NativeSelect
          id={`${id}-lead`}
          className="w-full sm:w-72"
          value={fields.lead}
          aria-invalid={own("lead") ? true : undefined}
          aria-describedby={joined(`${id}-lead-help`, own("lead") && errorId("lead"))}
          onChange={(e) => patch({ lead: e.target.value })}
        >
          {fields.members.map((m, i) => (
            <NativeSelectOption key={m.key} value={m.key}>
              {label(m, i)}
            </NativeSelectOption>
          ))}
        </NativeSelect>
        <p id={`${id}-lead-help`} className="text-xs text-muted-foreground">
          A message that names nobody goes to the lead.
        </p>
        <Words id={errorId("lead")} text={own("lead")} />
      </div>

      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`${id}-charter`}>Charter (optional)</Label>
        <textarea
          id={`${id}-charter`}
          value={fields.charter}
          rows={5}
          spellCheck
          data-slot="textarea"
          aria-invalid={own("charter") ? true : undefined}
          aria-describedby={joined(
            `${id}-charter-help`,
            `${id}-charter-count`,
            own("charter") && errorId("charter"),
          )}
          className={`min-h-24 ${TEXTAREA}`}
          onChange={(e) => patch({ charter: e.target.value })}
        />
        <p id={`${id}-charter-help`} className="text-xs text-muted-foreground">
          What the team is for and how it works together. Every member reads it.
        </p>
        <p
          id={`${id}-charter-count`}
          className={`text-xs tabular-nums ${bytes > limits.maxCharterBytes ? "text-destructive" : "text-muted-foreground"}`}
        >
          {bytes.toLocaleString("en-US")} of {limits.maxCharterBytes.toLocaleString("en-US")} bytes
        </p>
        <Words id={errorId("charter")} text={own("charter")} />
      </div>

      <fieldset
        id={`${id}-handoffApproval`}
        tabIndex={-1}
        aria-describedby={joined(own("handoffApproval") && errorId("handoffApproval"))}
        className="flex flex-col gap-2 outline-none"
      >
        <legend className="mb-1 text-sm font-medium">When a member hands work to another</legend>
        {(
          [
            ["ask", "Ask me first"],
            ["auto", "Go on without asking"],
            ["after", "Ask me, then go on after a wait"],
          ] as [Approval, string][]
        ).map(([value, words]) => (
          <div key={value} className="flex items-center gap-2">
            <input
              id={`${id}-approval-${value}`}
              type="radio"
              name={`${id}-approval`}
              className="size-4 accent-brand"
              checked={fields.approval === value}
              onChange={() => patch({ approval: value })}
            />
            <Label htmlFor={`${id}-approval-${value}`} className="font-normal">
              {words}
            </Label>
          </div>
        ))}
        {fields.approval === "after" ? (
          <div className="ms-6 flex flex-col gap-1.5">
            <Label htmlFor={`${id}-seconds`}>Seconds to wait (5 to 600)</Label>
            <Input
              id={`${id}-seconds`}
              inputMode="numeric"
              value={fields.afterSeconds}
              className="w-28"
              aria-invalid={own("handoffApproval") ? true : undefined}
              onChange={(e) => patch({ afterSeconds: e.target.value })}
            />
          </div>
        ) : null}
        <Words id={errorId("handoffApproval")} text={own("handoffApproval")} />
      </fieldset>

      <fieldset
        id={`${id}-checkpoints`}
        tabIndex={-1}
        aria-describedby={joined(own("checkpoints") && errorId("checkpoints"))}
        className="flex flex-col gap-2 outline-none"
      >
        <legend className="mb-1 text-sm font-medium">Pause for me</legend>
        {fields.members.map((m, i) => (
          <div key={m.key} className="flex items-center gap-2">
            <input
              id={`${id}-pause-${m.key}`}
              type="checkbox"
              className="size-4 accent-brand"
              checked={fields.pauseAfter.includes(m.key)}
              onChange={(e) =>
                patch({
                  pauseAfter: e.target.checked
                    ? [...fields.pauseAfter, m.key]
                    : fields.pauseAfter.filter((k) => k !== m.key),
                })
              }
            />
            <Label htmlFor={`${id}-pause-${m.key}`} className="font-normal">
              After {label(m, i)} finishes
            </Label>
          </div>
        ))}
        <div className="flex items-center gap-2">
          <input
            id={`${id}-pause-pr`}
            type="checkbox"
            className="size-4 accent-brand"
            checked={fields.pauseBeforePullRequest}
            onChange={(e) => patch({ pauseBeforePullRequest: e.target.checked })}
          />
          <Label htmlFor={`${id}-pause-pr`} className="font-normal">
            Before a pull request is opened
          </Label>
        </div>
        <Words id={errorId("checkpoints")} text={own("checkpoints")} />
      </fieldset>

      <div className="grid gap-5 sm:grid-cols-2">
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${id}-maxHandoffs`}>Most hand-offs for one message</Label>
          <Input
            id={`${id}-maxHandoffs`}
            inputMode="numeric"
            value={fields.maxHandoffs}
            className="w-28"
            aria-invalid={own("maxHandoffs") ? true : undefined}
            aria-describedby={joined(
              `${id}-maxHandoffs-help`,
              own("maxHandoffs") && errorId("maxHandoffs"),
            )}
            onChange={(e) => patch({ maxHandoffs: e.target.value })}
          />
          <p id={`${id}-maxHandoffs-help`} className="text-xs text-muted-foreground">
            {limits.minMaxHandoffs} to {limits.maxMaxHandoffs}. A hand-off to several members counts
            each of them.
          </p>
          <Words id={errorId("maxHandoffs")} text={own("maxHandoffs")} />
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor={`${id}-pushTokens`}>History budget for each turn, in tokens</Label>
          <Input
            id={`${id}-pushTokens`}
            inputMode="numeric"
            value={fields.pushTokens}
            className="w-28"
            aria-invalid={own("pushTokens") ? true : undefined}
            aria-describedby={joined(
              `${id}-pushTokens-help`,
              own("pushTokens") && errorId("pushTokens"),
            )}
            onChange={(e) => patch({ pushTokens: e.target.value })}
          />
          <p id={`${id}-pushTokens-help`} className="text-xs text-muted-foreground">
            {limits.minPushTokens.toLocaleString("en-US")} to{" "}
            {limits.maxPushTokens.toLocaleString("en-US")}. What a member reads of what it missed.
          </p>
          <Words id={errorId("pushTokens")} text={own("pushTokens")} />
        </div>
      </div>

      <div className="flex items-center gap-2">
        <input
          id={`${id}-summary`}
          type="checkbox"
          className="size-4 accent-brand"
          checked={fields.summary}
          onChange={(e) => patch({ summary: e.target.checked })}
        />
        <Label htmlFor={`${id}-summary`} className="font-normal">
          Add a summary of the older history for members that need one
        </Label>
      </div>

      <div className="flex flex-wrap items-center gap-2">
        <Button type="submit" disabled={pending || loading}>
          {pending ? "Saving…" : mode === "edit" ? "Save changes" : "Save team"}
        </Button>
        <Button type="button" variant="ghost" onClick={onCancel} disabled={pending}>
          Cancel
        </Button>
      </div>
    </form>
  );
}

/** What the server said about one field, under it; nothing when there is nothing to say. */
function Words({ id, text }: { id: string; text: string | null }) {
  return text ? (
    <p id={id} role="alert" className="text-sm text-destructive">
      {text}
    </p>
  ) : null;
}
