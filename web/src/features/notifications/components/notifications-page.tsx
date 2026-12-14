"use client";

import { ArrowLeftIcon } from "lucide-react";
import Link from "next/link";
import { useState } from "react";
import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { NOTIFICATIONS_LABEL } from "@/features/session/components/account-menu";
import { useMyLevel } from "../hooks/use-notification-levels";
import { usePush } from "../hooks/use-push";
import { clearDismissal } from "../lib/device";
import { LevelSelect } from "./level-select";

/**
 * `/notifications`: whether this browser gets pushes (ADR 0077, docs/api/notifications-v1.md) and what the person wants to be
 * told about. A push says that a thread waits or ended, and never what it says. The thread's own level is on the thread's
 * menu. The permission is asked for here only by a click.
 */
export function NotificationsPage() {
  const push = usePush();
  const level = useMyLevel();
  const [saved, setSaved] = useState<string | null>(null);

  return (
    <main className="mx-auto flex min-h-dvh w-full max-w-3xl flex-col gap-6 px-4 py-6 md:px-6">
      <header className="flex flex-col gap-3">
        <Button asChild variant="ghost" size="sm" className="-ms-2 self-start">
          <Link href="/">
            <ArrowLeftIcon aria-hidden="true" />
            Back to chat
          </Link>
        </Button>
        <h1 className="text-[1.75rem] leading-tight font-medium tracking-tight">
          {NOTIFICATIONS_LABEL}
        </h1>
        <p className="text-sm text-muted-foreground">
          A notification tells you that a thread needs you or has ended. It never shows what the
          thread says.
        </p>
      </header>

      <section aria-labelledby="notify-device" className="flex flex-col gap-3">
        <h2 id="notify-device" className="text-lg font-medium">
          This browser
        </h2>
        {push.phase === "loading" ? (
          <LoadingStatus rows={1}>Checking notifications</LoadingStatus>
        ) : null}
        {push.phase === "unsupported" ? (
          <InlineStatus>This browser cannot show notifications from a web page.</InlineStatus>
        ) : null}
        {push.phase === "not-offered" ? (
          <InlineStatus>This deployment does not send notifications.</InlineStatus>
        ) : null}
        {push.phase === "ready" && push.permission === "denied" ? (
          <InlineStatus tone="warning">
            Notifications are blocked for this site. Allow them in the browser's settings to turn
            them on.
          </InlineStatus>
        ) : null}
        {push.phase === "ready" && push.permission !== "denied" ? (
          <div className="flex flex-wrap items-center gap-2">
            {push.enabled ? (
              <>
                <Button
                  type="button"
                  variant="outline"
                  disabled={push.busy}
                  onClick={() => void push.disable()}
                >
                  Turn off on this browser
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  disabled={push.busy}
                  onClick={() => void push.test()}
                >
                  Send a test notification
                </Button>
              </>
            ) : (
              <Button
                type="button"
                disabled={push.busy}
                onClick={() => {
                  clearDismissal();
                  void push.enable();
                }}
              >
                Turn on notifications
              </Button>
            )}
          </div>
        ) : null}
        {push.message ? (
          <InlineStatus tone="error" role="alert">
            {push.message}
          </InlineStatus>
        ) : null}
      </section>

      <section aria-labelledby="notify-level" className="flex flex-col gap-3">
        <h2 id="notify-level" className="text-lg font-medium">
          What to tell me
        </h2>
        {level.status === "loading" ? (
          <LoadingStatus rows={1}>Reading your setting</LoadingStatus>
        ) : null}
        {level.status === "unavailable" ? (
          <InlineStatus>This deployment does not send notifications.</InlineStatus>
        ) : null}
        {level.status === "error" ? (
          <InlineStatus tone="error" role="alert">
            Could not read your setting: {level.message}
          </InlineStatus>
        ) : null}
        {level.status === "ready" ? (
          <LevelSelect
            id="notify-my-level"
            label="Tell me about"
            value={level.level}
            options={["all", "needs_you", "off"]}
            onChange={(next) => {
              setSaved(null);
              void level.save(next).then((problem) => setSaved(problem ?? "Saved."));
            }}
          />
        ) : null}
        <p role="status" className="text-sm text-muted-foreground">
          {saved}
        </p>
      </section>
    </main>
  );
}
