"use client";

import { type ReactNode, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { inside } from "../lib/agent-form";
import { type EditField, type Form, isImageRef, isKeptValue } from "../lib/kinds";
import { AddressText, isKeptHidden } from "./address-text";

import { claims, heldBy, linesOf, memberOf, withLines } from "./form";
import { Headers } from "./headers";
import { Items, Scalar } from "./items";
import { SecretPicker } from "./secret-picker";
import { isWords, SharedPick } from "./shared-pick";

export { HIDDEN_LINE } from "./address-text";
export const HIDDEN_IMAGE_LINE =
  "The image address is not shown here. It is saved as it is unless you replace it.";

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

const textOf = (address: unknown) => (address as { value?: unknown } | undefined)?.value;

const isKeptImage = (value: unknown, before: unknown) =>
  value === before && !isImageRef(value ?? "");

/** Whether the row draws words or a set of controls where its one control would be: a label then names nothing. */
function drawsWords({ field, form, loaded, mayPick }: Props): boolean {
  if (["headers", "group", "list", "map"].includes(field.type)) return true;
  if (field.type === "shared") return isWords(field, form[field.key]);
  if (field.type === "image") {
    return isKeptImage(heldBy(field, form[field.key]), heldBy(field, loaded[field.key]));
  }
  if (field.type === "secret") return !mayPick;
  if (field.type === "env") {
    const value = form[field.key];
    return (
      isKeptValue(value) || (!mayPick && (value as { secret?: unknown })?.secret !== undefined)
    );
  }
  if (field.type === "url") return isKeptHidden(form[field.key], loaded[field.key]);
  return (
    field.type === "address" && isKeptHidden(textOf(form[field.key]), textOf(loaded[field.key]))
  );
}

export const fieldId = (key: string) => `edit-${key}`;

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
          invalid={describedBy ? true : undefined}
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
  if (field.type === "shared") {
    return (
      <SharedPick
        id={id}
        field={field}
        value={form[field.key]}
        loaded={props.loaded[field.key]}
        describedBy={describedBy}
        onChange={onChange}
      />
    );
  }
  if (field.type === "env") return <EnvValue {...props} />;
  if (field.type === "file") {
    return (
      <textarea
        {...common}
        className={`${area} min-h-40`}
        spellCheck={false}
        value={String(form[field.key] ?? "")}
        onChange={(event) => onChange(event.target.value)}
      />
    );
  }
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
        invalid={invalid}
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
  if (field.type === "group" || field.type === "list" || field.type === "map") {
    return (
      <Items
        id={id}
        field={field}
        loaded={props.loaded[field.key]}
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
          onChange={(event) => {
            const off = !event.target.checked && field.absentWhenOff;
            // off again, a member that was never there goes, so that nothing is said where nothing was
            if (off && props.loaded[field.key] === undefined) onChange(undefined);
            else change(event.target.checked);
          }}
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
        // emptied, an optional member is not sent
        change(!field.required && event.target.value === "" ? undefined : event.target.value)
      }
    />
  );
}

const HIDDEN_VALUE_LINE =
  "The value is not shown here: it may be a credential. It is saved as it is unless you replace it.";

/** A variable's value: plain, or a Secret key by name. A plain value that was read is not put in a control. */
function EnvValue({ field, form, mayPick, onChange, describedBy, errors }: Props & Described) {
  const id = fieldId(field.key);
  const name = inside(field.key);
  const value = form[field.key];
  const { value: plain, secret } = (value ?? {}) as { value?: string; secret?: unknown };
  const bySecret = secret !== undefined;
  // what was there the other way of saying it, so that switching back and forth loses nothing
  const [other, setOther] = useState<unknown>();
  const change = (next: boolean) => {
    if (next === bySecret) return;
    setOther(value);
    onChange(other ?? (next ? { secret: { secret: "", key: "" } } : { value: "" }));
  };
  return (
    <div className="flex flex-col gap-2">
      {mayPick ? (
        <fieldset className="flex gap-4 text-sm">
          <legend className="sr-only">How {name} is given</legend>
          {[
            [false, "Plain value"],
            [true, "From a Secret"],
          ].map(([how, label]) => (
            <label key={String(label)} className="flex items-center gap-1.5">
              <input
                type="radio"
                name={`${id}-how`}
                checked={bySecret === how}
                onChange={() => change(how as boolean)}
              />
              {label}
            </label>
          ))}
        </fieldset>
      ) : null}
      {bySecret ? (
        <SecretPicker
          id={id}
          value={secret}
          optional={false}
          mayPick={mayPick}
          describedBy={describedBy}
          onChange={(pick) => onChange({ secret: pick ?? { secret: "", key: "" } })}
        />
      ) : isKeptValue(value) ? (
        <div className="flex flex-col items-start gap-1 text-sm">
          <p className="text-muted-foreground">{HIDDEN_VALUE_LINE}</p>
          <Button
            type="button"
            variant="outline"
            size="sm"
            aria-describedby={describedBy}
            onClick={() => onChange({ value: "" })}
          >
            Replace the value of {name}
          </Button>
        </div>
      ) : (
        <Input
          id={id}
          aria-label={`Value of ${name}`}
          aria-describedby={describedBy}
          aria-invalid={errors.length > 0 ? true : undefined}
          autoComplete="off"
          spellCheck={false}
          value={plain ?? ""}
          onChange={(event) => onChange({ value: event.target.value })}
        />
      )}
    </div>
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
      {field.type === "shared" ? (
        <p aria-live="polite" className="text-sm font-medium break-words">
          {field.note}
        </p>
      ) : null}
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
