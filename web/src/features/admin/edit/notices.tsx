"use client";

import Link from "next/link";
import { useEffect, useRef } from "react";
import { Button } from "@/components/ui/button";
import { openSignIn } from "@/lib/api/session";
import type { EditField, Form } from "../lib/kinds";
import { NOT_SENT, type Refusal, say } from "./form";

const box = "flex flex-col gap-2 rounded-xl border p-3 text-sm outline-none";

/** Why a save did not happen. It takes the focus, so that it is read where the person is. */
export function RefusalSummary({ refusal }: { refusal: Refusal }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (refusal) ref.current?.focus();
  }, [refusal]);
  return (
    <div ref={ref} tabIndex={-1} role="alert" className={`${box} border-destructive/50`}>
      <p className="font-medium">{NOT_SENT}</p>
      <p className="break-words">{refusal.line}</p>
      {refusal.rest.length > 0 ? (
        <ul className="list-disc ps-5">
          {refusal.rest.map((message) => (
            <li key={message} className="break-words">
              {message}
            </li>
          ))}
        </ul>
      ) : null}
      {refusal.agents.length > 0 ? (
        <ul className="flex flex-wrap gap-x-3">
          {refusal.agents.map((name) => (
            <li key={name}>
              <Link href={`/admin/agent?name=${encodeURIComponent(name)}`} prefetch={false}>
                {name}
              </Link>
            </li>
          ))}
        </ul>
      ) : null}
      {refusal.signIn ? (
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="self-start"
          onClick={() => openSignIn()}
        >
          Sign in
        </Button>
      ) : null}
    </div>
  );
}

export const CHANGED_LINE = "It changed while you were editing. Nothing was saved or overwritten.";
export const STATUS_ONLY_LINE =
  "Only its status changed; what it says did not. Your changes are as you left them: save again.";
export const GONE_READ_ONLY_LINE =
  "It can no longer be changed here. Your changes are still shown; copy what you need.";

/** After a 412: the person loads the new version when they are ready to. */
export function Stale({ onLoad, busy }: { onLoad: () => void; busy: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => ref.current?.focus(), []);
  return (
    <div ref={ref} tabIndex={-1} role="alert" className={`${box} border-warning/60`}>
      <p>{CHANGED_LINE}</p>
      <Button
        type="button"
        variant="outline"
        size="sm"
        className="self-start"
        disabled={busy}
        onClick={onLoad}
      >
        Load the new version and keep my changes
      </Button>
    </div>
  );
}

export type Loaded = {
  /** Their version, as it was read after the 412. */
  theirs: Form;
  conflicts: string[];
  taken: string[];
};

/** What the new version changed, field by field. Where both changed one, the person chooses which to save. */
export function Conflicts({
  merged,
  draft,
  fields,
  onChoose,
}: {
  merged: Loaded & { mine: Form };
  draft: Form;
  fields: readonly EditField[];
  onChoose: (key: string, value: unknown) => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => ref.current?.focus(), []);
  const field = (key: string) => fields.find((f) => f.key === key);
  const name = (key: string) => field(key)?.label ?? key;
  return (
    <div ref={ref} tabIndex={-1} role="status" className={`${box} border-warning/60`}>
      <p className="font-medium">The new version is loaded. Your changes are kept.</p>
      {merged.taken.length > 0 ? (
        <p>Changed by someone else: {merged.taken.map(name).join(", ")}.</p>
      ) : null}
      {merged.conflicts.map((key) => (
        <fieldset key={key} className="flex flex-col gap-1">
          <legend className="font-medium">{name(key)}: you both changed it</legend>
          {[
            { label: "Keep mine", value: merged.mine[key] },
            { label: "Take theirs", value: merged.theirs[key] },
          ].map((choice, i) => (
            <label key={choice.label} className="flex items-start gap-1.5">
              <input
                type="radio"
                className="mt-1"
                name={`conflict-${key}`}
                checked={
                  i === 0 ? draft[key] !== merged.theirs[key] : draft[key] === merged.theirs[key]
                }
                onChange={() => onChoose(key, choice.value)}
              />
              <span className="min-w-0 break-all">
                {choice.label}: {say(field(key), choice.value)}
              </span>
            </label>
          ))}
        </fieldset>
      ))}
    </div>
  );
}
