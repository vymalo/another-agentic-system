"use client";

import Link from "next/link";
import { useEffect, useRef } from "react";
import { Button } from "@/components/ui/button";
import { openSignIn } from "@/lib/api/session";
import type { EditField, Form } from "../lib/kinds";
import { type Refusal, say } from "./form";

const box = "flex flex-col gap-2 rounded-xl border p-3 text-sm outline-none";

const KEPT = "What you typed is still here.";
const save = {
  refused: `Not saved. ${KEPT}`,
  unsure: `It is not known whether this was saved. ${KEPT}`,
};
/** What a write that did not clearly happen is called, and why pressing again is safe. */
export const WRITE_WORDS = {
  save: {
    ...save,
    again:
      "Pressing Save again is safe: if the first one got through, you are told that it changed.",
  },
  create: {
    ...save,
    again:
      "Pressing Save again is safe: if the first one got through, you are told that the name is taken.",
  },
  suspend: {
    refused: "Not suspended.",
    unsure: "It is not known whether it was suspended.",
    again:
      "Pressing Suspend again is safe: if the first one got through, you are told that it changed.",
  },
  resume: {
    refused: "Not resumed.",
    unsure: "It is not known whether it was resumed.",
    again: "Pressing Resume again is safe.",
  },
  delete: {
    refused: "Not deleted.",
    unsure: "It is not known whether it was deleted.",
    again:
      "Pressing Delete again is safe: if the first one got through, you are told that it is not there.",
  },
};

/** Why a write did not happen, or may not have. It takes the focus, so that it is read where the person is. */
export function RefusalSummary({
  refusal,
  action = "save",
  mixed,
}: {
  refusal: Refusal;
  action?: keyof typeof WRITE_WORDS;
  /** The names in the way are not all agents: they are named, and not linked. */
  mixed?: boolean;
}) {
  const words = WRITE_WORDS[action];
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (refusal) ref.current?.focus();
  }, [refusal]);
  return (
    <div ref={ref} tabIndex={-1} role="alert" className={`${box} border-destructive/50`}>
      <p className="font-medium">{refusal.unsure ? words.unsure : words.refused}</p>
      <p className="break-words">{refusal.line}</p>
      {refusal.unsure ? <p>{words.again}</p> : null}
      {refusal.rest.length > 0 ? (
        <ul className="list-disc ps-5">
          {refusal.rest.map((message) => (
            <li key={message} className="break-words">
              {message}
            </li>
          ))}
        </ul>
      ) : null}
      {mixed && refusal.agents.length > 0 ? (
        <p className="break-words">
          Used by these agents or tool universes: {refusal.agents.join(", ")}.
        </p>
      ) : refusal.agents.length > 0 ? (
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

export const CHANGED_LINE = "It changed since you read it. This save wrote nothing.";
export const CHOOSE_LINE = "Before saving, choose what to keep for each field you both changed.";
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

export type Side = "mine" | "theirs";

export type Loaded = {
  /** Their version, as it was read after the 412, and what the person has of their own. */
  theirs: Form;
  mine: Form;
  conflicts: string[];
  taken: string[];
  /** What the person decided, by conflicting field. Nothing until they do. */
  choices: Partial<Record<string, Side>>;
};

/** What the new version changed, field by field. Where both changed one, the person chooses which to save. */
export function Conflicts({
  merged,
  fields,
  onChoose,
}: {
  merged: Loaded;
  fields: readonly EditField[];
  onChoose: (key: string, side: Side) => void;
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
          {(["mine", "theirs"] as const).map((side) => (
            <label key={side} className="flex items-start gap-1.5">
              <input
                type="radio"
                className="mt-1"
                name={`conflict-${key}`}
                checked={merged.choices[key] === side}
                onChange={() => onChoose(key, side)}
              />
              <span className="min-w-0 break-all">
                {side === "mine" ? "Keep mine" : "Take theirs"}:{" "}
                {say(field(key), merged[side][key])}
              </span>
            </label>
          ))}
        </fieldset>
      ))}
    </div>
  );
}
