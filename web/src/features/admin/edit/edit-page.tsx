"use client";

import { useCan, useCreate, useUpdate } from "@refinedev/core";
import Link from "next/link";
import { type FormEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { PlatformError } from "@/lib/platform/client";
import type { SharedObject } from "@/lib/platform/types";
import { widening } from "../lib/audience";
import { isObjectName, platformDataProvider } from "../lib/data-provider";
import type { Form, SharedKind } from "../lib/kinds";
import { FieldRow } from "./fields";
import {
  merge,
  type Refusal,
  refusalOf,
  same,
  toSend,
  undrawn as undrawnIn,
  withMember,
} from "./form";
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

const NAME_FIELD = {
  key: "name",
  label: "Name",
  type: "text",
  required: true,
  hint: "Fixed once it is created.",
} as const;

export const UNDRAWN_LINE = "Saved as they are, and not shown here:";

export const BAD_NAME_LINE = "Use lower-case letters, digits and `-`.";

/**
 * The edit screen of one object, or of a new one: the whole loaded form is kept and sent back, the drawn fields
 * being the only ones that change. A save is conditional on the version that was read, and nothing here saves
 * twice by itself.
 */
export function EditPage({
  kind,
  name,
  version,
}: {
  kind: SharedKind;
  /** Absent for a new object, which names itself. */
  name?: string;
  version: Version;
}) {
  const creating = version.etag === null;
  const own = kind.edit?.fields ?? [];
  const fields = creating ? [NAME_FIELD, ...own] : own;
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
  const list = `/admin/${kind.slug}`;
  const viewOf = (object: string) => `${list}?name=${encodeURIComponent(object)}`;
  const back = name === undefined ? list : viewOf(name);
  const keys = fields.map((f) => f.key);
  // a policy says who may use every agent that names it
  const more = kind.slug === "policies" ? widening(base.form.audience, draft.audience) : null;
  // members this page draws no control for: sent back as read, and named so the person knows of them
  const undrawn = undrawnIn(fields, base.form);
  const undecided =
    conflict?.step === "merged" && conflict.conflicts.some((k) => !conflict.choices[k]);
  const blocked = undecided || conflict?.step === "stale" || conflict?.step === "read-only";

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
    if (busy || blocked) return;
    const values = toSend(fields, base.form, draft);
    // a name that is no name never reaches a path of the API
    const made = String(values.name ?? "");
    if (creating && !isObjectName(made)) {
      const nothing = { ...refusalOf(undefined, []), unsure: false, line: "" };
      setRefusal({ ...nothing, fields: { name: [BAD_NAME_LINE] } });
      return;
    }
    setBusy(true);
    setRefusal(null);
    const silent = { successNotification: false, errorNotification: false } as const;
    try {
      if (creating) {
        await create({ resource: kind.slug, values, ...silent });
      } else {
        const meta = { etag: base.etag };
        await update({ resource: kind.slug, id: name as string, values, meta, ...silent });
      }
      guard.leave(viewOf(name ?? made));
    } catch (error) {
      if (error instanceof PlatformError && error.slug === "stale") {
        setConflict({ step: "stale" });
      } else setRefusal(refusalOf(error, keys));
    } finally {
      setBusy(false);
    }
  };

  /** Reads the object again, past every cache, and puts the person's changes on what is there now. */
  const load = async () => {
    setBusy(true);
    setRefusal(null);
    try {
      const { data } = await platformDataProvider.getOne<SharedObject & { etag: string }>({
        resource: kind.slug,
        id: name as string,
      });
      const editable =
        data.managedBy === "dashboard" && !data.deleting && "form" in data.representation;
      if (!editable || !("form" in data.representation)) {
        setConflict({ step: "read-only" });
        return;
      }
      const theirs = data.representation.form;
      if (same(theirs, base.form)) {
        setConflict({ step: "status-only" });
      } else {
        const merged = merge(base.form, draft, theirs);
        setDraft(merged.draft);
        setConflict({ step: "merged", mine: draft, theirs, choices: {}, ...merged });
      }
      setBase({ form: theirs, etag: data.etag });
    } catch (error) {
      setRefusal(refusalOf(error, keys));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="flex flex-col gap-4" onSubmit={(e) => void save(e)} noValidate>
      <h2 className="text-lg font-medium break-all">
        {creating ? `New ${kind.one}` : `Edit ${kind.one} ${name}`}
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
          fields={fields}
          onChoose={(key, side) => settle(key, side, conflict[side][key])}
        />
      ) : null}
      {kind.edit?.intro ? <p className="text-sm">{kind.edit.intro}</p> : null}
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
        />
      ))}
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
          disabled={busy || blocked}
          aria-describedby={undecided ? "edit-choose" : undefined}
        >
          {busy ? "Saving" : "Save"}
        </Button>
        <Button asChild variant="outline">
          <Link href={back} prefetch={false}>
            Cancel
          </Link>
        </Button>
        <p className="text-sm text-muted-foreground" aria-live="polite">
          {dirty ? "Unsaved changes" : "No changes"}
        </p>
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
