"use client";

import { useDelete } from "@refinedev/core";
import { useRouter } from "next/navigation";
import { useState } from "react";
import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
  AlertDialogTrigger,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { PlatformError } from "@/lib/platform/client";
import type { SharedKind } from "../lib/kinds";
import { type Refusal, refusalOf } from "./form";
import { RefusalSummary } from "./notices";

export const DELETE_STALE_LINE =
  "It changed since this page was read, so it was not deleted. Close this, look at it again, then delete.";

/**
 * Deletes one object after its name is typed. The delete names the version the dialog was opened on, whatever is read
 * behind it; after a stale answer it deletes nothing until it is opened again. A refusal (in use, changed, forbidden)
 * is shown as the API says it, and nothing is tried twice.
 */
export function DeleteButton({
  kind,
  name,
  etag,
  onStale,
}: {
  kind: SharedKind;
  name: string;
  etag: string;
  onStale?: () => void;
}) {
  const router = useRouter();
  const [open, setOpen] = useState(false);
  const [typed, setTyped] = useState("");
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const [busy, setBusy] = useState(false);
  // the version the person was looking at when they asked to delete
  const [held, setHeld] = useState(etag);
  const [stale, setStale] = useState(false);
  const ready = typed === name && !busy && !stale;
  const { mutateAsync } = useDelete();

  const remove = async () => {
    setBusy(true);
    setRefusal(null);
    try {
      await mutateAsync({
        resource: kind.slug,
        id: name,
        meta: { etag: held },
        successNotification: false,
        errorNotification: false,
      });
      router.replace(`/admin/${kind.slug}`);
    } catch (error) {
      if (error instanceof PlatformError && error.slug === "stale") {
        setStale(true);
        setRefusal({ ...refusalOf(error, []), line: DELETE_STALE_LINE });
        onStale?.();
      } else setRefusal(refusalOf(error, []));
    } finally {
      setBusy(false);
    }
  };

  return (
    <AlertDialog
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        setHeld(etag);
        setStale(false);
        setTyped("");
        setRefusal(null);
      }}
    >
      <AlertDialogTrigger asChild>
        <Button type="button" variant="outline" size="sm" className="text-destructive">
          Delete
        </Button>
      </AlertDialogTrigger>
      <AlertDialogContent>
        <form
          className="flex min-w-0 flex-col gap-4"
          onSubmit={(event) => {
            event.preventDefault();
            if (ready) void remove();
          }}
        >
          <AlertDialogHeader>
            <AlertDialogTitle>
              Delete {kind.one} {name}?
            </AlertDialogTitle>
            <AlertDialogDescription>This cannot be undone.</AlertDialogDescription>
          </AlertDialogHeader>
          {refusal ? (
            // a universe is also used by the universes that build on it, which the answer lists with the agents
            <RefusalSummary
              refusal={refusal}
              action="delete"
              mixed={kind.slug === "tool-universes"}
            />
          ) : null}
          <div className="flex flex-col gap-1 text-sm">
            <label htmlFor="delete-name">
              Type <span className="font-mono">{name}</span> to confirm
            </label>
            <Input
              id="delete-name"
              value={typed}
              autoComplete="off"
              spellCheck={false}
              onChange={(event) => setTyped(event.target.value)}
            />
          </div>
          <AlertDialogFooter>
            <AlertDialogCancel type="button">Keep it</AlertDialogCancel>
            {/* a plain button: the dialog stays until the API has answered */}
            <Button type="submit" variant="destructive" disabled={!ready}>
              {busy ? "Deleting" : "Delete"}
            </Button>
          </AlertDialogFooter>
        </form>
      </AlertDialogContent>
    </AlertDialog>
  );
}
