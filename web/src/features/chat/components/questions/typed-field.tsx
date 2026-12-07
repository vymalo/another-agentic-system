"use client";

import type { ReactNode } from "react";
import { Input } from "@/components/ui/input";
import type { FieldProps } from "./field-props";

const TEXTAREA =
  "min-h-24 w-full min-w-0 rounded-md border border-input bg-transparent px-2.5 py-1.5 text-base shadow-xs outline-none " +
  "placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 " +
  "aria-invalid:border-destructive aria-invalid:ring-3 aria-invalid:ring-destructive/20 md:text-sm dark:bg-input/30";

/** A `text` question: one line, or a box when the question says `multiline`. */
export function TextField({
  question,
  draft,
  onChange,
  invalid,
  describedBy,
}: FieldProps<"text">): ReactNode {
  const props = {
    value: draft.text,
    onChange: (e: { target: { value: string } }) => onChange({ text: e.target.value }),
    "aria-label": question.prompt,
    "aria-invalid": invalid || undefined,
    "aria-describedby": describedBy,
  };
  return question.multiline ? (
    <textarea {...props} rows={4} className={TEXTAREA} />
  ) : (
    <Input {...props} />
  );
}

/** A `number` question: a decimal typed as text, so that `12.5` stays exact; the unit follows the box. */
export function NumberField({
  question,
  draft,
  onChange,
  invalid,
  describedBy,
}: FieldProps<"number">): ReactNode {
  return (
    <div className="flex items-center gap-2">
      <Input
        inputMode="decimal"
        value={draft.text}
        onChange={(e) => onChange({ text: e.target.value })}
        aria-label={question.prompt}
        aria-invalid={invalid || undefined}
        aria-describedby={describedBy}
        className="max-w-48"
      />
      {question.unit ? (
        <span className="text-sm text-muted-foreground">{question.unit}</span>
      ) : null}
    </div>
  );
}

/** A `date` question: a calendar day with no time and no zone. */
export function DateField({
  question,
  draft,
  onChange,
  invalid,
  describedBy,
}: FieldProps<"date">): ReactNode {
  return (
    <Input
      type="date"
      value={draft.text}
      min={question.min}
      max={question.max}
      onChange={(e) => onChange({ text: e.target.value })}
      aria-label={question.prompt}
      aria-invalid={invalid || undefined}
      aria-describedby={describedBy}
      className="max-w-48"
    />
  );
}
