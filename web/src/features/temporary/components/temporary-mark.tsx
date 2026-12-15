import { TimerIcon } from "lucide-react";
import { TEMPORARY_EXPLAINED, TEMPORARY_LABEL } from "../lib/temporary";

/** The mark after a temporary thread's title in the sidebar: the icon, and the words for a screen reader. */
export function TemporaryMark() {
  return (
    <span
      data-slot="temporary-mark"
      className="flex shrink-0 items-center"
      title={TEMPORARY_EXPLAINED}
    >
      <TimerIcon aria-hidden="true" className="size-3.5 text-muted-foreground" />
      <span className="sr-only">, temporary chat</span>
    </span>
  );
}

/**
 * The chip beside a temporary thread's state in its header. Words and a shape, never a colour alone; on a phone the
 * words are for a screen reader and the icon is the chip.
 */
export function TemporaryChip() {
  return (
    <span
      data-slot="temporary-chip"
      title={TEMPORARY_EXPLAINED}
      className="inline-flex h-7 shrink-0 items-center gap-1.5 rounded-full bg-muted px-2.5 text-[0.8125rem] text-foreground max-sm:size-7 max-sm:justify-center max-sm:px-0"
    >
      <TimerIcon aria-hidden="true" className="size-3.5 text-muted-foreground" />
      <span className="max-sm:sr-only">{TEMPORARY_LABEL}</span>
    </span>
  );
}
