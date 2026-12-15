"use client";

import { TimerIcon } from "lucide-react";
import { Hint } from "@/components/hint";
import { Button } from "@/components/ui/button";
import { cn } from "@/lib/utils";
import { TEMPORARY_EXPLAINED, TEMPORARY_LABEL } from "../lib/temporary";

type Props = {
  /** Whether the chat that is about to start is temporary. */
  on: boolean;
  onChange: (next: boolean) => void;
};

/**
 * The switch of a new chat, in the composer's toolbar: "Temporary chat". It is only drawn at a new chat, because a
 * thread is temporary from its first message and never becomes one (the orchestrator has no call to change it): the
 * choice rides the run that creates the thread (`vymalo.temporary`). A toggle button, so the keyboard and a screen
 * reader have the state (`aria-pressed`); the words that say what it does are the hint and a line under the box.
 */
export function TemporaryToggle({ on, onChange }: Props) {
  return (
    <Hint
      label={on ? `${TEMPORARY_LABEL}: on. ${TEMPORARY_EXPLAINED}` : TEMPORARY_LABEL}
      side="top"
    >
      <Button
        type="button"
        variant="ghost"
        size="icon"
        aria-label={TEMPORARY_LABEL}
        aria-pressed={on}
        data-slot="temporary-toggle"
        onClick={() => onChange(!on)}
        className={cn(
          "size-8 rounded-full",
          on ? "bg-muted text-foreground" : "text-muted-foreground",
        )}
      >
        <TimerIcon aria-hidden="true" />
      </Button>
    </Hint>
  );
}

/** The line that says what a temporary chat does, under the box while the switch is on. */
export function TemporaryNotice() {
  return (
    <p data-slot="temporary-notice" role="status" className="px-1 text-xs text-muted-foreground">
      {TEMPORARY_LABEL}. {TEMPORARY_EXPLAINED}
    </p>
  );
}
