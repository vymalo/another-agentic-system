import { describe, expect, it } from "vitest";
import { EXPORT_FORMAT, MAX_IMPORT_BYTES, MAX_IMPORT_TURNS, readExport } from "./imports";

const file = (events: unknown[], over: Record<string, unknown> = {}) =>
  Buffer.from(
    JSON.stringify({
      format: EXPORT_FORMAT,
      version: 1,
      thread: { id: "t", title: "A title" },
      events,
      ...over,
    }),
  );
const person = (text: string) => ({
  kind: "user_message",
  at: "2026-12-14T10:00:00Z",
  actor: { type: "user", name: "x" },
  data: { text },
});
const agent = (text: string, isFinal: boolean) => ({
  kind: "agent_message",
  actor: { type: "agent", name: "coder agent!" },
  data: { text, isFinal },
});

describe("readExport: the mock reads an export as the orchestrator does", () => {
  it("keeps a person's messages and an agent's final messages, and nothing else", () => {
    const read = readExport(
      file([
        person("hi"),
        agent("par", false),
        agent("done", true),
        { kind: "tools_attached", data: {} },
      ]),
    );
    expect(read).toMatchObject({ title: "A title", omitted: 0, cut: 0, truncated: false });
    expect(typeof read === "string" ? [] : read.turns.map((t) => [t.role, t.text])).toEqual([
      ["person", "hi"],
      ["agent", "done"],
    ]);
    expect(typeof read === "string" ? "" : read.turns[1]?.name).toBe("coder-agent-");
  });

  it("keeps markup as text and drops control characters", () => {
    const read = readExport(file([person("<script>x</script>\u0000\u0007ok\r\nline")]));
    expect(typeof read === "string" ? "" : read.turns[0]?.text).toBe("<script>x</script>ok\nline");
  });

  it("keeps the newest turns of a long conversation and cuts a long turn", () => {
    const many = Array.from({ length: MAX_IMPORT_TURNS + 3 }, (_, i) => person(`m${i}`));
    const read = readExport(file(many));
    expect(typeof read === "string" ? 0 : read.turns.length).toBe(MAX_IMPORT_TURNS);
    expect(typeof read === "string" ? -1 : read.omitted).toBe(3);
    const long = readExport(file([person("x".repeat(20_000))]));
    expect(typeof long === "string" ? -1 : long.cut).toBe(1);
  });

  it("refuses what is not our export, holds no message, or is too large", () => {
    expect(readExport(Buffer.from("nope"))).toBe("not_an_export");
    expect(readExport(file([person("hi")], { format: "other" }))).toBe("not_an_export");
    expect(readExport(file([person("hi")], { version: 2 }))).toBe("not_an_export");
    expect(readExport(file([agent("a", false)]))).toBe("no_messages");
    expect(readExport(Buffer.alloc(MAX_IMPORT_BYTES + 1, 32))).toBe("too_large");
  });
});
