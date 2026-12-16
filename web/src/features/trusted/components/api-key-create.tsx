"use client";

import { type FormEvent, useEffect, useId, useState } from "react";
import { InlineStatus } from "@/components/inline-status";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import { type SurfaceHost, useSurfaceHost } from "@/features/chat/components/surface/surface-host";
import type { TrustedHints } from "@/features/chat/lib/agui/vymalo";
import { useMe } from "@/features/me/hooks/use-me";
import { holds } from "@/features/me/lib/access";
import { api, problemMessage } from "@/lib/api/client";
import { type ApiActor, type ApiKeyView, isTerminal } from "@/lib/api/types";
import {
  apiKeyReceiptOf,
  CLIPBOARD_MS,
  DEFAULT_KEY_DAYS,
  MAX_KEY_DAYS,
  NEVER_FOR_A_KEY,
  REVEAL_MS,
  type Receipt,
} from "../lib/receipt";
import {
  type ApiKeyRolesMode,
  createRefusalWords,
  DEFAULT_ROLES_MODE,
  ROLES_CHOICES,
  rolesModeWords,
} from "../lib/roles-mode";
import { TrustedFallback, TrustedNote } from "./chrome";

/*
 * `ApiKeyCreate` (ADR 0083): the client's own form for an API key the orchestrator makes for the person. The person
 * confirms a name, what the key may do and how long it lasts; **this component** calls `createApiKey` with the person's
 * own credentials; the orchestrator answers the key once, and it is shown here, masked, revealed for 20 seconds on
 * request, with the clipboard cleared 60 seconds after a copy. The agent receives a **receipt** — the id, the name, the
 * scopes and the `last4` the API answered — and never the key.
 *
 * The key lives in this component's React state and nowhere else: not in a surface's data model (there is none), not in
 * a `$field` marker and not in an action `context`. It leaves the state when the person says they saved it, and when
 * the card goes away.
 */

/** The days a person may pick, never past the API's own cap. */
const DAYS = [7, 30, 90] as const;

/** Why the form cannot be used here, in the client's words; null when it can. */
function cannotSend(host: SurfaceHost): string | null {
  if (host.readOnly) return host.readOnly;
  if (host.state === undefined) return "The chat is not open yet.";
  if (isTerminal(host.state)) return "This request is finished: write a message to go on.";
  if (!host.canSend) return "The form works while this chat waits for you.";
  return null;
}

/** The suggested days, as the nearest choice that is not more than the agent asked or the API allows. */
export function startingDays(hint: number | undefined): number {
  if (hint === undefined) return DEFAULT_KEY_DAYS;
  const cap = Math.min(hint, MAX_KEY_DAYS);
  return [...DAYS].reverse().find((d) => d <= cap) ?? DAYS[0];
}

/** Clears the clipboard after [`CLIPBOARD_MS`], only if it still holds what was copied. */
function clearClipboardLater(copied: string) {
  setTimeout(async () => {
    try {
      const now = await navigator.clipboard.readText();
      if (now === copied) await navigator.clipboard.writeText("");
    } catch {
      // reading is refused: the clipboard is most likely ours, and an empty one costs the person nothing
      try {
        await navigator.clipboard.writeText("");
      } catch {
        // nothing more can be done from here
      }
    }
  }, CLIPBOARD_MS);
}

type Made = { key: string; receipt: Receipt; rolesMode: string };

export function ApiKeyCreateCard({
  card,
  hints,
  actor,
}: {
  /** The activity's `messageId` (`trusted-<seq>`): the card the receipt's action answers. */
  card: string;
  hints: TrustedHints;
  actor: ApiActor | undefined;
}) {
  const id = useId();
  const host = useSurfaceHost();
  const me = useMe();
  const person = me.status === "ready" ? me.me : null;
  const who = actor?.name ?? "the agent";

  // what the person holds now, less what a key may never hold: the API caps the grant at this
  const grantable = (person?.permissions ?? [])
    .map((p) => p.permission as string)
    .filter((p) => !NEVER_FOR_A_KEY.includes(p));
  const [name, setName] = useState(hints.name ?? "");
  // until the person ticks something, the agent's suggestion cut to what they hold (their roles may load late)
  const [ticked, setPicked] = useState<string[] | null>(null);
  const picked = ticked ?? (hints.scopes ?? []).filter((scope) => grantable.includes(scope));
  const [days, setDays] = useState<number>(startingDays(hints.expiresInDays));
  const [rolesMode, setRolesMode] = useState<ApiKeyRolesMode>(DEFAULT_ROLES_MODE);
  const [pending, setPending] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [made, setMade] = useState<Made | null>(null);
  const [revealed, setRevealed] = useState(false);
  const [told, setTold] = useState(false);

  // a revealed key is hidden again after twenty seconds
  useEffect(() => {
    if (!revealed) return;
    const timer = setTimeout(() => setRevealed(false), REVEAL_MS);
    return () => clearTimeout(timer);
  }, [revealed]);

  if (person !== null && !holds(person, "apikey.create")) {
    return (
      <TrustedFallback link={false}>
        <p>Your roles do not let you make API keys, so none can be made here.</p>
      </TrustedFallback>
    );
  }
  if (person !== null && grantable.length === 0) {
    return (
      <TrustedFallback link={false}>
        <p>Your roles hold nothing a key could be given, so none can be made here.</p>
      </TrustedFallback>
    );
  }

  const why = cannotSend(host);
  const choice = ROLES_CHOICES.find((c) => c.mode === rolesMode);
  const complete = name.trim() !== "" && picked.length > 0;

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (pending || !complete) return;
    setProblem(null);
    setPending(true);
    try {
      const { data, error, response } = await api.createApiKey({
        body: { name: name.trim(), scopes: picked, expiresInDays: days, roles: rolesMode },
      });
      if (!data) {
        setProblem(
          response.status === 401
            ? "You are signed out. Sign in again to make a key."
            : (createRefusalWords((error as { code?: string } | undefined)?.code) ??
                problemMessage(error)),
        );
        return;
      }
      setMade({
        key: data.key,
        rolesMode: data.rolesMode,
        receipt: apiKeyReceiptOf({
          id: data.id,
          name: data.name,
          scopes: data.scopes,
          last4: data.last4,
        }),
      });
    } catch (e) {
      setProblem(problemMessage(e));
    } finally {
      setPending(false);
    }
  }

  /** Sends the receipt as the action's `context`, and wipes the key from this card (decision 3). */
  function done(receipt: Receipt) {
    if (!host.canSend) return;
    host.send({
      name: "submit",
      surfaceId: card,
      sourceComponentId: "ApiKeyCreate",
      context: { ...receipt },
    });
    setMade(null);
    setRevealed(false);
    setTold(true);
  }

  async function copy(key: string) {
    try {
      await navigator.clipboard.writeText(key);
      clearClipboardLater(key);
    } catch {
      setProblem("This browser would not copy the key. Reveal it and copy it by hand.");
    }
  }

  if (told) {
    return (
      <p data-slot="trusted-receipt" className="text-[0.8125rem]">
        The key is gone from this card. The agent was told its name and what it is for, and never
        the key.
      </p>
    );
  }

  if (made) {
    const { key, receipt } = made;
    return (
      <div
        data-slot="api-key-made"
        className="flex flex-col gap-2 text-[0.8125rem] [overflow-wrap:anywhere]"
      >
        <p>
          Made: <strong>{receipt.name}</strong>. Copy it now: it is shown this once.
        </p>
        <p data-slot="api-key-mode" className="text-xs text-muted-foreground">
          {rolesModeWords(made.rolesMode)}.
        </p>
        <output
          data-slot="api-key"
          className="rounded-md border bg-muted px-2 py-1.5 font-mono text-xs select-all"
        >
          {revealed ? key : `${key.slice(0, 3)}${"•".repeat(12)}${key.slice(-4)}`}
        </output>
        <div className="flex flex-wrap gap-1.5">
          <Button
            type="button"
            size="sm"
            variant="outline"
            aria-pressed={revealed}
            onClick={() => setRevealed((r) => !r)}
          >
            {revealed ? "Hide the key" : "Reveal for 20 seconds"}
          </Button>
          <Button type="button" size="sm" variant="outline" onClick={() => copy(key)}>
            Copy the key
          </Button>
        </div>
        {problem ? (
          <InlineStatus tone="error" role="alert">
            {problem}
          </InlineStatus>
        ) : null}
        <TrustedNote>
          The clipboard is cleared 60 seconds after you copy. The agent is told the name, the id,
          what the key is for and its last four characters: never the key.
        </TrustedNote>
        <Button
          type="button"
          size="sm"
          className="self-start"
          disabled={!host.canSend}
          onClick={() => done(receipt)}
        >
          I saved it
        </Button>
        {host.canSend ? null : (
          <TrustedNote>You can say you saved it while this chat waits for you.</TrustedNote>
        )}
      </div>
    );
  }

  return (
    <form
      onSubmit={submit}
      noValidate
      data-slot="api-key-create"
      className="flex flex-col gap-3"
      aria-label={`Make an API key, suggested by ${who}`}
    >
      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`${id}-name`}>Name</Label>
        <Input
          id={`${id}-name`}
          value={name}
          maxLength={80}
          autoComplete="off"
          aria-describedby={hints.name !== undefined ? `${id}-name-help` : undefined}
          onChange={(e) => setName(e.target.value)}
        />
        {hints.name !== undefined ? (
          <p id={`${id}-name-help`} className="text-xs text-muted-foreground">
            Suggested by {who}.
          </p>
        ) : null}
      </div>

      <fieldset className="flex flex-col gap-1.5">
        <legend className="text-sm font-medium">What the key may do</legend>
        <ul aria-label="Scopes" className="flex flex-col gap-1">
          {grantable.map((scope) => (
            <li key={scope} className="flex items-center gap-2 text-[0.8125rem]">
              <input
                id={`${id}-scope-${scope}`}
                type="checkbox"
                checked={picked.includes(scope)}
                onChange={(e) =>
                  setPicked(
                    e.target.checked ? [...picked, scope] : picked.filter((s) => s !== scope),
                  )
                }
              />
              <Label htmlFor={`${id}-scope-${scope}`} className="font-mono text-xs">
                {scope}
              </Label>
            </li>
          ))}
        </ul>
        <p className="text-xs text-muted-foreground">
          {hints.scopes !== undefined && hints.scopes.length > 0
            ? `Suggested by ${who}: only what you hold is ticked. `
            : ""}
          A key never holds more than you do, and never the right to make keys.
        </p>
      </fieldset>

      <fieldset data-slot="roles-mode" className="flex flex-col gap-1.5">
        <legend className="text-sm font-medium">Which of your roles the key uses</legend>
        <div
          role="radiogroup"
          aria-label="Which of your roles the key uses"
          className="flex flex-col gap-2"
        >
          {ROLES_CHOICES.map((c) => (
            <div key={c.mode} className="flex items-start gap-2 text-[0.8125rem]">
              <input
                id={`${id}-roles-${c.mode}`}
                type="radio"
                name={`${id}-roles`}
                value={c.mode}
                checked={rolesMode === c.mode}
                aria-describedby={`${id}-roles-${c.mode}-help`}
                className="mt-0.5"
                onChange={() => setRolesMode(c.mode)}
              />
              <div className="flex flex-col gap-0.5">
                <Label htmlFor={`${id}-roles-${c.mode}`}>
                  {c.label}
                  {c.mode === DEFAULT_ROLES_MODE ? (
                    <span className="font-normal text-muted-foreground"> (the usual choice)</span>
                  ) : null}
                </Label>
                <p id={`${id}-roles-${c.mode}-help`} className="text-xs text-muted-foreground">
                  {c.help}
                </p>
              </div>
            </div>
          ))}
        </div>
        <p className="sr-only" aria-live="polite">
          {choice ? `Chosen: ${choice.label}.` : ""}
        </p>
      </fieldset>

      <div className="flex flex-col gap-1.5">
        <Label htmlFor={`${id}-days`}>Lasts</Label>
        <NativeSelect
          id={`${id}-days`}
          value={String(days)}
          className="w-full sm:w-48"
          onChange={(e) => setDays(Number(e.target.value))}
        >
          {DAYS.map((d) => (
            <NativeSelectOption key={d} value={String(d)}>
              {d} days
            </NativeSelectOption>
          ))}
        </NativeSelect>
        {hints.expiresInDays !== undefined ? (
          <p className="text-xs text-muted-foreground">
            {who} suggested {hints.expiresInDays} days. A key lasts at most {MAX_KEY_DAYS}.
          </p>
        ) : null}
      </div>

      {problem ? (
        <InlineStatus tone="error" role="alert">
          {problem}
        </InlineStatus>
      ) : null}
      {why ? <TrustedNote>{why}</TrustedNote> : null}

      <Button type="submit" className="self-start" disabled={pending || !complete || why !== null}>
        {pending ? "Making…" : "Make the key"}
      </Button>
      <MyKeys />
    </form>
  );
}

/** The person's keys that are still good, each with its mode in words. Nothing is shown while it loads or when it cannot. */
function MyKeys() {
  const headingId = useId();
  const [keys, setKeys] = useState<ApiKeyView[]>([]);
  useEffect(() => {
    let live = true;
    (async () => {
      try {
        const { data } = await api.listMyApiKeys({});
        if (live && data && Array.isArray(data.keys)) setKeys(data.keys);
      } catch {
        // the list is a convenience: the form works without it
      }
    })();
    return () => {
      live = false;
    };
  }, []);
  if (keys.length === 0) return null;
  return (
    <section data-slot="api-key-list" aria-labelledby={headingId} className="flex flex-col gap-1">
      <h4 id={headingId} className="text-sm font-medium">
        Your keys
      </h4>
      <ul className="flex flex-col gap-1.5">
        {keys.map((k) => (
          <li key={k.id} data-key={k.id} className="text-[0.8125rem] [overflow-wrap:anywhere]">
            <strong>{k.name}</strong> <span className="font-mono text-xs">…{k.last4}</span>
            <br />
            <span data-slot="key-mode" className="text-xs text-muted-foreground">
              {rolesModeWords(k.rolesMode)}. Ends {k.expiresAt.slice(0, 10)}.
            </span>
          </li>
        ))}
      </ul>
    </section>
  );
}
