"use client";

import { useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { ENV_PREFIX, envKeys, FILE_PREFIX, fileKeys, inside } from "../lib/agent-form";
import type { EditField, Form } from "../lib/kinds";

/*
 * What adds, renames and removes the files of a folder agent and the variables of an A2A image. Each is a member of
 * the draft, so these only change which members there are.
 */

type Change = (next: Form) => void;

export const SAME_FILE_LINE = "There is a file of that name.";
export const SAME_VARIABLE_LINE = "Use a new name: a letter or `_`, then letters, digits and `_`.";

const LIMIT = 1024 * 1024;
const bytes = (text: string) => new TextEncoder().encode(text).length;

const without = (draft: Form, key: string) =>
  Object.fromEntries(Object.entries(draft).filter(([k]) => k !== key));

/** After a button took its own row away, the focus goes to the box that adds. */
const focusLater = (id: string) => setTimeout(() => document.getElementById(id)?.focus());

/** A name box with a button; Enter presses the button and does not save the form. */
function Named({
  id,
  label,
  button,
  refused,
  onName,
}: {
  id: string;
  label: string;
  button: string;
  refused: string;
  /** `false`: the name will not do. */
  onName: (name: string) => boolean;
}) {
  const [name, setName] = useState("");
  const [bad, setBad] = useState(false);
  const act = () => {
    if (!name.trim()) return;
    const ok = onName(name.trim());
    setBad(!ok);
    if (ok) setName("");
  };
  return (
    <div className="flex flex-col gap-1">
      <div className="flex flex-wrap items-end gap-2">
        <div className="flex min-w-0 flex-1 flex-col gap-1 text-sm">
          <label htmlFor={id}>{label}</label>
          <Input
            id={id}
            value={name}
            autoComplete="off"
            spellCheck={false}
            aria-invalid={bad ? true : undefined}
            aria-describedby={bad ? `${id}-bad` : undefined}
            onChange={(event) => setName(event.target.value)}
            onKeyDown={(event) => {
              if (event.key !== "Enter") return;
              event.preventDefault();
              act();
            }}
          />
        </div>
        <Button type="button" variant="outline" size="sm" onClick={act}>
          {button}
        </Button>
      </div>
      {bad ? (
        <p id={`${id}-bad`} role="alert" className="text-sm text-destructive">
          {refused}
        </p>
      ) : null}
    </div>
  );
}

const remove = "self-start";

export function FileActions({
  field,
  draft,
  change,
}: {
  field: EditField;
  draft: Form;
  change: Change;
}) {
  if (!field.key.startsWith(FILE_PREFIX)) return null;
  const path = inside(field.key);
  // in its place, so that the files keep their order
  const rename = (to: string) => {
    const next = `${FILE_PREFIX}${to}]`;
    if (to === path) return true;
    if (next in draft) return false;
    change(
      Object.fromEntries(Object.entries(draft).map(([k, v]) => [k === field.key ? next : k, v])),
    );
    return true;
  };
  return (
    <div className="flex flex-col gap-2">
      <Named
        id={`rename-${path}`}
        label={`New name for ${path}`}
        button={`Rename ${path}`}
        refused={SAME_FILE_LINE}
        onName={rename}
      />
      <Button
        type="button"
        variant="outline"
        size="sm"
        className={remove}
        onClick={() => {
          change(without(draft, field.key));
          focusLater("add-file");
        }}
      >
        Remove {path}
      </Button>
    </div>
  );
}

export function AddFile({ draft, change }: { draft: Form; change: Change }) {
  const used = useRef(0);
  used.current = fileKeys(draft).reduce(
    (sum, k) => sum + bytes(inside(k)) + bytes(String(draft[k] ?? "")),
    0,
  );
  return (
    <div className="flex flex-col gap-2">
      <Named
        id="add-file"
        label="New file name"
        button="Add file"
        refused={SAME_FILE_LINE}
        onName={(path) => {
          const key = `${FILE_PREFIX}${path}]`;
          if (key in draft) return false;
          change({ ...draft, [key]: "" });
          return true;
        }}
      />
      <p
        className={`text-xs ${used.current > LIMIT ? "text-destructive" : "text-muted-foreground"}`}
      >
        {used.current} of {LIMIT} bytes used, names included.
      </p>
    </div>
  );
}

export function VariableActions({
  field,
  draft,
  change,
}: {
  field: EditField;
  draft: Form;
  change: Change;
}) {
  if (!field.key.startsWith(ENV_PREFIX)) return null;
  return (
    <Button
      type="button"
      variant="outline"
      size="sm"
      className={remove}
      onClick={() => {
        change(without(draft, field.key));
        focusLater("add-variable");
      }}
    >
      Remove {inside(field.key)}
    </Button>
  );
}

export function AddVariable({ draft, change }: { draft: Form; change: Change }) {
  return (
    <Named
      id="add-variable"
      label="New variable name"
      button="Add variable"
      refused={SAME_VARIABLE_LINE}
      onName={(name) => {
        const key = `${ENV_PREFIX}${name}]`;
        if (!/^[A-Za-z_][A-Za-z0-9_]*$/.test(name) || envKeys(draft).includes(key)) return false;
        change({ ...draft, [key]: { value: "" } });
        return true;
      }}
    />
  );
}
