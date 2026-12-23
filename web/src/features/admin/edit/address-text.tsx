"use client";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { safeUrl } from "../lib/kinds";
import { hasHiddenParts } from "./form";

export const HIDDEN_LINE =
  "The address has parts that are not shown here. It is saved as it is unless you replace it.";

/** The address is the one that was read, and parts of it may be a credential: it is not put in a control. */
export const isKeptHidden = (value: unknown, before: unknown) =>
  value === before && hasHiddenParts(value);

/** An address in a box, or, while it is the loaded one with hidden parts, in words with a way to replace it whole. */
export function AddressText({
  id,
  value,
  before,
  required,
  describedBy,
  invalid,
  onChange,
}: {
  id: string;
  value: string | undefined;
  before: string | undefined;
  required: boolean | undefined;
  describedBy: string | undefined;
  invalid: boolean | undefined;
  onChange: (value: string) => void;
}) {
  if (isKeptHidden(value, before)) {
    return (
      <div className="flex flex-col items-start gap-1 text-sm">
        <p className="break-all font-mono">{safeUrl(before)}</p>
        <p className="text-muted-foreground">{HIDDEN_LINE}</p>
        <Button
          type="button"
          variant="outline"
          size="sm"
          aria-describedby={describedBy}
          onClick={() => onChange("")}
        >
          Replace the address
        </Button>
      </div>
    );
  }
  return (
    <Input
      id={id}
      type="url"
      inputMode="url"
      autoComplete="off"
      spellCheck={false}
      required={required}
      aria-describedby={describedBy}
      aria-invalid={invalid}
      value={value ?? ""}
      onChange={(event) => onChange(event.target.value)}
    />
  );
}
