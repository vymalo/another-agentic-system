import type { ApiTeamSummary } from "@/lib/api/types";

/*
 * A person's team presets (ADR 0074, docs/api/teams-v1.md) as words. Nothing here is a check: the orchestrator judges
 * every request. A preset is its owner's alone, so a 404 on delete means it is already gone.
 */

export type Problem = { status: number; code?: string; detail?: string };

/** What a failed delete says. */
export function deleteFailure(problem: Problem): { message: string; reread: boolean } {
  const { status, code, detail } = problem;
  if (status === 409 && code === "stale_revision") {
    return {
      message:
        "This team was changed since the list was read. The list is read again; check it and try again.",
      reread: true,
    };
  }
  if (status === 401) {
    return { message: "You are signed out. Sign in again, then try again.", reread: false };
  }
  if (status === 403) {
    return { message: "Your roles do not let you change teams.", reread: false };
  }
  return {
    message: detail ?? "The team could not be deleted just now. Try again in a moment.",
    reread: false,
  };
}

const TIME = new Intl.DateTimeFormat("en-GB", {
  dateStyle: "medium",
  timeStyle: "short",
  timeZone: "UTC",
});

/** An RFC 3339 instant in words, in UTC. */
export function when(instant: string): string {
  const at = new Date(instant);
  return Number.isNaN(at.getTime()) ? instant : `${TIME.format(at)} UTC`;
}

/** "3 members", "2 members". A team has at least two. */
export const membersLine = (team: ApiTeamSummary): string => `${team.memberCount} members`;
