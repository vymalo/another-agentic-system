"use client";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import type { EditField, Form } from "../lib/kinds";
import { getAt, rowsOf, setAt } from "./form";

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
  messages,
  onChange,
}: {
  id: string;
  item: EditField;
  object: unknown;
  messages: string[];
  onChange: (value: unknown) => void;
}) {
  const value = getAt(object, item.key);
  const described = messages.length > 0 ? `${id}-error` : undefined;
  const common = {
    id,
    "aria-describedby": described,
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
      ) : (
        <Scalar {...common} field={item} value={value} onChange={change} />
      )}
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

/** A `group` of items, or a `list` of rows of them. What no item draws is left as it is. */
export function Items({
  id,
  field,
  value,
  errors,
  onChange,
}: {
  id: string;
  field: EditField;
  value: unknown;
  errors: string[];
  onChange: (value: unknown) => void;
}) {
  const { items = [], key, row = "row" } = field;
  const grid = "grid gap-2 sm:grid-cols-2";
  const at = (prefix: string) => errors.filter((m) => m.startsWith(`${prefix}: `));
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
  const rows = rowsOf(value);
  return (
    <div className="flex flex-col gap-3">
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
              onClick={() => onChange(rows.filter((_, j) => j !== i))}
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
        onClick={() => onChange([...rows, structuredClone(field.blank ?? {})])}
      >
        Add {row}
      </Button>
    </div>
  );
}
