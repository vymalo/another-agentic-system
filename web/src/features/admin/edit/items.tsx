"use client";

import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import type { EditField, Form } from "../lib/kinds";
import { AddressText } from "./address-text";
import { useFocusAfterRemove } from "./focus";
import { entriesOf, getAt, rowsOf, setAt, withMember } from "./form";

type ControlProps = {
  id: string;
  "aria-describedby": string | undefined;
  "aria-invalid": boolean | undefined;
};

/** A number or one of a set of values. Emptied, an optional one is not sent. */
export function Scalar({
  field,
  value,
  onChange,
  ...common
}: ControlProps & { field: EditField; value: unknown; onChange: (value: unknown) => void }) {
  if (field.type === "number") {
    return (
      <Input
        {...common}
        type="number"
        step={1}
        value={typeof value === "number" ? value : ""}
        onChange={(event) =>
          onChange(event.target.value === "" ? undefined : Number(event.target.value))
        }
      />
    );
  }
  const current = typeof value === "string" ? value : "";
  const options = field.options ?? [];
  const other = current !== "" && !options.some(([v]) => v === current);
  return (
    <NativeSelect
      {...common}
      className="w-full"
      value={current}
      onChange={(event) => onChange(event.target.value || undefined)}
    >
      {field.required ? null : <NativeSelectOption value="">None</NativeSelectOption>}
      {options.map(([v, words]) => (
        <NativeSelectOption key={v} value={v}>
          {words}
        </NativeSelectOption>
      ))}
      {other ? <NativeSelectOption value={current}>{current}</NativeSelectOption> : null}
    </NativeSelect>
  );
}

/** The items of one object: a `group`, or a row of a `list`. */
function Item({
  id,
  item,
  object,
  loaded,
  messages,
  onChange,
}: {
  id: string;
  item: EditField;
  object: unknown;
  /** The same object as it was read: an address with hidden parts is told from a typed one by it. */
  loaded?: unknown;
  messages: string[];
  onChange: (value: unknown) => void;
}) {
  const value = getAt(object, item.key);
  const described = messages.length > 0 ? `${id}-error` : undefined;
  const hinted = item.hint ? `${id}-hint` : undefined;
  const common = {
    id,
    "aria-describedby": [described, hinted].filter(Boolean).join(" ") || undefined,
    "aria-invalid": described ? true : undefined,
  };
  // a member the object needs stays when emptied, so that the API names it
  const change = (next: unknown) =>
    onChange(next === undefined && item.required ? (item.type === "number" ? 0 : "") : next);
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <label htmlFor={id} className="text-sm">
        {item.label}
      </label>
      {item.type === "flag" ? (
        <input
          {...common}
          type="checkbox"
          className="size-4 self-start"
          checked={value === true}
          onChange={(event) => change(event.target.checked)}
        />
      ) : item.type === "text" ? (
        <Input
          {...common}
          spellCheck={false}
          autoComplete="off"
          value={String(value ?? "")}
          onChange={(event) => change(event.target.value || undefined)}
        />
      ) : item.type === "url" ? (
        <AddressText
          id={id}
          value={value as string | undefined}
          before={getAt(loaded, item.key) as string | undefined}
          required={item.required}
          describedBy={common["aria-describedby"]}
          invalid={common["aria-invalid"]}
          onChange={change}
        />
      ) : item.type === "lines" ? (
        <textarea
          {...common}
          className="min-h-16 w-full rounded-md border bg-transparent px-3 py-2 text-sm"
          spellCheck={false}
          value={Array.isArray(value) ? value.join("\n") : ""}
          onChange={(event) =>
            change(event.target.value === "" ? undefined : event.target.value.split("\n"))
          }
        />
      ) : (
        <Scalar {...common} field={item} value={value} onChange={change} />
      )}
      {hinted ? (
        <p id={hinted} className="text-xs text-muted-foreground">
          {item.hint}
        </p>
      ) : null}
      {described ? (
        <ul id={described} className="text-sm text-destructive">
          {messages.map((message) => (
            <li key={message} className="break-words">
              {message.slice(message.indexOf(": ") + 2)}
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}

/** A name of a server in a `map`, as the Platform API takes it. */
const ENTRY_NAME = /^[a-z][a-z0-9-]{0,30}$/;

export const BAD_ENTRY_LINE =
  "Use a new name of at most 31 lower-case letters, digits and `-`, starting with a letter.";

/** A `group` of items, a `list` of rows of them, or a `map` of them by name. What no item draws is left as it is. */
export function Items({
  id,
  field,
  value,
  loaded,
  errors,
  onChange,
}: {
  id: string;
  field: EditField;
  value: unknown;
  loaded?: unknown;
  errors: string[];
  onChange: (value: unknown) => void;
}) {
  const { items = [], key, row = "row" } = field;
  const grid = "grid gap-2 sm:grid-cols-2";
  const at = (prefix: string) => errors.filter((m) => m.startsWith(`${prefix}: `));
  // a message about one of an item's lines is the item's
  const atItem = (prefix: string) =>
    errors.filter((m) => m.startsWith(`${prefix}: `) || m.startsWith(`${prefix}[`));
  const [list, removed] = useFocusAfterRemove();
  const [name, setName] = useState("");
  const [bad, setBad] = useState(false);
  if (field.type === "group") {
    return (
      <div className={grid}>
        {items.map((item) => (
          <Item
            key={item.key}
            id={`${id}-${item.key}`}
            item={item}
            object={value}
            messages={at(`${key}.${item.key}`)}
            onChange={(next) => onChange(setAt(value, item.key, next))}
          />
        ))}
      </div>
    );
  }
  if (field.type === "map") {
    const all = (value ?? {}) as Record<string, unknown>;
    const add = () => {
      const made = name.trim();
      const ok = ENTRY_NAME.test(made) && !Object.hasOwn(all, made);
      setBad(!ok);
      if (!ok) return;
      onChange({ ...all, [made]: structuredClone(field.blank ?? {}) });
      setName("");
    };
    return (
      <div ref={list} className="flex flex-col gap-3">
        {entriesOf(value).map(([entry, object], i) => (
          <fieldset key={entry} className="flex min-w-0 flex-col gap-2 rounded-lg border p-3">
            <legend className="px-1 text-sm break-all">
              {row} {entry}
            </legend>
            {at(`${key}[${entry}]`).map((message) => (
              <p key={message} className="text-sm break-words text-destructive">
                {message.slice(message.indexOf(": ") + 2)}
              </p>
            ))}
            <div className={grid}>
              {items.map((item) => (
                <Item
                  key={item.key}
                  id={`${id}-${entry}-${item.key}`}
                  item={item}
                  object={object}
                  loaded={(loaded as Record<string, unknown> | undefined)?.[entry]}
                  messages={atItem(`${key}[${entry}].${item.key}`)}
                  onChange={(next) =>
                    onChange({ ...all, [entry]: setAt(object, item.key, next) ?? {} })
                  }
                />
              ))}
            </div>
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="self-start"
              data-remove
              onClick={() => {
                removed(i);
                onChange(withMember(all, entry, undefined));
              }}
            >
              Remove {row} {entry}
            </Button>
          </fieldset>
        ))}
        <div className="flex flex-wrap items-end gap-2">
          <div className="flex min-w-0 flex-1 flex-col gap-1 text-sm">
            <label htmlFor={`${id}-new`}>New {row} name</label>
            <Input
              id={`${id}-new`}
              value={name}
              autoComplete="off"
              spellCheck={false}
              aria-describedby={bad ? `${id}-bad` : undefined}
              aria-invalid={bad ? true : undefined}
              onChange={(event) => setName(event.target.value)}
              onKeyDown={(event) => {
                // Enter adds the entry: it does not save the form
                if (event.key !== "Enter") return;
                event.preventDefault();
                add();
              }}
            />
          </div>
          <Button type="button" variant="outline" data-add onClick={add}>
            Add {row}
          </Button>
        </div>
        {bad ? (
          <p id={`${id}-bad`} role="alert" className="text-sm text-destructive">
            {BAD_ENTRY_LINE}
          </p>
        ) : null}
      </div>
    );
  }
  const rows = rowsOf(value);
  return (
    <div ref={list} className="flex flex-col gap-3">
      {rows.map((object, i) => {
        const name = `${row} ${String(object.name || i + 1)}`;
        return (
          // biome-ignore lint/suspicious/noArrayIndexKey: controls hold no state, and a name changes as it is typed
          <fieldset key={i} className="flex min-w-0 flex-col gap-2 rounded-lg border p-3">
            <legend className="px-1 text-sm break-all">{name}</legend>
            {at(`${key}[${object.name}]`).map((message) => (
              <p key={message} className="text-sm break-words text-destructive">
                {message.slice(message.indexOf(": ") + 2)}
              </p>
            ))}
            <div className={grid}>
              {items.map((item) => (
                <Item
                  key={item.key}
                  id={`${id}-${i}-${item.key}`}
                  item={item}
                  object={object}
                  messages={at(`${key}[${object.name}].${item.key}`)}
                  onChange={(next) =>
                    onChange(rows.map((r, j) => (j === i ? (setAt(r, item.key, next) as Form) : r)))
                  }
                />
              ))}
            </div>
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="self-start"
              data-remove
              onClick={() => {
                removed(i);
                onChange(rows.filter((_, j) => j !== i));
              }}
            >
              Remove {name}
            </Button>
          </fieldset>
        );
      })}
      <Button
        type="button"
        variant="outline"
        size="sm"
        className="self-start"
        data-add
        onClick={() => onChange([...rows, structuredClone(field.blank ?? {})])}
      >
        Add {row}
      </Button>
    </div>
  );
}
