"use client";

import { type FormEvent, useEffect, useId, useLayoutEffect, useState } from "react";
import { InlineStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import type { ApiAgent, ApiCreateSchedule } from "@/lib/api/types";
import {
  buildCreate,
  EMPTY_FIELDS,
  type Field,
  type FieldError,
  type ScheduleFields,
  validate,
} from "../lib/schedules";

/** What the page says of a save: it worked, or why not, with the field the words are about when there is one. */
export type FormOutcome = { ok: true } | { ok: false; message: string; field?: Field };

type Props = {
  agents: readonly ApiAgent[];
  /** The agent the list is filtered to: the form starts on it. */
  agent?: string;
  /** Sends the request. Resolves with what came of it. */
  onSubmit: (body: ApiCreateSchedule) => Promise<FormOutcome>;
  onCancel?: () => void;
};

const TEXTAREA =
  "min-h-24 w-full rounded-md border border-input bg-transparent px-2.5 py-2 text-base shadow-xs transition-[color,box-shadow] outline-none selection:bg-primary selection:text-primary-foreground placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 aria-invalid:border-destructive aria-invalid:ring-3 aria-invalid:ring-destructive/20 md:text-sm dark:bg-input/30 dark:aria-invalid:border-destructive/50 dark:aria-invalid:ring-destructive/40";

/**
 * The form of a schedule (docs/api/schedules-v1.md): the agent, the prompt, and either a repeating timetable (a cron
 * expression and a zone) or one instant. A refusal about a field (the orchestrator's 422 names it: `agent`, `prompt`,
 * `timetable.cron`, `timetable.zone`, `timetable.at`) is written under that field, tied to it with `aria-invalid` and
 * `aria-describedby`, and the focus goes there. What the form can see by itself (an empty prompt, a time already
 * past) it says the same way without a round trip; the server still judges everything.
 */
export function ScheduleForm({ agents, agent, onSubmit, onCancel }: Props) {
  const id = useId();
  const [fields, setFields] = useState<ScheduleFields>({
    ...EMPTY_FIELDS,
    agent: agent ?? agents[0]?.id ?? "",
  });
  const [pending, setPending] = useState(false);
  const [problem, setProblem] = useState<{ message: string; field?: Field } | null>(null);
  const set = <K extends keyof ScheduleFields>(key: K, value: ScheduleFields[K]) =>
    setFields((f) => ({ ...f, [key]: value }));

  // the agent is chosen from the list once it is read; until then the field is empty
  useEffect(() => {
    if (fields.agent === "" && agents[0])
      setFields((f) => ({ ...f, agent: agent ?? agents[0]?.id ?? "" }));
  }, [agents, agent, fields.agent]);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (pending) return;
    const seen: FieldError | null = validate(fields);
    if (seen) {
      setProblem(seen);
      return;
    }
    setProblem(null);
    setPending(true);
    const outcome = await onSubmit(buildCreate(fields));
    setPending(false);
    if (outcome.ok) setFields({ ...EMPTY_FIELDS, agent: fields.agent, kind: fields.kind });
    else
      setProblem({ message: outcome.message, ...(outcome.field ? { field: outcome.field } : {}) });
  }

  const bad = problem?.field;
  // A layout effect, so the focus moves in the commit that shows the refusal: a passive effect runs later, and anything
  // that reacts to the new text (a screen reader, a test waiting for the alert) can see the old focus for a moment.
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new refusal about the same field moves the focus again
  useLayoutEffect(() => {
    if (bad) document.getElementById(`${id}-${bad}`)?.focus();
  }, [bad, id, problem]);
  const errorId = (field: Field) => `${id}-${field}-error`;
  const describe = (field: Field, help?: string) =>
    [help, bad === field ? errorId(field) : undefined].filter(Boolean).join(" ") || undefined;
  const invalid = (field: Field) => (bad === field ? true : undefined);
  const fieldError = (field: Field) =>
    bad === field && problem ? (
      <p
        id={errorId(field)}
        role="alert"
        data-slot="field-error"
        className="text-sm text-destructive"
      >
        {problem.message}
      </p>
    ) : null;

  return (
    <form onSubmit={submit} noValidate data-slot="schedule-form" className="flex flex-col gap-4">
      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`${id}-agent`}>Agent</Label>
        <NativeSelect
          id={`${id}-agent`}
          value={fields.agent}
          aria-invalid={invalid("agent")}
          aria-describedby={describe("agent")}
          className="w-full sm:w-64"
          onChange={(e) => set("agent", e.target.value)}
        >
          {agents.length === 0 ? <NativeSelectOption value="">No agents</NativeSelectOption> : null}
          {agents.map((a) => (
            <NativeSelectOption key={a.id} value={a.id}>
              {a.name}
            </NativeSelectOption>
          ))}
        </NativeSelect>
        {fieldError("agent")}
      </div>
      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`${id}-prompt`}>Prompt</Label>
        <textarea
          id={`${id}-prompt`}
          value={fields.prompt}
          rows={4}
          data-slot="textarea"
          aria-invalid={invalid("prompt")}
          aria-describedby={describe("prompt", `${id}-prompt-help`)}
          className={TEXTAREA}
          onChange={(e) => set("prompt", e.target.value)}
        />
        <p id={`${id}-prompt-help`} className="text-xs text-muted-foreground">
          Sent to the agent as your message, each time the schedule fires.
        </p>
        {fieldError("prompt")}
      </div>
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-sm font-medium">When</legend>
        <div className="flex flex-wrap gap-x-5 gap-y-1">
          {(
            [
              ["cron", "Repeats"],
              ["at", "Once"],
            ] as const
          ).map(([kind, label]) => (
            <label key={kind} className="flex items-center gap-2 text-sm">
              <input
                type="radio"
                name={`${id}-kind`}
                value={kind}
                checked={fields.kind === kind}
                onChange={() => {
                  set("kind", kind);
                  setProblem((p) =>
                    p?.field === "cron" || p?.field === "zone" || p?.field === "at" ? null : p,
                  );
                }}
                className="size-4 accent-[var(--brand)]"
              />
              {label}
            </label>
          ))}
        </div>
        {fields.kind === "cron" ? (
          <div className="flex flex-col gap-4 sm:flex-row">
            <div className="flex flex-1 flex-col gap-1.5">
              <Label htmlFor={`${id}-cron`}>Cron expression</Label>
              <Input
                id={`${id}-cron`}
                value={fields.cron}
                placeholder="0 9 * * mon"
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                className="font-mono"
                aria-invalid={invalid("cron")}
                aria-describedby={describe("cron", `${id}-cron-help`)}
                onChange={(e) => set("cron", e.target.value)}
              />
              <p id={`${id}-cron-help`} className="text-xs text-muted-foreground">
                Minute, hour, day of month, month, day of week. “0 9 * * mon” is Mondays at 09:00.
              </p>
              {fieldError("cron")}
            </div>
            <div className="flex flex-col gap-1.5 sm:w-56">
              <Label htmlFor={`${id}-zone`}>Time zone</Label>
              <Input
                id={`${id}-zone`}
                value={fields.zone}
                placeholder="UTC"
                autoComplete="off"
                autoCapitalize="none"
                spellCheck={false}
                aria-invalid={invalid("zone")}
                aria-describedby={describe("zone", `${id}-zone-help`)}
                onChange={(e) => set("zone", e.target.value)}
              />
              <p id={`${id}-zone-help`} className="text-xs text-muted-foreground">
                UTC, or a zone such as Europe/Paris.
              </p>
              {fieldError("zone")}
            </div>
          </div>
        ) : (
          <div className="flex flex-col gap-1.5">
            <Label htmlFor={`${id}-at`}>Date and time</Label>
            <Input
              id={`${id}-at`}
              type="datetime-local"
              value={fields.at}
              className="w-full sm:w-64"
              aria-invalid={invalid("at")}
              aria-describedby={describe("at", `${id}-at-help`)}
              onChange={(e) => set("at", e.target.value)}
            />
            <p id={`${id}-at-help`} className="text-xs text-muted-foreground">
              In your own time. It fires once, then stays listed until you delete it.
            </p>
            {fieldError("at")}
          </div>
        )}
      </fieldset>
      {problem && !problem.field ? (
        <InlineStatus tone="error" role="alert">
          {problem.message}
        </InlineStatus>
      ) : null}
      <div className="flex flex-wrap items-center gap-2">
        <Button type="submit" disabled={pending}>
          {pending ? "Saving…" : "Add schedule"}
        </Button>
        {onCancel ? (
          <Button type="button" variant="ghost" onClick={onCancel} disabled={pending}>
            Cancel
          </Button>
        ) : null}
      </div>
    </form>
  );
}
