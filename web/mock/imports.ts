/**
 * The conversation an export file holds, as the orchestrator reads it (`read_export` of `orch-core`,
 * `docs/api/thread-import-v1.md`): only the words (a person's messages, an agent's final messages), bounded, as plain text.
 * The file is data: nothing in it is run, and what it says besides words is dropped.
 */
export const EXPORT_FORMAT = "another-agentic-system/thread-export";
export const MAX_IMPORT_BYTES = 4 * 1024 * 1024;
export const MAX_IMPORT_EVENTS = 50_000;
export const MAX_IMPORT_TURNS = 500;
export const MAX_IMPORT_TURN_BYTES = 16 * 1024;
export const MAX_IMPORT_TITLE_CHARS = 200;

export interface ImportedTurn {
  role: "person" | "agent";
  name?: string;
  text: string;
  at?: string;
}

export interface ReadExport {
  title?: string;
  turns: ImportedTurn[];
  omitted: number;
  cut: number;
  truncated: boolean;
}

export type ImportRefusal = "too_large" | "not_an_export" | "too_many_events" | "no_messages";

const isRecord = (v: unknown): v is Record<string, unknown> =>
  typeof v === "object" && v !== null && !Array.isArray(v);

/** Plain text: control characters but a line feed and a tab are dropped, a carriage return is a line feed. */
function plain(text: string, max: number): { text: string; cut: boolean } {
  const kept = [...text.replace(/\r\n?/g, "\n")]
    .filter((c) => {
      const n = c.codePointAt(0) ?? 0;
      return c === "\n" || c === "\t" || !(n < 0x20 || (n >= 0x7f && n <= 0x9f));
    })
    .join("");
  const trimmed = kept.trim();
  const bytes = Buffer.from(trimmed, "utf8");
  if (bytes.length <= max) return { text: trimmed, cut: false };
  let end = max - 3;
  while (end > 0 && (bytes[end] ?? 0) >> 6 === 2) end -= 1;
  return { text: `${bytes.subarray(0, end).toString("utf8")}…`, cut: true };
}

const safeName = (name: string): string => {
  const out = [...name.slice(0, 63)].map((c) => (/[A-Za-z0-9\-_.]/.test(c) ? c : "-")).join("");
  return out === "" ? "agent" : out;
};

export function readExport(bytes: Buffer): ReadExport | ImportRefusal {
  if (bytes.length > MAX_IMPORT_BYTES) return "too_large";
  let root: unknown;
  try {
    root = JSON.parse(bytes.toString("utf8"));
  } catch {
    return "not_an_export";
  }
  if (
    !isRecord(root) ||
    root.format !== EXPORT_FORMAT ||
    root.version !== 1 ||
    !Array.isArray(root.events) ||
    !isRecord(root.thread)
  ) {
    return "not_an_export";
  }
  if (root.events.length > MAX_IMPORT_EVENTS) return "too_many_events";
  let cut = 0;
  const turns: ImportedTurn[] = [];
  for (const event of root.events) {
    if (!isRecord(event) || !isRecord(event.data)) continue;
    const data = event.data;
    let role: "person" | "agent";
    let name: string | undefined;
    if (event.kind === "user_message") role = "person";
    else if (event.kind === "agent_message" && data.isFinal === true) {
      role = "agent";
      const actor = event.actor;
      name = safeName(isRecord(actor) && typeof actor.name === "string" ? actor.name : "agent");
    } else continue;
    if (typeof data.text !== "string") continue;
    const said = plain(data.text, MAX_IMPORT_TURN_BYTES);
    if (said.text === "") continue;
    if (said.cut) cut += 1;
    const at =
      typeof event.at === "string" && !Number.isNaN(Date.parse(event.at))
        ? new Date(event.at).toISOString().replace(".000Z", "Z")
        : undefined;
    turns.push({
      role,
      ...(name === undefined ? {} : { name }),
      text: said.text,
      ...(at ? { at } : {}),
    });
  }
  if (turns.length === 0) return "no_messages";
  const omitted = Math.max(0, turns.length - MAX_IMPORT_TURNS);
  turns.splice(0, omitted);
  const rawTitle =
    isRecord(root.thread) && typeof root.thread.title === "string" ? root.thread.title : "";
  const title = [
    ...plain(rawTitle, MAX_IMPORT_TITLE_CHARS * 4)
      .text.split(/\s+/)
      .filter(Boolean)
      .join(" "),
  ]
    .slice(0, MAX_IMPORT_TITLE_CHARS)
    .join("");
  return {
    ...(title === "" ? {} : { title }),
    turns,
    omitted,
    cut,
    truncated: root.eventsTruncated === true,
  };
}
