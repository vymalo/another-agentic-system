"use client";

import { type ReactNode, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { type EditField, type Form, isImageRef, safeUrl } from "../lib/kinds";
import { claims, hasHiddenParts, heldBy, linesOf, memberOf, withLines } from "./form";
import { Headers } from "./headers";
import { Items, Scalar } from "./items";
import { SecretPicker } from "./secret-picker";

export const HIDDEN_IMAGE_LINE =
  "The image address is not shown here. It is saved as it is unless you replace it.";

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
const isKeptHidden = (value: unknown, before: unknown) => value === before && hasHiddenParts(value);

const textOf = (address: unknown) => (address as { value?: unknown } | undefined)?.value;

const isKeptImage = (value: unknown, before: unknown) =>
  value === before && !isImageRef(value ?? "");

/** Whether the row draws words or a set of controls where its one control would be: a label then names nothing. */
function drawsWords({ field, form, loaded, mayPick }: Props): boolean {
  if (["headers", "group", "list"].includes(field.type)) return true;
  if (field.type === "image") {
    return isKeptImage(heldBy(field, form[field.key]), heldBy(field, loaded[field.key]));
  }
  if (field.type === "secret") return !mayPick;
  if (field.type === "url") return isKeptHidden(form[field.key], loaded[field.key]);
  return (
    field.type === "address" && isKeptHidden(textOf(form[field.key]), textOf(loaded[field.key]))
  );
}

export const fieldId = (key: string) => `edit-${key}`;

/** An address in a box, or, while it is the loaded one with hidden parts, in words with a way to replace it whole. */
function AddressText({
  id,
  value,
  before,
  required,
  describedBy,
  onChange,
}: {
  id: string;
  value: string | undefined;
  before: string | undefined;
  required: boolean | undefined;
  describedBy: string | undefined;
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
      aria-invalid={describedBy ? true : undefined}
      value={value ?? ""}
      onChange={(event) => onChange(event.target.value)}
    />
  );
}

function Address({ field, form, loaded, mayPick, onChange, describedBy }: Props & Described) {
  const id = fieldId(field.key);
  const address = (form[field.key] ?? {}) as { value?: string; secret?: unknown };
  const before = (loaded[field.key] ?? {}) as { value?: string };
  const bySecret = address.secret !== undefined;
  // what was typed or loaded in the other way of saying it, so that switching back and forth loses nothing
  const [other, setOther] = useState<unknown>();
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
      ) : (
        <AddressText
          id={id}
          value={address.value}
          before={before.value}
          required={field.required}
          describedBy={describedBy}
          onChange={(value) => onChange({ value })}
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
  if (field.type === "url") {
    return (
      <AddressText
        id={id}
        value={form[field.key] as string | undefined}
        before={props.loaded[field.key] as string | undefined}
        required={field.required}
        describedBy={describedBy}
        onChange={onChange}
      />
    );
  }
  if (field.type === "headers") {
    return (
      <Headers
        id={id}
        value={form[field.key]}
        mayPick={mayPick}
        errors={props.errors}
        onChange={onChange}
      />
    );
  }
  if (field.type === "group" || field.type === "list") {
    return (
      <Items
        id={id}
        field={field}
        value={form[field.key]}
        errors={props.errors}
        onChange={onChange}
      />
    );
  }
  const value = heldBy(field, form[field.key]);
  const change = (next: unknown) => onChange(memberOf(field, form[field.key], next));
  if (field.type === "image") {
    const before = heldBy(field, props.loaded[field.key]);
    if (isKeptImage(value, before)) {
      return (
        <div className="flex flex-col items-start gap-1 text-sm">
          <p className="text-muted-foreground">{HIDDEN_IMAGE_LINE}</p>
          <Button
            type="button"
            variant="outline"
            size="sm"
            aria-describedby={describedBy}
            onClick={() => change("")}
          >
            Replace the image
          </Button>
        </div>
      );
    }
    return (
      <Input
        {...common}
        autoComplete="off"
        spellCheck={false}
        value={String(value ?? "")}
        // emptied, the member goes: the operator's default image applies
        onChange={(event) => change(event.target.value || undefined)}
      />
    );
  }
  if (field.type === "flag") {
    return (
      <div className="flex flex-col gap-1">
        <input
          {...common}
          type="checkbox"
          className="size-4 self-start"
          checked={value === true}
          onChange={(event) => change(event.target.checked)}
        />
        {field.offNote && value !== true ? (
          <p className="text-sm text-foreground font-medium">{field.offNote}</p>
        ) : null}
      </div>
    );
  }
  if (field.type === "number" || field.type === "select") {
    return <Scalar {...common} field={field} value={value} onChange={change} />;
  }
  if (field.type === "lines") {
    const lines = linesOf(field, form[field.key]);
    return (
      <textarea
        {...common}
        className={area}
        spellCheck={false}
        value={lines.join("\n")}
        onChange={(event) =>
          onChange(
            withLines(
              field,
              form[field.key],
              event.target.value === "" ? [] : event.target.value.split("\n"),
            ),
          )
        }
      />
    );
  }
  return (
    <Input
      {...common}
      required={field.required}
      value={String(value ?? "")}
      onChange={(event) =>
        change(field.wrap && event.target.value === "" ? undefined : event.target.value)
      }
    />
  );
}

/** One field: its name, its control, its hint and the API's messages about it. */
export function FieldRow(props: Props & { extra?: ReactNode }) {
  const { field, errors, form } = props;
  const id = fieldId(field.key);
  // a label only where there is a control it can name
  const Name = drawsWords(props) ? "p" : "label";
  // a row's or item's messages are drawn there
  const claimed = claims(field, form[field.key]);
  const messages = errors.filter((m) => !claimed.some((c) => m.startsWith(c)));
  const described = messages.length > 0 ? `${id}-error` : undefined;
  return (
    <div className="flex flex-col gap-1.5">
      <Name className="text-sm font-medium" {...(Name === "label" ? { htmlFor: id } : {})}>
        {field.label}
      </Name>
      <Control {...props} describedBy={described} />
      {field.hint ? <p className="text-xs text-muted-foreground">{field.hint}</p> : null}
      {described ? (
        <ul id={described} className="text-sm text-destructive">
          {messages.map((message) => (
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
