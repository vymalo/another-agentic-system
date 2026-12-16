"use client";

import { useState } from "react";
import { InlineStatus } from "@/components/inline-status";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { buttonVariants } from "@/components/ui/button";
import type { ApiKeyView } from "@/lib/api/types";
import type { RevokeResult } from "../hooks/use-api-keys";

type Props = {
  apiKey: ApiKeyView;
  onRevoke: (id: string) => Promise<RevokeResult>;
  onClose: () => void;
};

/**
 * Revoking deletes the key: whoever holds it is refused from the next call, and the schedules made with it stop for good
 * (docs/api/api-keys.md). The dialog says so before anything is sent, stays open until it is known whether the key is gone,
 * and says what came of it when it is not.
 */
export function RevokeKeyDialog({ apiKey, onRevoke, onClose }: Props) {
  const [pending, setPending] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  return (
    <AlertDialog
      open
      onOpenChange={(open) => {
        if (!open && !pending) onClose();
      }}
    >
      <AlertDialogContent data-slot="revoke-key-dialog">
        <AlertDialogHeader>
          <AlertDialogTitle>Revoke this key?</AlertDialogTitle>
          <AlertDialogDescription asChild>
            <div className="flex flex-col gap-2">
              <p>
                “{apiKey.name}” (ending …{apiKey.last4}) stops working at once, for everything that
                uses it. The schedules made with it stop and never send again. This cannot be
                undone.
              </p>
            </div>
          </AlertDialogDescription>
        </AlertDialogHeader>
        {problem ? (
          <InlineStatus tone="error" role="alert">
            {problem}
          </InlineStatus>
        ) : null}
        <AlertDialogFooter>
          <AlertDialogCancel disabled={pending}>Cancel</AlertDialogCancel>
          <AlertDialogAction
            disabled={pending}
            className={buttonVariants({ variant: "destructive" })}
            onClick={async (event) => {
              event.preventDefault();
              setPending(true);
              setProblem(null);
              const result = await onRevoke(apiKey.id);
              setPending(false);
              if (result.ok) onClose();
              else setProblem(result.message);
            }}
          >
            {pending ? "Revoking…" : "Revoke"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
