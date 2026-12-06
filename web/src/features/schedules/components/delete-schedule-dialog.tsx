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
import type { ApiSchedule } from "@/lib/api/types";
import type { WriteResult } from "../hooks/use-schedules";

type Props = {
  schedule: ApiSchedule;
  agentName: string;
  onDelete: (id: string) => Promise<WriteResult<null>>;
  onClose: () => void;
};

/**
 * Deleting stops every later firing; the thread its firings made stays (docs/api/schedules-v1.md). The dialog says so
 * before anything is sent, stays open until it is known whether the schedule is gone, and says what came of it when it
 * is not.
 */
export function DeleteScheduleDialog({ schedule, agentName, onDelete, onClose }: Props) {
  const [pending, setPending] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  return (
    <AlertDialog
      open
      onOpenChange={(open) => {
        if (!open && !pending) onClose();
      }}
    >
      <AlertDialogContent data-slot="delete-schedule-dialog">
        <AlertDialogHeader>
          <AlertDialogTitle>Delete this schedule?</AlertDialogTitle>
          <AlertDialogDescription asChild>
            <div className="flex flex-col gap-2">
              <p>
                {agentName} will not be sent “
                {schedule.prompt.length > 80 ? `${schedule.prompt.slice(0, 80)}…` : schedule.prompt}
                ” again.
                {schedule.threadId ? " The chat its firings made stays where it is." : ""} This
                cannot be undone.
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
              const result = await onDelete(schedule.id);
              setPending(false);
              if (result.ok) onClose();
              else setProblem(result.failure.message);
            }}
          >
            {pending ? "Deleting…" : "Delete"}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
