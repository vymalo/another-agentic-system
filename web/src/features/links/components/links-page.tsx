"use client";

import { ArrowLeftIcon } from "lucide-react";
import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { useMe } from "@/features/me/hooks/use-me";
import { holds } from "@/features/me/lib/access";
import { openSignIn } from "@/lib/api/session";
import { useLinks } from "../hooks/use-links";
import { LINKS_LABEL, linkedDay, readCallback } from "../lib/links";
import { UnlinkDialog } from "./unlink-dialog";

/**
 * `/links`: the GitHub account the agent may know the person by (ADR 0064): its login and when it was linked, an Unlink behind
 * a confirmation, and a Link that sends the browser to the consent page the orchestrator names. GitHub sends the browser back
 * here with a `code` and a `state`; the page strips them from the address at once, sends them on, and keeps neither.
 */
export function LinksPage() {
  const view = useLinks();
  const me = useMe();
  const { state } = view;
  const [notice, setNotice] = useState<{ tone: "info" | "error"; text: string } | null>(null);
  const [starting, setStarting] = useState(false);
  const [unlinking, setUnlinking] = useState(false);
  const finished = useRef(false);
  const { complete } = view;

  useEffect(() => {
    if (finished.current) return;
    finished.current = true;
    const back = readCallback(window.location.search);
    if (!back) return;
    window.history.replaceState(null, "", window.location.pathname);
    if (back.kind === "denied")
      setNotice({ tone: "error", text: "You did not allow GitHub to link the account." });
    else if (back.kind === "broken")
      setNotice({
        tone: "error",
        text: "GitHub sent the browser back without what is needed. Start again.",
      });
    else
      complete(back.code, back.state).then((result) =>
        setNotice(
          result.ok
            ? { tone: "info", text: "GitHub is linked." }
            : { tone: "error", text: result.message },
        ),
      );
  }, [complete]);

  // a person whose roles are unknown is not blocked: the server decides and says why in its words
  const mayLink = me.status !== "ready" || holds(me.me, "account.link");
  const github = state.status === "ready" ? state.github : null;

  return (
    <main className="mx-auto flex min-h-dvh w-full max-w-3xl flex-col gap-6 px-4 py-6 md:px-6">
      <header className="flex flex-col gap-3">
        <Button asChild variant="ghost" size="sm" className="-ms-2 self-start">
          <Link href="/">
            <ArrowLeftIcon aria-hidden="true" />
            Back to chat
          </Link>
        </Button>
        <h1 className="text-[1.75rem] leading-tight font-medium tracking-tight">{LINKS_LABEL}</h1>
        <p className="text-sm text-muted-foreground">
          Link your GitHub account so an agent can tell who you are there. The app keeps no
          password, and you can unlink at any time.
        </p>
      </header>
      {notice ? (
        <InlineStatus
          tone={notice.tone === "error" ? "error" : undefined}
          role={notice.tone === "error" ? "alert" : "status"}
        >
          {notice.text}
        </InlineStatus>
      ) : null}
      {state.status === "loading" ? <LoadingStatus>Loading your links</LoadingStatus> : null}
      {state.status === "signed-out" ? (
        <InlineStatus
          role="status"
          action={{
            label: "Sign in",
            onClick: () => {
              if (openSignIn() === "none") view.reload();
            },
          }}
        >
          You are signed out. Sign in to see your links.
        </InlineStatus>
      ) : null}
      {state.status === "error" ? (
        <InlineStatus
          tone="error"
          role="alert"
          action={{ label: "Try again", onClick: view.reload }}
        >
          {state.message}
        </InlineStatus>
      ) : null}
      {github && !github.available ? (
        <InlineStatus role="status">This deployment does not link accounts.</InlineStatus>
      ) : null}
      {github?.available ? (
        <section aria-labelledby="links-github" className="flex flex-col gap-3">
          <h2 id="links-github" className="text-sm font-medium">
            GitHub
          </h2>
          <div
            data-link="github"
            className="flex flex-wrap items-start justify-between gap-3 rounded-xl border bg-card px-4 py-3 [overflow-wrap:anywhere]"
          >
            {github.state === "linked" && github.login ? (
              <>
                <div className="flex flex-col gap-0.5">
                  <p className="text-sm">
                    Linked as <strong>{github.login}</strong>
                  </p>
                  {github.linkedAt ? (
                    <p data-slot="link-since" className="text-xs text-muted-foreground">
                      Since {linkedDay(github.linkedAt)}.
                    </p>
                  ) : null}
                </div>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  aria-label="Unlink GitHub"
                  onClick={() => {
                    setNotice(null);
                    setUnlinking(true);
                  }}
                >
                  Unlink
                </Button>
              </>
            ) : (
              <>
                <div className="flex flex-col gap-0.5">
                  <p className="text-sm">
                    {github.state === "needs_relink"
                      ? "The link has stopped working."
                      : "Not linked."}
                  </p>
                  <p className="text-xs text-muted-foreground">
                    {mayLink
                      ? github.state === "needs_relink"
                        ? "GitHub no longer accepts the authorization. Link again to restore it."
                        : "You will be sent to GitHub to allow it."
                      : "Your roles do not let you link an account. Ask whoever runs this deployment."}
                  </p>
                </div>
                {mayLink ? (
                  <Button
                    type="button"
                    size="sm"
                    disabled={starting}
                    onClick={async () => {
                      setStarting(true);
                      setNotice(null);
                      const result = await view.start();
                      if (result.ok) window.location.assign(result.url);
                      else {
                        setStarting(false);
                        setNotice({ tone: "error", text: result.message });
                      }
                    }}
                  >
                    {starting ? "Opening GitHub…" : "Link GitHub"}
                  </Button>
                ) : null}
              </>
            )}
          </div>
        </section>
      ) : null}
      {unlinking && github?.login ? (
        <UnlinkDialog
          login={github.login}
          onUnlink={view.unlink}
          onDone={(revoked) =>
            setNotice({
              tone: "info",
              text: revoked
                ? "GitHub is unlinked."
                : "GitHub is unlinked here. The authorization is still at github.com: remove it there too.",
            })
          }
          onClose={() => setUnlinking(false)}
        />
      ) : null}
    </main>
  );
}
