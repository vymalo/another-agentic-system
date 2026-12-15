"use client";

import { BellIcon } from "lucide-react";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { useKeepPush, usePush } from "../hooks/use-push";
import { dismissPrompt, promptDismissed } from "../lib/device";

/**
 * The permission prompt (ADR 0077, "The client recipe", point 1): asked of the person only after they meet a first wait,
 * never on first open. It is drawn while a thread waits for the person (`waiting`) and the browser has not been asked, and
 * it is a button: the browser shows its own prompt only for a click. "Not now" is kept, so the question is not asked again
 * in this browser; the settings page still offers it.
 */
export function PushPrompt({ waiting }: { waiting: boolean }) {
  useKeepPush();
  return waiting ? <Ask /> : null;
}

function Ask() {
  const push = usePush();
  const [dismissed, setDismissed] = useState(promptDismissed);
  if (push.phase !== "ready" || push.permission !== "default" || push.enabled || dismissed) {
    return null;
  }
  return (
    <section
      aria-label="Notifications"
      className="mx-auto flex w-full max-w-3xl flex-wrap items-center gap-x-3 gap-y-2 px-4 py-2 md:px-6"
    >
      <p className="flex min-w-0 flex-1 items-center gap-2 text-sm text-muted-foreground">
        <BellIcon aria-hidden="true" className="size-4 shrink-0" />
        Get a notification when a thread needs you, even when this tab is closed.
      </p>
      <Button type="button" size="sm" disabled={push.busy} onClick={() => void push.enable()}>
        Turn on notifications
      </Button>
      <Button
        type="button"
        size="sm"
        variant="ghost"
        onClick={() => {
          dismissPrompt();
          setDismissed(true);
        }}
      >
        Not now
      </Button>
      {push.message ? (
        <p role="alert" className="w-full text-sm text-destructive">
          {push.message}
        </p>
      ) : null}
    </section>
  );
}
