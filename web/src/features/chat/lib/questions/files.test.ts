import { describe, expect, it } from "vitest";
import { fileIdOf, matchesType } from "./files";

describe("the files a question may take", () => {
  it("names a file of the thread as `file-<thread>-<sha256>`", () => {
    expect(fileIdOf("t1", "ab12")).toBe("file-t1-ab12");
  });

  it("matches a media type exactly or by its family", () => {
    expect(matchesType("text/csv", ["text/csv"])).toBe(true);
    expect(matchesType("image/png", ["image/*"])).toBe(true);
    expect(matchesType("image/png", ["text/csv", "application/pdf"])).toBe(false);
    expect(matchesType("Image/PNG", ["image/*"])).toBe(true);
  });

  it("matches nothing for a file whose type is not known", () => {
    expect(matchesType(undefined, ["image/*"])).toBe(false);
  });
});
