"use client";

import { useList } from "@refinedev/core";
import { useState } from "react";
import { Input } from "@/components/ui/input";
import { NativeSelect, NativeSelectOption } from "@/components/ui/native-select";
import type { PlatformError } from "@/lib/platform/client";
import type { OfferedSecret } from "@/lib/platform/types";
import { pickOf } from "./form";

export const NO_PICK_LINE =
  "Choosing a Secret needs the permission platform:secrets.pick, which you do not have.";
export const NO_SECRETS_LINE = "No Secret key is offered to forms.";

type Pick = { secret: string; key: string };

/**
 * Picks a Secret key among the offered ones, by name. There is nowhere to type a value: a Secret made with
 * `dataFrom` lists no keys, so the key's **name** is typed.
 */
export function SecretPicker({
  id,
  value,
  optional,
  mayPick,
  describedBy,
  onChange,
}: {
  id: string;
  value: unknown;
  optional: boolean;
  mayPick: boolean;
  describedBy: string | undefined;
  onChange: (pick: Pick | undefined) => void;
}) {
  const pick = pickOf(value);
  const { query, result } = useList<OfferedSecret, PlatformError>({
    resource: "secret-keys",
    pagination: { mode: "off" },
    errorNotification: false,
    queryOptions: { enabled: mayPick },
  });
  const offered = mayPick ? (result.data ?? []) : [];
  const listed = offered.filter((o) => o.key !== null) as Pick[];
  const open = offered.filter((o) => o.key === null).map((o) => o.secret);
  const [typing, setTyping] = useState(false);
  const inOpen = pick !== undefined && open.includes(pick.secret);
  const current =
    pick === undefined ? "" : typing || inOpen ? `open:${pick.secret}` : JSON.stringify(pick);
  const known = listed.some((o) => o.secret === pick?.secret && o.key === pick?.key);

  if (!mayPick) {
    return (
      <div className="flex flex-col gap-1 text-sm">
        <p id={id}>{pick ? `Secret ${pick.secret}, key ${pick.key}` : "None"}</p>
        <p className="text-muted-foreground">{NO_PICK_LINE}</p>
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-2">
      <NativeSelect
        id={id}
        aria-describedby={describedBy}
        aria-invalid={describedBy ? true : undefined}
        value={current}
        className="w-full"
        onChange={(event) => {
          const chosen = event.target.value;
          const isOpen = chosen.startsWith("open:");
          setTyping(isOpen);
          if (isOpen) onChange({ secret: chosen.slice("open:".length), key: "" });
          else onChange(chosen ? (JSON.parse(chosen) as Pick) : undefined);
        }}
      >
        <NativeSelectOption value="">{optional ? "None" : "Choose a key"}</NativeSelectOption>
        {pick && !known && !inOpen && !typing ? (
          <NativeSelectOption value={JSON.stringify(pick)}>
            {pick.secret} / {pick.key} (current)
          </NativeSelectOption>
        ) : null}
        {listed.map((o) => (
          <NativeSelectOption
            key={`${o.secret}/${o.key}`}
            value={JSON.stringify({ secret: o.secret, key: o.key })}
          >
            {o.secret} / {o.key}
          </NativeSelectOption>
        ))}
        {open.map((secret) => (
          <NativeSelectOption key={secret} value={`open:${secret}`}>
            {secret} / a key you name
          </NativeSelectOption>
        ))}
      </NativeSelect>
      {current.startsWith("open:") && pick ? (
        <div className="flex flex-col gap-1 text-sm">
          <label htmlFor={`${id}-key`}>Name of the key in {pick.secret}</label>
          <Input
            id={`${id}-key`}
            value={pick.key}
            autoComplete="off"
            spellCheck={false}
            onChange={(event) => onChange({ secret: pick.secret, key: event.target.value })}
          />
        </div>
      ) : null}
      {query.isError ? (
        <p className="text-sm text-destructive" role="alert">
          The offered keys could not be read.
        </p>
      ) : null}
      {query.isSuccess && offered.length === 0 ? (
        <p className="text-sm text-muted-foreground">{NO_SECRETS_LINE}</p>
      ) : null}
    </div>
  );
}
