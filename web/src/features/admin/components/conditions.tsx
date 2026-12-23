import type { Condition } from "@/lib/platform/types";
import { moment } from "../lib/agents";

export const card =
  "flex flex-col divide-y divide-border rounded-xl border bg-card text-card-foreground";

/** The operator's conditions of an object. The messages are the cluster's text, drawn as text only. */
export function Conditions({ title, conditions }: { title: string; conditions: Condition[] }) {
  if (conditions.length === 0) return null;
  return (
    <section className="flex flex-col gap-2">
      <h3 className="text-sm font-medium">{title}</h3>
      <ul className={card}>
        {conditions.map((c) => (
          <li key={c.type} className="flex flex-col gap-0.5 px-4 py-2 text-sm">
            <p>
              <span className="font-medium">{c.type}</span>{" "}
              <span className={c.status === "False" ? "text-destructive" : "text-muted-foreground"}>
                {c.status}
              </span>
              <span className="text-muted-foreground"> · {c.reason}</span>
            </p>
            {c.message ? <p className="break-words">{c.message}</p> : null}
            <p className="text-xs text-muted-foreground">Since {moment(c.lastTransitionTime)}</p>
          </li>
        ))}
      </ul>
    </section>
  );
}
