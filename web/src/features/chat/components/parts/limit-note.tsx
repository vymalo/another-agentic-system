import { HourglassIcon } from "lucide-react";
import type { LimitContent } from "@/features/chat/lib/agui/vymalo";

/**
 * The line a limit puts in the turn (docs/api/limits.md): a run that waits for its window to turn, or one that was
 * stopped because the person reached a limit. The words are the server's own. A role of `status`, never `alert`: a
 * replay would announce every old limit.
 */
export function LimitNote({ data }: { data: LimitContent }) {
  return (
    <div
      data-slot="limit-note"
      data-action={data.action}
      role="status"
      className="flex w-full max-w-xl gap-3 rounded-xl bg-muted px-4 py-3 text-sm"
    >
      <HourglassIcon aria-hidden="true" className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
      <p className="min-w-0 text-foreground/90 [overflow-wrap:anywhere]">{data.message}</p>
    </div>
  );
}
