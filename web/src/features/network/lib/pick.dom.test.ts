// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { readPick, writePick } from "./pick";

afterEach(() => {
  vi.restoreAllMocks();
  window.localStorage.clear();
});

describe("the pick of a thread, kept in the browser (ADR 0062)", () => {
  it("is remembered per thread and forgotten when it is cleared", () => {
    expect(readPick("t-1")).toBeUndefined();
    writePick("t-1", "allow-list");
    writePick("t-2", "open");
    expect(readPick("t-1")).toBe("allow-list");
    expect(readPick("t-2")).toBe("open");
    writePick("t-1", undefined);
    expect(readPick("t-1")).toBeUndefined();
    expect(readPick("t-2")).toBe("open");
  });

  it("is nothing for a stored value that is not one of the three words", () => {
    window.localStorage.setItem("vymalo.networkTier:t-1", "root");
    expect(readPick("t-1")).toBeUndefined();
  });

  it("works without storage: a blocked read is none and a blocked write is not an error", () => {
    vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new DOMException("blocked", "SecurityError");
    });
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new DOMException("full", "QuotaExceededError");
    });
    vi.spyOn(Storage.prototype, "removeItem").mockImplementation(() => {
      throw new DOMException("blocked", "SecurityError");
    });
    expect(readPick("t-1")).toBeUndefined();
    expect(() => writePick("t-1", "offline")).not.toThrow();
    expect(() => writePick("t-1", undefined)).not.toThrow();
  });
});
