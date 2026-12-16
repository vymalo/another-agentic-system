"use client";

import { CalendarClockIcon, MessageSquareIcon, Trash2Icon } from "lucide-react";
import Link from "next/link";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import type { ApiSchedule } from "@/lib/api/types";
import type { SchedulesView } from "../hooks/use-schedules";
import { isSpent, stoppedWords, threadPath, timetableLine, when } from "../lib/schedules";
import { DeleteScheduleDialog } from "./delete-schedule-dialog";

type Props = {
  schedule: ApiSchedule;
  agentName: string;
  actions: Pick<SchedulesView, "remove">;
};

/**
 * One schedule: the agent, the prompt, the timetable, when it fires next (or that it is spent: an `at` that has fired
 * stays until deleted), when it last fired, and a link to the chat its firings made once it has one.
 */
export function ScheduleRow({ schedule, agentName, actions }: Props) {
  const [deleting, setDeleting] = useState(false);
  const thread = threadPath(schedule);
  return (
    <li
      data-slot="schedule-row"
      data-schedule={schedule.id}
      className="flex flex-col gap-3 rounded-xl border bg-card px-4 py-4 text-card-foreground"
    >
      <div className="flex min-w-0 items-start gap-3">
        <CalendarClockIcon
          aria-hidden="true"
          className="mt-1 size-5 shrink-0 text-muted-foreground"
        />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <h3 className="text-base leading-6 font-medium break-words">{agentName}</h3>
          <p data-slot="prompt" className="line-clamp-3 text-sm break-words whitespace-pre-wrap">
            {schedule.prompt}
          </p>
          <dl className="mt-1 grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-sm">
            <dt className="text-muted-foreground">When</dt>
            <dd data-slot="timetable" className="min-w-0 break-words">
              {timetableLine(schedule)}
            </dd>
            <dt className="text-muted-foreground">Next</dt>
            <dd data-slot="next">
              {stoppedWords(schedule) ??
                (isSpent(schedule) ? "Done, it fired once" : when(schedule.nextDue ?? ""))}
            </dd>
            {schedule.lastFired ? (
              <>
                <dt className="text-muted-foreground">Last sent</dt>
                <dd data-slot="last">{when(schedule.lastFired)}</dd>
              </>
            ) : null}
          </dl>
        </div>
      </div>
      <div className="flex flex-wrap items-center gap-2">
        {thread ? (
          <Button asChild variant="outline" size="sm">
            <Link href={thread}>
              <MessageSquareIcon aria-hidden="true" />
              Open chat
            </Link>
          </Button>
        ) : (
          <span data-slot="no-thread" className="text-xs text-muted-foreground">
            No chat yet: the first firing makes it.
          </span>
        )}
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className="ms-auto text-destructive hover:text-destructive"
          onClick={() => setDeleting(true)}
        >
          <Trash2Icon aria-hidden="true" />
          Delete
        </Button>
      </div>
      {deleting ? (
        <DeleteScheduleDialog
          schedule={schedule}
          agentName={agentName}
          onDelete={actions.remove}
          onClose={() => setDeleting(false)}
        />
      ) : null}
    </li>
  );
}
