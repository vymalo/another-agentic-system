"use client";

import {
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
} from "@/components/ui/dropdown-menu";
import { type ThreadLevel, useThreadLevel } from "../hooks/use-notification-levels";
import { LEVEL_WORDS } from "./level-select";

const LEVELS: readonly ThreadLevel[] = ["inherit", "all", "needs_you", "off"];

/**
 * The thread's own notification level (ADR 0077, `getThreadNotifications`), as radio items of the thread's menu. The menu's
 * content mounts when it opens, so the level is read then. Nothing is drawn while it is read, or when the deployment sends
 * no notifications or the thread is not the person's (a 404): the menu has no dead item. The menu has closed by the time a
 * save is answered, so its outcome goes to `onSaved` (why it failed, else null); the level stays the stored one on a failure.
 */
export function ThreadNotifyItems({
  threadId,
  onSaved,
}: {
  threadId: string;
  onSaved: (problem: string | null) => void;
}) {
  const view = useThreadLevel(threadId);
  if (view.status !== "ready") return null;
  return (
    <>
      <DropdownMenuSeparator />
      <DropdownMenuLabel className="text-xs font-normal text-muted-foreground">
        Notify me about this chat
      </DropdownMenuLabel>
      <DropdownMenuRadioGroup
        value={view.level}
        onValueChange={(next) => void view.save(next as ThreadLevel).then(onSaved)}
      >
        {LEVELS.map((level) => (
          <DropdownMenuRadioItem key={level} value={level}>
            {LEVEL_WORDS[level]}
          </DropdownMenuRadioItem>
        ))}
      </DropdownMenuRadioGroup>
    </>
  );
}
