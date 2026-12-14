"use client";

import { ChevronDownIcon, UsersIcon } from "lucide-react";
import { Hint } from "@/components/hint";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { ApiTeamSummary } from "@/lib/api/types";
import { membersLine } from "../lib/teams";

const NONE = "";

/**
 * The preset picker of a new chat (docs/api/teams-v1.md, "The web"): the person's saved teams, and "No team". A chosen preset
 * rides the run that creates the thread (`forwardedProps["vymalo.team"]`, docs/api/team-dispatch-v1.md), and the thread is
 * addressed to the preset's lead whatever agent the picker names. Nothing is drawn while the person has no preset: no disabled
 * control, no placeholder. Titles and names are the person's own text, drawn as text.
 */
export function TeamPicker({
  presets,
  chosen,
  onChange,
}: {
  presets: readonly ApiTeamSummary[];
  chosen: string | null;
  onChange: (id: string | null) => void;
}) {
  if (presets.length === 0) return null;
  const current = presets.find((p) => p.id === chosen);
  return (
    <DropdownMenu modal={false}>
      <Hint
        label={current ? `${current.title}: led by ${current.lead}` : "Start this chat with a team"}
        side="top"
      >
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            data-slot="team-picker"
            data-chosen={current ? "true" : "false"}
            aria-label={current ? `Team: ${current.title}` : "Team: none"}
            className="inline-flex h-8 max-w-48 cursor-pointer items-center gap-1.5 rounded-full px-2.5 text-[0.8125rem] text-muted-foreground outline-none hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 data-[chosen=true]:text-foreground"
          >
            <UsersIcon aria-hidden="true" className="size-4 shrink-0" />
            <span className="truncate">{current ? current.title : "Team"}</span>
            <ChevronDownIcon aria-hidden="true" className="size-3.5 shrink-0 opacity-70" />
          </button>
        </DropdownMenuTrigger>
      </Hint>
      <DropdownMenuContent
        align="start"
        side="top"
        className="max-h-(--radix-dropdown-menu-content-available-height) w-[min(21rem,calc(100vw-1rem))] overflow-y-auto p-1.5"
      >
        <DropdownMenuLabel aria-hidden="true">Start this chat with a team</DropdownMenuLabel>
        <DropdownMenuRadioGroup
          value={current ? current.id : NONE}
          onValueChange={(value) => onChange(value === NONE ? null : value)}
        >
          <DropdownMenuRadioItem value={NONE}>No team</DropdownMenuRadioItem>
          <DropdownMenuSeparator />
          {presets.map((preset) => (
            <DropdownMenuRadioItem key={preset.id} value={preset.id}>
              <span className="flex min-w-0 flex-col">
                <span className="truncate">{preset.title}</span>
                <span className="truncate text-xs text-muted-foreground">
                  Led by {preset.lead} · {membersLine(preset)}
                </span>
              </span>
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
