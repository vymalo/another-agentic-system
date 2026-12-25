"use client";

import { type ReactNode, useId, useState } from "react";
import { Input } from "@/components/ui/input";
import type { Option } from "@/features/chat/lib/questions/set";
import { TEXT_LIMIT } from "@/features/chat/lib/questions/set";
import type { FieldProps } from "./field-props";

/** A client adds a search field past this many options (docs/api/questions-v1.md, section 3). */
const SEARCH_FROM = 8;

const TILE =
  "relative flex min-h-11 gap-3 rounded-lg border bg-background px-3 py-2.5 text-sm transition-colors " +
  "has-[:checked]:border-brand has-[:checked]:bg-brand/5 " +
  "has-[:focus-visible]:ring-3 has-[:focus-visible]:ring-ring/50";
const CONTROL = "mt-0.5 size-4 shrink-0 accent-brand";

/** One option: the whole tile is the click target (the label's `::after` covers it). */
function Tile({
  type,
  name,
  checked,
  onChange,
  label,
  note,
  code,
  mark,
}: {
  type: "radio" | "checkbox";
  name: string;
  checked: boolean;
  onChange: () => void;
  label: string;
  note?: string | undefined;
  code?: string | undefined;
  mark?: string | undefined;
}): ReactNode {
  const id = useId();
  const describedBy = [note ? `${id}-d` : "", code ? `${id}-c` : ""].filter(Boolean).join(" ");
  return (
    <li data-slot="question-option" className={TILE}>
      <input
        id={id}
        type={type}
        name={name}
        checked={checked}
        onChange={onChange}
        aria-describedby={describedBy || undefined}
        className={CONTROL}
      />
      <span className="flex min-w-0 flex-col gap-0.5">
        <label
          htmlFor={id}
          className="font-medium [overflow-wrap:anywhere] after:absolute after:inset-0 after:content-['']"
        >
          {label}
          {mark ? (
            <span className="ms-2 rounded-sm bg-brand/10 px-1.5 py-0.5 text-xs font-normal text-brand">
              {mark}
            </span>
          ) : null}
        </label>
        {note ? (
          <span id={`${id}-d`} className="text-xs text-muted-foreground [overflow-wrap:anywhere]">
            {note}
          </span>
        ) : null}
        {code ? (
          // it wraps and never scrolls: the whole tile stays the click target
          <code
            id={`${id}-c`}
            data-slot="question-option-code"
            className="mt-1 block rounded-md bg-muted px-2 py-1.5 font-mono text-xs whitespace-pre-wrap [overflow-wrap:anywhere]"
          >
            {code}
          </code>
        ) : null}
      </span>
    </li>
  );
}

/**
 * A `single` or `multiple` question: the options as radio buttons or check boxes, and Other beside them (always offered).
 * The recommended option is marked in words. Past 8 options a search field narrows the list; what is chosen stays shown.
 */
export function ChoiceField({
  question,
  draft,
  onChange,
  invalid,
}: FieldProps<"single" | "multiple">): ReactNode {
  const name = useId();
  const otherId = useId();
  const [query, setQuery] = useState("");
  const single = question.kind === "single";
  const type = single ? "radio" : "checkbox";
  const needle = query.trim().toLowerCase();
  const shown = (o: Option) =>
    needle === "" || draft.choices.includes(o.id) || o.label.toLowerCase().includes(needle);
  const toggle = (id: string) =>
    onChange({
      choices: single
        ? [id]
        : draft.choices.includes(id)
          ? draft.choices.filter((c) => c !== id)
          : [...draft.choices, id],
      // one answer on a single question: choosing an option leaves Other
      ...(single ? { other: null } : {}),
    });
  const otherOn = draft.other !== null;
  return (
    <div className="flex min-w-0 flex-col gap-2">
      {question.options.length > SEARCH_FROM ? (
        <Input
          type="search"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          aria-label={`Search the options of ${question.prompt}`}
          placeholder="Search the options"
        />
      ) : null}
      <ul aria-label={question.prompt} className="flex flex-col gap-2">
        {question.options.filter(shown).map((o) => (
          <Tile
            key={o.id}
            type={type}
            name={name}
            checked={draft.choices.includes(o.id)}
            onChange={() => toggle(o.id)}
            label={o.label}
            note={o.description}
            code={o.code}
            mark={o.recommended ? "Recommended" : undefined}
          />
        ))}
        <Tile
          type={type}
          name={name}
          checked={otherOn}
          onChange={() =>
            onChange({
              other: otherOn ? null : "",
              ...(single && !otherOn ? { choices: [] } : {}),
            })
          }
          label="Other"
        />
      </ul>
      {otherOn ? (
        <Input
          id={otherId}
          value={draft.other ?? ""}
          onChange={(e) => onChange({ other: e.target.value })}
          maxLength={TEXT_LIMIT}
          aria-label={`Your own answer to ${question.prompt}`}
          placeholder="Write your own answer"
          aria-invalid={invalid || undefined}
        />
      ) : null}
    </div>
  );
}
