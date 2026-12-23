"use client";

import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import type { Form } from "../lib/kinds";
import { type Header, headersOf, isScheme, pickOf, withMember } from "./form";
import { NO_PICK_LINE, SecretPicker } from "./secret-picker";

export const HIDDEN_PREFIX_LINE = "A prefix that is not shown. It is kept unless you replace it.";
export const BAD_HEADER_LINE = "A header name has no spaces or colons, and is named once.";
const SCHEMES = ["Bearer ", "Basic ", "Token "];
const TOKEN = /^[!#$%&'*+.^_`|~0-9A-Za-z-]+$/;

/** The header of `form` an API message is about, if it is one that has a row. */
export const aboutHeader = (form: Form, message: string): string | undefined =>
  headersOf(form.headers)
    .map(([name]) => name)
    .find((name) => message.startsWith(`headers[${name}]`));

const rowMessage = (message: string) => message.slice(message.indexOf(": ") + 2);

/**
 * Request headers by name. A value is only ever a Secret key, picked by name, behind an authentication scheme chosen
 * from a list: there is no box a token could be typed into. A name is fixed once its row is added.
 */
export function Headers({
  id,
  value,
  mayPick,
  errors,
  onChange,
}: {
  id: string;
  value: unknown;
  mayPick: boolean;
  errors: string[];
  onChange: (value: Record<string, Header>) => void;
}) {
  const [name, setName] = useState("");
  const [bad, setBad] = useState(false);
  const rows = headersOf(value);
  const all = Object.fromEntries(rows);

  const add = () => {
    const typed = name.trim();
    if (!typed) return;
    const taken = rows.some(([n]) => n.toLowerCase() === typed.toLowerCase());
    if (taken || !TOKEN.test(typed)) return setBad(true);
    setBad(false);
    setName("");
    onChange({ ...all, [typed]: { prefix: null, secret: { secret: "", key: "" } } });
  };

  if (!mayPick) {
    return (
      <p id={id} className="text-sm text-muted-foreground">
        {rows.length === 0 ? "None. " : null}
        {NO_PICK_LINE}
      </p>
    );
  }
  return (
    <div className="flex flex-col gap-3">
      {rows.map(([header, { prefix, secret }]) => {
        const at = `${id}-${header}`;
        const mine = errors.filter((m) => m.startsWith(`headers[${header}]`));
        const described = mine.length > 0 ? `${at}-error` : undefined;
        const hidden = Boolean(prefix) && !isScheme(prefix);
        const schemes =
          prefix && !hidden && !SCHEMES.includes(prefix) ? [...SCHEMES, prefix] : SCHEMES;
        const set = (next: Header) => onChange({ ...all, [header]: next });
        return (
          <fieldset key={header} className="flex min-w-0 flex-col gap-2 rounded-lg border p-3">
            <legend className="px-1 font-mono text-sm break-all">{header}</legend>
            <label htmlFor={`${at}-prefix`} className="text-sm">
              Scheme before the secret for {header}
            </label>
            <NativeSelect
              id={`${at}-prefix`}
              className="w-full"
              value={hidden ? "kept" : (prefix ?? "")}
              onChange={(event) => set({ prefix: event.target.value || null, secret })}
            >
              {hidden ? (
                <NativeSelectOption value="kept">Kept, not shown</NativeSelectOption>
              ) : null}
              <NativeSelectOption value="">None</NativeSelectOption>
              {schemes.map((scheme) => (
                <NativeSelectOption key={scheme} value={scheme}>
                  {scheme.trim()}
                </NativeSelectOption>
              ))}
            </NativeSelect>
            {hidden ? <p className="text-sm text-muted-foreground">{HIDDEN_PREFIX_LINE}</p> : null}
            <label htmlFor={`${at}-secret`} className="text-sm">
              Secret key for {header}
            </label>
            <SecretPicker
              id={`${at}-secret`}
              value={pickOf(secret)}
              optional={false}
              mayPick={mayPick}
              describedBy={described}
              onChange={(pick) => set({ prefix, secret: pick ?? { secret: "", key: "" } })}
            />
            {described ? (
              <ul id={described} className="text-sm text-destructive">
                {mine.map((message) => (
                  <li key={message} className="break-words">
                    {rowMessage(message)}
                  </li>
                ))}
              </ul>
            ) : null}
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="self-start"
              onClick={() => onChange(withMember(all, header, undefined) as Record<string, Header>)}
            >
              Remove {header}
            </Button>
          </fieldset>
        );
      })}
      <div className="flex flex-wrap items-end gap-2">
        <div className="flex min-w-0 flex-1 flex-col gap-1 text-sm">
          <label htmlFor={`${id}-new`}>New header name</label>
          <Input
            id={`${id}-new`}
            value={name}
            autoComplete="off"
            spellCheck={false}
            aria-describedby={bad ? `${id}-bad` : undefined}
            aria-invalid={bad ? true : undefined}
            onChange={(event) => setName(event.target.value)}
            onKeyDown={(event) => {
              // Enter adds the header: it does not save the form
              if (event.key !== "Enter") return;
              event.preventDefault();
              add();
            }}
          />
        </div>
        <Button type="button" variant="outline" onClick={add}>
          Add header
        </Button>
      </div>
      {bad ? (
        <p id={`${id}-bad`} role="alert" className="text-sm text-destructive">
          {BAD_HEADER_LINE}
        </p>
      ) : null}
    </div>
  );
}
