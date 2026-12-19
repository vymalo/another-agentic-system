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
import type { LinksView } from "../hooks/use-links";

type Props = {
  login: string;
  onUnlink: LinksView["unlink"];
  onDone: (revokedAtGitHub: boolean) => void;
  onClose: () => void;
};

/**
 * Unlinking revokes the authorization at GitHub and removes the link here. If GitHub cannot be reached the link stays, and
 * the dialog then offers to remove it here alone (`force`), saying that the authorization is left at github.com.
 */
export function UnlinkDialog({ login, onUnlink, onDone, onClose }: Props) {
  const [pending, setPending] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [force, setForce] = useState(false);
  return (
    <AlertDialog
      open
      onOpenChange={(open) => {
        if (!open && !pending) onClose();
      }}
    >
      <AlertDialogContent data-slot="unlink-dialog">
        <AlertDialogHeader>
          <AlertDialogTitle>Unlink GitHub?</AlertDialogTitle>
          <AlertDialogDescription>
            The agent stops knowing you as “{login}”, and the authorization is revoked at GitHub.
            You can link again later.
          </AlertDialogDescription>
        </AlertDialogHeader>
        {problem ? (
          <InlineStatus tone="error" role="alert">
            {problem}
            {force
              ? " You can remove the link here anyway; the authorization then stays at github.com until you remove it there."
              : ""}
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
              const result = await onUnlink(force);
              setPending(false);
              if (result.ok) {
                onDone(result.revokedAtGitHub);
                onClose();
              } else {
                setProblem(result.message);
                if (result.code === "provider_unavailable") setForce(true);
              }
            }}
          >
            {pending ? "Unlinking…" : force ? "Remove here anyway" : "Unlink"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
