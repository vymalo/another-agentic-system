"use client";

import { useCan, useUpdate } from "@refinedev/core";
import Link from "next/link";
import { type FormEvent, useState } from "react";
import { Button } from "@/components/ui/button";
import { PlatformError } from "@/lib/platform/client";
import type { SharedObject } from "@/lib/platform/types";
import { platformDataProvider } from "../lib/data-provider";
import type { Form, SharedKind } from "../lib/kinds";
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

export type Version = { form: Form; etag: string };

type After412 =
  | { step: "stale" }
  | { step: "status-only" }
  | ({ step: "merged" } & Loaded)
  | { step: "read-only" };

/**
 * The edit screen of one object: the whole loaded form is kept and sent back, the drawn fields being the only ones
 * that change. A save is conditional on the version that was read, and nothing here saves twice by itself.
 */
export function EditPage({
  kind,
  name,
  version,
}: {
  kind: SharedKind;
  name: string;
  version: Version;
}) {
  const fields = kind.edit?.fields ?? [];
  const [base, setBase] = useState(version);
  const [draft, setDraft] = useState(version.form);
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const [conflict, setConflict] = useState<After412 | null>(null);
  const [busy, setBusy] = useState(false);
  const mayPick = useCan({ resource: "secret-keys", action: "list" }).data?.can === true;
  const { mutateAsync } = useUpdate();
  const dirty = !same(base.form, draft);
  const guard = useLeaveGuard(dirty);
  const view = `/admin/${kind.slug}?name=${encodeURIComponent(name)}`;
  const keys = fields.map((f) => f.key);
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
    setBusy(true);
    setRefusal(null);
    try {
      await mutateAsync({
        resource: kind.slug,
        id: name,
        values: toSend(fields, base.form, draft),
        meta: { etag: base.etag },
        successNotification: false,
        errorNotification: false,
      });
      guard.leave(view);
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
        id: name,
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
        Edit {kind.one} {name}
      </h2>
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
          merged={conflict}
          fields={fields}
          onChoose={(key, side) => settle(key, side, conflict[side][key])}
        />
      ) : null}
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
      <div className="flex flex-wrap items-center gap-3 border-t pt-3">
        <Button
          type="submit"
          disabled={busy || blocked}
          aria-describedby={undecided ? "edit-choose" : undefined}
        >
          {busy ? "Saving" : "Save"}
        </Button>
        <Button asChild variant="outline">
          <Link href={view} prefetch={false}>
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
