import { describe, expect, it } from "vitest";
import { foldArtifacts, type LoggedEvent } from "./files";

const artifact = (seq: number, name: string, sha256: string | null): LoggedEvent => ({
  seq,
  at: `2026-12-14T10:00:${String(seq).padStart(2, "0")}Z`,
  kind: "artifact",
  data: {
    name,
    mimeType: "text/markdown",
    ...(sha256 === null ? {} : { file: { sha256, size: seq, filename: name } }),
  },
});

describe("foldArtifacts: the mock folds a log as the orchestrator does", () => {
  it("groups a name handed over again into numbered versions, the one revised last first", () => {
    const folded = foldArtifacts([
      artifact(1, "plan.md", "a"),
      artifact(2, "notes.md", "b"),
      artifact(3, "plan.md", "c"),
    ]);
    expect(folded.map((a) => a.name)).toEqual(["plan.md", "notes.md"]);
    expect(folded[0]?.versions.map((v) => [v.version, v.seq, v.sha256])).toEqual([
      [1, 1, "a"],
      [2, 3, "c"],
    ]);
  });

  it("counts the same content twice in a row once, and a return to it again", () => {
    const folded = foldArtifacts([
      artifact(1, "a.md", "a"),
      artifact(2, "a.md", "a"),
      artifact(3, "a.md", "b"),
      artifact(4, "a.md", "a"),
    ]);
    expect(folded[0]?.versions.map((v) => v.seq)).toEqual([1, 3, 4]);
  });

  it("lists no artifact that carries no file, and ignores other events", () => {
    const folded = foldArtifacts([
      artifact(1, "pr", null),
      { seq: 2, at: "2026-12-14T10:00:02Z", kind: "user_message", data: { text: "hi" } },
    ]);
    expect(folded).toEqual([]);
  });
});
