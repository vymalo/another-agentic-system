"use client";

import { type ReactNode, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { type EditField, type Form, safeUrl } from "../lib/kinds";
import { hasHiddenParts } from "./form";
import { SecretPicker } from "./secret-picker";

export const HIDDEN_LINE =
  "The address has parts that are not shown here. It is saved as it is unless you replace it.";

const area =
  "min-h-24 w-full rounded-md border border-input bg-transparent px-2.5 py-1.5 font-mono text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 aria-invalid:border-destructive dark:bg-input/30";

type Props = {
  field: EditField;
  form: Form;
  /** The form as it was read. */
  loaded: Form;
  mayPick: boolean;
  errors: string[];
  onChange: (value: unknown) => void;
};

/** The address is the one that was read, and parts of it may be a credential: it is not put in a control. */
const isKeptHidden = (address: unknown, before: unknown) => {
  const { value, secret } = (address ?? {}) as { value?: unknown; secret?: unknown };
  return (
    secret === undefined &&
    value === (before as { value?: unknown } | undefined)?.value &&
    hasHiddenParts(value)
  );
};

export const fieldId = (key: string) => `edit-${key}`;

function Address({ field, form, loaded, mayPick, onChange, describedBy }: Props & Described) {
  const id = fieldId(field.key);
  const address = (form[field.key] ?? {}) as { value?: string; secret?: unknown };
  const before = (loaded[field.key] ?? {}) as { value?: string };
  const bySecret = address.secret !== undefined;
  // what was typed or loaded in the other way of saying it, so that switching back and forth loses nothing
  const [other, setOther] = useState<unknown>();
  const hidden = isKeptHidden(address, before);
  const change = (secret: boolean) => {
    if (secret === bySecret) return;
    setOther(address);
    const start = secret
      ? { secret: { secret: "", key: "" } }
      : { value: before.value === undefined ? "" : before.value };
    onChange(other ?? start);
  };
  // with no permission to pick, the way the address is said cannot change either: a Secret stays as it is
  return (
    <div className="flex flex-col gap-2">
      {mayPick ? (
        <fieldset className="flex gap-4 text-sm">
          <legend className="sr-only">How the {field.label} is given</legend>
          {[
            [false, "Address"],
            [true, "From a Secret"],
          ].map(([secret, label]) => (
            <label key={String(label)} className="flex items-center gap-1.5">
              <input
                type="radio"
                name={`${id}-how`}
                checked={bySecret === secret}
                onChange={() => change(secret as boolean)}
              />
              {label}
            </label>
          ))}
        </fieldset>
      ) : null}
      {bySecret ? (
        <SecretPicker
          id={id}
          value={address.secret}
          optional={false}
          mayPick={mayPick}
          describedBy={describedBy}
          onChange={(pick) => onChange({ secret: pick ?? { secret: "", key: "" } })}
        />
      ) : hidden ? (
        <div className="flex flex-col items-start gap-1 text-sm">
          <p className="break-all font-mono">{safeUrl(before.value)}</p>
          <p className="text-muted-foreground">{HIDDEN_LINE}</p>
          <Button
            type="button"
            variant="outline"
            size="sm"
            aria-describedby={describedBy}
            onClick={() => onChange({ value: "" })}
          >
            Replace the address
          </Button>
        </div>
      ) : (
        <Input
          id={id}
          type="url"
          inputMode="url"
          autoComplete="off"
          spellCheck={false}
          required={field.required}
          aria-describedby={describedBy}
          aria-invalid={describedBy ? true : undefined}
          value={address.value ?? ""}
          onChange={(event) => onChange({ value: event.target.value })}
        />
      )}
    </div>
  );
}

type Described = { describedBy: string | undefined };

function Control(props: Props & Described) {
  const { field, form, mayPick, onChange, describedBy } = props;
  const id = fieldId(field.key);
  const invalid = props.errors.length > 0 ? true : undefined;
  const common = { id, "aria-describedby": describedBy, "aria-invalid": invalid };
  if (field.type === "address") return <Address {...props} />;
  if (field.type === "secret") {
    return (
      <SecretPicker
        id={id}
        value={form[field.key]}
        optional={!field.required}
        mayPick={mayPick}
        describedBy={describedBy}
        onChange={onChange}
      />
    );
  }
  if (field.type === "lines") {
    const lines = (form[field.key] ?? []) as string[];
    return (
      <textarea
        {...common}
        className={area}
        spellCheck={false}
        value={lines.join("\n")}
        onChange={(event) =>
          onChange(event.target.value === "" ? [] : event.target.value.split("\n"))
        }
      />
    );
  }
  return (
    <Input
      {...common}
      required={field.required}
      value={String(form[field.key] ?? "")}
      onChange={(event) => onChange(event.target.value)}
    />
  );
}

/** One field: its name, its control, its hint and the API's messages about it. */
export function FieldRow(props: Props & { extra?: ReactNode }) {
  const { field, errors, form } = props;
  const id = fieldId(field.key);
  const described = errors.length > 0 ? `${id}-error` : undefined;
  // a label only where there is a control it can name: words for a kept address or a key that cannot be picked
  const words =
    (field.type === "secret" && !props.mayPick) ||
    (field.type === "address" && isKeptHidden(form[field.key], props.loaded[field.key]));
  const Name = words ? "p" : "label";
  return (
    <div className="flex flex-col gap-1.5">
      <Name className="text-sm font-medium" {...(Name === "label" ? { htmlFor: id } : {})}>
        {field.label}
      </Name>
      <Control {...props} describedBy={described} />
      {field.hint ? <p className="text-xs text-muted-foreground">{field.hint}</p> : null}
      {described ? (
        <ul id={described} className="text-sm text-destructive">
          {errors.map((message) => (
            <li key={message} className="break-words">
              {message}
            </li>
          ))}
        </ul>
      ) : null}
      {props.extra}
    </div>
  );
}
