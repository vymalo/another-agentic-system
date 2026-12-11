"use client";

import { PencilIcon, Trash2Icon, UsersIcon } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import type { ApiTeamSummary } from "@/lib/api/types";
import type { TeamsView } from "../hooks/use-teams";
import { membersLine, when } from "../lib/teams";
import { DeleteTeamDialog } from "./delete-team-dialog";

type Props = {
  team: ApiTeamSummary;
  actions: Pick<TeamsView, "remove">;
  /** Absent when this deployment offers no editor (its configuration has no `teams`). */
  onEdit?: () => void;
  /** Disables Edit while another team is being opened. */
  busy?: boolean;
};

/** One preset: its title, its name, how many members, who leads and when it was last saved. */
export function TeamRow({ team, actions, onEdit, busy }: Props) {
  const [deleting, setDeleting] = useState(false);
  return (
    <li
      data-slot="team-row"
      data-team={team.id}
      className="flex flex-col gap-3 rounded-xl border bg-card px-4 py-4 text-card-foreground"
    >
      <div className="flex min-w-0 items-start gap-3">
        <UsersIcon aria-hidden="true" className="mt-1 size-5 shrink-0 text-muted-foreground" />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <h3 className="text-base leading-6 font-medium break-words">{team.title}</h3>
          <dl className="mt-1 grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-sm">
            <dt className="text-muted-foreground">Name</dt>
            <dd data-slot="name" className="min-w-0 break-words">
              {team.name}
            </dd>
            <dt className="text-muted-foreground">Members</dt>
            <dd data-slot="members">{membersLine(team)}</dd>
            <dt className="text-muted-foreground">Lead</dt>
            <dd data-slot="lead" className="min-w-0 break-words">
              {team.lead}
            </dd>
            <dt className="text-muted-foreground">Saved</dt>
            <dd data-slot="saved">{when(team.updatedAt)}</dd>
          </dl>
        </div>
      </div>
      <div className="flex gap-1">
        {onEdit ? (
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="ms-auto"
            data-opener={`edit:${team.id}`}
            disabled={busy}
            aria-label={`Edit ${team.title}`}
            onClick={onEdit}
          >
            <PencilIcon aria-hidden="true" />
            Edit
          </Button>
        ) : null}
        <Button
          type="button"
          variant="ghost"
          size="sm"
          className={`${onEdit ? "" : "ms-auto "}text-destructive hover:text-destructive`}
          onClick={() => setDeleting(true)}
        >
          <Trash2Icon aria-hidden="true" />
          Delete
        </Button>
      </div>
      {deleting ? (
        <DeleteTeamDialog
          team={team}
          onDelete={actions.remove}
          onClose={() => setDeleting(false)}
        />
      ) : null}
    </li>
  );
}
