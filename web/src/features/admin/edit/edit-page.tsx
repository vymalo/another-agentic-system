"use client";

import { useCan, useCreate, useUpdate } from "@refinedev/core";
import Link from "next/link";
import { type FormEvent, type ReactNode, useState } from "react";
import { Button } from "@/components/ui/button";
import { PlatformError } from "@/lib/platform/client";
import { isObjectName } from "../lib/data-provider";
import type { EditField, Form } from "../lib/kinds";
import { FieldRow } from "./fields";
import { merge, type Refusal, refusalOf, same, toSend, withMember } from "./form";
import { useLeaveGuard } from "./leave-guard";
import {
  CHOOSE_LINE,
  Conflicts,
  GONE_READ_ONLY_LINE,
  type Loaded,
  RefusalSummary,
  type Side,
  STATUS_ONLY_LINE,
  Stale,
} from "./notices";

/** What is being edited. `etag` null: the object is not there yet. */
export type Version = { form: Form; etag: string | null };

type After412 =
  | { step: "stale" }
  | { step: "status-only" }
  | ({ step: "merged" } & Loaded)
  | { step: "read-only" };

const NAME_FIELD: EditField = {
  key: "name",
  label: "Name",
  type: "text",
  required: true,
  hint: "Fixed once it is created.",
};

export const UNDRAWN_LINE = "Saved as they are, and not shown here:";

export const BAD_NAME_LINE = "Use lower-case letters, digits and `-`.";

/** What an edit screen is of: the boxes, what they stand for in the API's form, and where it goes. */
export type EditTarget = {
  /** Refine's resource. */
  resource: string;
  one: string;
  /** Absent for a new object, which names itself. */
  name?: string;
  fields: (draft: Form, base?: Form) => readonly EditField[];
  /** What no box draws, by name. */
  undrawn: (fields: readonly EditField[], form: Form) => string[];
  /** The draft as the API's form. */
  send: (draft: Form) => Form;
  /** What is there now, past every cache, as a draft; `null`: it cannot be changed here any more. */
  reread: () => Promise<{ form: Form; etag: string } | null>;
  back: string;
  view: (name: string) => string;
  intro?: ReactNode;
  /** What to say before this draft is saved, when it lets more people in. */
  more?: (base: Form, draft: Form) => string | null;
  /** Why the API would refuse this draft as it is, said before a save. */
  refuses?: (draft: Form) => string | null;
  /** Why this draft cannot be saved by this person, said above the button. */
  blocked?: (draft: Form) => string | undefined;
  /** What is drawn under one field, and after all of them: they may change which members the draft has. */
  extra?: (field: EditField, draft: Form, change: (next: Form) => void) => ReactNode;
  after?: (draft: Form, change: (next: Form) => void) => ReactNode;
  /** A refusal's field as the draft names it, from what was sent. */
  place?: (field: string, sent: Form) => string;
};

/**
 * The edit screen of one object, or of a new one: the whole loaded form is kept and sent back, the drawn fields
 * being the only ones that change. A save is conditional on the version that was read, and nothing here saves
 * twice by itself.
 */
export function EditPage({ target, version }: { target: EditTarget; version: Version }) {
  const { name } = target;
  const creating = version.etag === null;
  const [base, setBase] = useState(version);
  const [draft, setDraft] = useState(version.form);
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const [conflict, setConflict] = useState<After412 | null>(null);
  const [busy, setBusy] = useState(false);
  const mayPick = useCan({ resource: "secret-keys", action: "list" }).data?.can === true;
  const { mutateAsync: update } = useUpdate();
  const { mutateAsync: create } = useCreate();
  const dirty = !same(base.form, draft);
  const guard = useLeaveGuard(dirty);
  const own = target.fields(draft, base.form);
  const fields = creating ? [NAME_FIELD, ...own] : own;
  const keys = fields.map((f) => f.key);
  // what is sent is compared: a line still being typed is no role
  const more = target.more?.(base.form, toSend(fields, base.form, draft)) ?? null;
  const refused = target.refuses?.(toSend(fields, base.form, draft)) ?? null;
  // members this page draws no control for: sent back as read, and named so the person knows of them
  const undrawn = target.undrawn(fields, base.form);
  const undecided =
    conflict?.step === "merged" && conflict.conflicts.some((k) => !conflict.choices[k]);
  const blocked = undecided || conflict?.step === "stale" || conflict?.step === "read-only";

  const cannot = target.blocked?.(draft);

  /** A choice, or typing in the field, which is keeping mine: both settle the conflict. */
  const settle = (key: string, side: Side, value: unknown) => {
    setDraft((d) => withMember(d, key, value));
    setConflict((c) =>
      c?.step === "merged" && c.conflicts.includes(key)
        ? {
            ...c,
            mine: side === "mine" ? withMember(c.mine, key, value) : c.mine,
            choices: { ...c.choices, [key]: side },
          }
        : c,
    );
  };

  const save = async (event: FormEvent) => {
    event.preventDefault();
    if (busy || blocked || refused || cannot) return;
    const typed = toSend(fields, base.form, draft);
    // a name that is no name never reaches a path of the API
    const made = String(typed.name ?? "");
    if (creating && !isObjectName(made)) {
      const nothing = { ...refusalOf(undefined, []), unsure: false, line: "" };
      setRefusal({ ...nothing, fields: { name: [BAD_NAME_LINE] } });
      return;
    }
    setBusy(true);
    setRefusal(null);
    const silent = { successNotification: false, errorNotification: false } as const;
    const values = target.send(typed);
    try {
      if (creating) {
        await create({ resource: target.resource, values, ...silent });
      } else {
        const meta = { etag: base.etag };
        await update({ resource: target.resource, id: name as string, values, meta, ...silent });
      }
      guard.leave(target.view(name ?? made));
    } catch (error) {
      if (error instanceof PlatformError && error.slug === "stale") {
        setConflict({ step: "stale" });
      } else {
        const { place } = target;
        if (place && error instanceof PlatformError) {
          const fieldErrors = error.fieldErrors.map((e) => ({
            ...e,
            field: place(e.field, values),
          }));
          const moved = new PlatformError(error.kind, error.status, error.message, {
            slug: error.slug,
            errors: fieldErrors,
          });
          setRefusal(refusalOf(moved, keys));
        } else setRefusal(refusalOf(error, keys));
      }
    } finally {
      setBusy(false);
    }
  };

  /** Reads the object again, past every cache, and puts the person's changes on what is there now. */
  const load = async () => {
    setBusy(true);
    setRefusal(null);
    try {
      const now = await target.reread();
      if (!now) {
        setConflict({ step: "read-only" });
        return;
      }
      if (same(now.form, base.form)) {
        setConflict({ step: "status-only" });
      } else {
        const merged = merge(base.form, draft, now.form);
        setDraft(merged.draft);
        setConflict({ step: "merged", mine: draft, theirs: now.form, choices: {}, ...merged });
      }
      setBase(now);
    } catch (error) {
      setRefusal(refusalOf(error, keys));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="flex flex-col gap-4" onSubmit={(e) => void save(e)} noValidate>
      <h2 className="text-lg font-medium break-all">
        {creating ? `New ${target.one}` : `Edit ${target.one} ${name}`}
      </h2>
      {refusal ? <RefusalSummary refusal={refusal} action={creating ? "create" : "save"} /> : null}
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
          merged={conflict}
          // a box that choosing theirs takes away still names what was mine
          fields={[...fields, ...target.fields(conflict.mine)]}
          onChoose={(key, side) => settle(key, side, conflict[side][key])}
        />
      ) : null}
      {target.intro ? <p className="text-sm">{target.intro}</p> : null}
      {fields.map((field) => (
        <FieldRow
          // a row holds what was typed the other way: that goes with the version it was typed on
          key={`${field.key}:${base.etag}`}
          field={field}
          form={draft}
          loaded={base.form}
          mayPick={mayPick}
          errors={refusal?.fields[field.key] ?? []}
          onChange={(value) => settle(field.key, "mine", value)}
          extra={target.extra?.(field, draft, setDraft)}
        />
      ))}
      {target.after?.(draft, setDraft)}
      <p aria-live="polite" className="text-sm font-medium break-words">
        {more}
      </p>
      {undrawn.length > 0 ? (
        <p className="text-sm break-words text-muted-foreground">
          {UNDRAWN_LINE} {undrawn.join(", ")}.
        </p>
      ) : null}
      <div className="flex flex-wrap items-center gap-3 border-t pt-3">
        <Button
          type="submit"
          disabled={busy || blocked || Boolean(cannot) || Boolean(refused)}
          aria-describedby={
            cannot
              ? "edit-blocked"
              : undecided
                ? "edit-choose"
                : refused
                  ? "edit-refused"
                  : undefined
          }
        >
          {busy ? "Saving" : "Save"}
        </Button>
        <Button asChild variant="outline">
          <Link href={target.back} prefetch={false}>
            Cancel
          </Link>
        </Button>
        <p className="text-sm text-muted-foreground" aria-live="polite">
          {dirty ? "Unsaved changes" : "No changes"}
        </p>
        {cannot ? (
          <p id="edit-blocked" className="w-full text-sm">
            {cannot}
          </p>
        ) : null}
        {refused ? (
          <p id="edit-refused" role="status" className="w-full text-sm">
            {refused}
          </p>
        ) : null}
        {undecided ? (
          <p id="edit-choose" className="w-full text-sm">
            {CHOOSE_LINE}
          </p>
        ) : null}
      </div>
      {guard.dialog}
    </form>
  );
}
