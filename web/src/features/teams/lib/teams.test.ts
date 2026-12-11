import { describe, expect, it } from "vitest";
import { deleteFailure, membersLine, when } from "./teams";

describe("deleteFailure", () => {
  it("reads the list again after a stale revision", () => {
    const f = deleteFailure({ status: 409, code: "stale_revision" });
    expect(f.reread).toBe(true);
    expect(f.message).toMatch(/changed since/);
  });
  it("says a 401 and a 403 in words and does not read again", () => {
    expect(deleteFailure({ status: 401 })).toMatchObject({ reread: false });
    expect(deleteFailure({ status: 403 }).message).toMatch(/roles/);
  });
  it("uses the server's detail, else a fallback", () => {
    expect(deleteFailure({ status: 503, detail: "down" }).message).toBe("down");
    expect(deleteFailure({ status: 0 }).message).toMatch(/Try again/);
  });
});

describe("words", () => {
  it("writes an instant in UTC and leaves a non-instant as it is", () => {
    expect(when("2026-12-05T10:00:00Z")).toMatch(/5 Dec 2026.*UTC/);
    expect(when("soon")).toBe("soon");
  });
  it("counts members", () => {
    expect(membersLine({ memberCount: 4 } as never)).toBe("4 members");
  });
});
