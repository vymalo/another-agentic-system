import { Button } from "@/components/ui/button";
import type { EditField } from "../lib/kinds";

export const INLINE_LINE = "Set inline. It is kept as it is.";
export const FORBIDDEN_LINE = "You may not read these, so it cannot be changed here.";
export const FAILED_LINE = "The list could not be read, so it cannot be changed here.";

const missingLine = (name: string) =>
  `${name} is not in the list: it was deleted, or you may not read it. It is sent unchanged; saving is refused if it is gone.`;

/** Whether the box is words: there is nothing to choose with. */
export const isWords = (field: EditField, value: unknown): boolean =>
  field.pick?.state !== "ready" ||
  (typeof value !== "string" && value !== undefined && value !== null);

/** None, or one shared object by name. A name the list lacks stays chosen, and nothing unread is dropped. */
export function SharedPick({
  id,
  field,
  value,
  loaded,
  describedBy,
  onChange,
}: {
  id: string;
  field: EditField;
  value: unknown;
  /** The value as read, which can always be chosen again. */
  loaded: unknown;
  describedBy: string | undefined;
  onChange: (value: unknown) => void;
}) {
  const { pick } = field;
  if (!pick) return null;
  if (typeof value === "object" && value !== null) {
    return <p className="text-sm">{INLINE_LINE}</p>;
  }
  const chosen = typeof value === "string" ? value : "";
  if (pick.state !== "ready") {
    return (
      <div className="flex flex-col items-start gap-1 text-sm">
        <p className="break-all">{chosen || "None"}</p>
        <p className="text-muted-foreground">
          {pick.state === "loading"
            ? "Reading the list."
            : pick.state === "forbidden"
              ? FORBIDDEN_LINE
              : FAILED_LINE}
        </p>
        {pick.state === "failed" ? (
          <Button type="button" variant="outline" size="sm" onClick={pick.retry}>
            Retry
          </Button>
        ) : null}
      </div>
    );
  }
  const missing = [...new Set([chosen, typeof loaded === "string" ? loaded : ""])].filter(
    (name) => name && !pick.names.includes(name),
  );
  return (
    <>
      <select
        id={id}
        aria-describedby={describedBy}
        className="h-9 rounded-md border border-input bg-transparent px-2.5 text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 dark:bg-input/30"
        value={chosen}
        onChange={(event) => onChange(event.target.value || undefined)}
      >
        <option value="">None</option>
        {pick.names.map((name) => (
          <option key={name} value={name}>
            {name}
          </option>
        ))}
        {missing.map((name) => (
          <option key={name} value={name}>
            {name} (not in the list)
          </option>
        ))}
      </select>
      {chosen && missing.includes(chosen) ? (
        <p className="text-sm break-words">{missingLine(chosen)}</p>
      ) : null}
    </>
  );
}
