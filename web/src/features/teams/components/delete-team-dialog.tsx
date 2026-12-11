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
import type { ApiTeamSummary } from "@/lib/api/types";
import type { DeleteResult } from "../hooks/use-teams";

type Props = {
  team: ApiTeamSummary;
  onDelete: (team: ApiTeamSummary) => Promise<DeleteResult>;
  onClose: () => void;
};

/**
 * Deleting removes the preset only: a chat that a preset started keeps its own copy of the team (docs/api/teams-v1.md).
 * The dialog says so before anything is sent and stays open until it is known whether the preset is gone.
 */
export function DeleteTeamDialog({ team, onDelete, onClose }: Props) {
  const [pending, setPending] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  return (
    <AlertDialog
      open
      onOpenChange={(open) => {
        if (!open && !pending) onClose();
      }}
    >
      <AlertDialogContent data-slot="delete-team-dialog">
        <AlertDialogHeader>
          <AlertDialogTitle>Delete this team?</AlertDialogTitle>
          <AlertDialogDescription>
            The team “{team.title}” will be deleted. Chats it started keep their own copy of the
            team. This cannot be undone.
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
              const result = await onDelete(team);
              setPending(false);
              if (result.ok) onClose();
              else setProblem(result.message);
            }}
          >
            {pending ? "Deleting…" : "Delete"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
