"use client";

import { useAuiState } from "@assistant-ui/react";
import { CalendarClockIcon } from "lucide-react";
import { Hint } from "@/components/hint";
import { parseOrigin } from "@/features/chat/lib/agui/vymalo";

/**
 * The small label under a message that one of the person's schedules fired (issue #414): the log's `user_message` has
 * `origin: "schedule"`, which the message's metadata carries as `custom.origin`. A message the person typed has none.
 */
export function OriginBadge() {
  const origin = parseOrigin(useAuiState((s) => s.message.metadata?.custom?.origin));
  if (origin !== "schedule") return null;
  return (
    <Hint label="Sent by one of your schedules, not typed by you" side="bottom">
      <span
        data-slot="origin-badge"
        data-origin="schedule"
        className="mt-1 inline-flex h-5 items-center gap-1 self-end rounded-full bg-muted px-1.5 text-xs leading-4 text-muted-foreground"
      >
        <CalendarClockIcon aria-hidden="true" className="size-3" />
        <span>Scheduled</span>
      </span>
    </Hint>
  );
}
