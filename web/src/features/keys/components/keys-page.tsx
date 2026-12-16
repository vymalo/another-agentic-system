"use client";

import { ArrowLeftIcon } from "lucide-react";
import Link from "next/link";
import { useState } from "react";
import { InlineStatus, LoadingStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { rolesModeWords } from "@/features/trusted/lib/roles-mode";
import { openSignIn } from "@/lib/api/session";
import type { ApiKeyView } from "@/lib/api/types";
import { useApiKeys } from "../hooks/use-api-keys";
import { endDay, followNeeds, hasEnded, KEYS_LABEL } from "../lib/keys";
import { RevokeKeyDialog } from "./revoke-key-dialog";

/**
 * `/keys`: the API keys a person has, each with what it may do and when it ends, and a revoke (ADR 0083, Q184). A key is
 * made in a chat, by the card an agent asks for, and shown once there; this page never makes one and never shows one. The
 * server enforces everything, so a key that is already gone is simply gone from the list.
 */
export function KeysPage() {
  const view = useApiKeys();
  const { state } = view;
  const [revoking, setRevoking] = useState<ApiKeyView | null>(null);
  const [revoked, setRevoked] = useState<string | null>(null);

  return (
    <main className="mx-auto flex min-h-dvh w-full max-w-3xl flex-col gap-6 px-4 py-6 md:px-6">
      <header className="flex flex-col gap-3">
        <Button asChild variant="ghost" size="sm" className="-ms-2 self-start">
          <Link href="/">
            <ArrowLeftIcon aria-hidden="true" />
            Back to chat
          </Link>
        </Button>
        <h1 className="text-[1.75rem] leading-tight font-medium tracking-tight">{KEYS_LABEL}</h1>
        <p className="text-sm text-muted-foreground">
          An API key lets a script act as you, with no more than the rights you gave it. To make a
          key, ask an agent in a chat. A key is shown once, when it is made, and never again.
        </p>
      </header>
      {state.status === "loading" ? <LoadingStatus>Loading your keys</LoadingStatus> : null}
      {state.status === "off" ? (
        <InlineStatus role="status">This deployment does not offer API keys.</InlineStatus>
      ) : null}
      {state.status === "no-access" ? (
        <InlineStatus role="status">
          Your roles grant no access to this app. Ask whoever runs this deployment for a role.
        </InlineStatus>
      ) : null}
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
          You are signed out. Sign in to see your keys.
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
      {state.status === "ready" ? (
        <>
          {state.readError ? (
            <InlineStatus
              tone="warning"
              role="status"
              action={{ label: "Try again", onClick: view.reload }}
            >
              The list could not be refreshed: {state.readError} What is shown may be out of date.
            </InlineStatus>
          ) : null}
          {revoked ? <InlineStatus role="status">Revoked “{revoked}”.</InlineStatus> : null}
          <section aria-labelledby="keys-list" className="flex flex-col gap-3">
            <h2 id="keys-list" className="text-sm font-medium">
              Your keys{" "}
              <span className="font-normal text-muted-foreground">({state.keys.length})</span>
            </h2>
            {state.keys.length === 0 ? (
              <p className="text-sm text-muted-foreground">You have no API keys.</p>
            ) : (
              <ul aria-label="Your keys" className="flex flex-col gap-3">
                {state.keys.map((key) => (
                  <KeyRow
                    key={key.id}
                    apiKey={key}
                    followLimit={state.followRolesMaxAgeHours}
                    onRevoke={() => {
                      setRevoked(null);
                      setRevoking(key);
                    }}
                  />
                ))}
              </ul>
            )}
          </section>
        </>
      ) : null}
      {revoking ? (
        <RevokeKeyDialog
          apiKey={revoking}
          onRevoke={async (id) => {
            const result = await view.revoke(id);
            if (result.ok) setRevoked(revoking.name);
            return result;
          }}
          onClose={() => setRevoking(null)}
        />
      ) : null}
    </main>
  );
}

function KeyRow({
  apiKey,
  followLimit,
  onRevoke,
}: {
  apiKey: ApiKeyView;
  followLimit: number | undefined;
  onRevoke: () => void;
}) {
  const ended = hasEnded(apiKey.expiresAt);
  return (
    <li
      data-key={apiKey.id}
      className="flex flex-col gap-2 rounded-xl border bg-card px-4 py-3 [overflow-wrap:anywhere]"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex flex-col gap-0.5">
          <p className="text-sm">
            <strong>{apiKey.name}</strong>{" "}
            <span className="font-mono text-xs text-muted-foreground">…{apiKey.last4}</span>
          </p>
          <p data-slot="key-mode" className="text-xs text-muted-foreground">
            {rolesModeWords(apiKey.rolesMode)}.
          </p>
          <p data-slot="key-ends" className="text-xs text-muted-foreground">
            {ended ? "Ended" : "Ends"} {endDay(apiKey.expiresAt)}.
          </p>
        </div>
        <Button
          type="button"
          variant="outline"
          size="sm"
          aria-label={`Revoke ${apiKey.name}`}
          onClick={onRevoke}
        >
          Revoke
        </Button>
      </div>
      <p data-slot="key-scopes" className="text-xs text-muted-foreground">
        May do:{" "}
        <span className="font-mono">
          {apiKey.scopes.length > 0 ? apiKey.scopes.join(", ") : "nothing"}
        </span>
      </p>
      {apiKey.rolesMode === "follow" ? (
        <p data-slot="key-follow-limit" className="text-xs text-muted-foreground">
          {followNeeds(followLimit)}
        </p>
      ) : null}
    </li>
  );
}
