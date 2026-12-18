"use client";

import {
  CalendarClockIcon,
  CircleAlertIcon,
  MessageSquareIcon,
  OctagonXIcon,
  PauseCircleIcon,
  Trash2Icon,
} from "lucide-react";
import Link from "next/link";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import type { ApiSchedule } from "@/lib/api/types";
import type { SchedulesView } from "../hooks/use-schedules";
import { isSpent, type Notice, noticeOf, threadPath, timetableLine, when } from "../lib/schedules";
import { DeleteScheduleDialog } from "./delete-schedule-dialog";

type Props = {
  schedule: ApiSchedule;
  agentName: string;
  actions: Pick<SchedulesView, "remove">;
  /** `auth.followRoles.maxAgeHours`, when known: the note of a held schedule names it. */
  followHours?: number | undefined;
};

/**
 * One schedule: the agent, the prompt, the timetable, when it fires next (or that it is spent: an `at` that has fired
 * stays until deleted), when it last fired, and a link to the chat its firings made once it has one.
 */
export function ScheduleRow({ schedule, agentName, actions, followHours }: Props) {
  const [deleting, setDeleting] = useState(false);
  const thread = threadPath(schedule);
  const notice = noticeOf(schedule, followHours);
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
              {schedule.state === "stopped"
                ? "Never: it is stopped"
                : isSpent(schedule)
                  ? "Done, it fired once"
                  : when(schedule.nextDue ?? "")}
            </dd>
            {schedule.lastFired ? (
              <>
                <dt className="text-muted-foreground">Last sent</dt>
                <dd data-slot="last">{when(schedule.lastFired)}</dd>
              </>
            ) : null}
          </dl>
          {notice ? <ScheduleNotice notice={notice} /> : null}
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

const ICONS = { stopped: OctagonXIcon, held: PauseCircleIcon, skipped: CircleAlertIcon } as const;

/**
 * Why the schedule is not as it was set, in words and with a mark that is not only a color: the state (`Stopped`, `Held`,
 * `Skipped`), what happened, and what the person can do. A screen reader reads it as a note beside the schedule.
 */
function ScheduleNotice({ notice }: { notice: Notice }) {
  const Icon = ICONS[notice.tone];
  return (
    <div
      role="note"
      data-slot="schedule-notice"
      data-tone={notice.tone}
      className="mt-2 flex items-start gap-2 rounded-lg border border-border bg-muted px-3 py-2 text-sm"
    >
      <Icon aria-hidden="true" className="mt-0.5 size-4 shrink-0" />
      <p className="min-w-0 break-words">
        <strong data-slot="schedule-state">{notice.word}.</strong> {notice.reason}
        {notice.at ? <span className="text-muted-foreground"> ({when(notice.at)})</span> : null}{" "}
        {notice.advice}
      </p>
    </div>
  );
}
