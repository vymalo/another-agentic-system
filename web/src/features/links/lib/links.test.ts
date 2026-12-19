import { describe, expect, it } from "vitest";
import { linkedDay, readCallback, redirectUri, refusalWords } from "./links";

describe("redirectUri", () => {
  it("is the page itself, with no query", () => {
    expect(redirectUri("https://chat.example.test")).toBe("https://chat.example.test/links");
  });
});

describe("readCallback", () => {
  it("is null on an ordinary visit", () => {
    expect(readCallback("")).toBeNull();
    expect(readCallback("?other=1")).toBeNull();
  });
  it("reads the code and the state", () => {
    expect(readCallback("?code=abc&state=xyz")).toEqual({
      kind: "code",
      code: "abc",
      state: "xyz",
    });
  });
  it("reads a refusal of the person at GitHub", () => {
    expect(readCallback("?error=access_denied&state=xyz")).toEqual({ kind: "denied" });
  });
  it("calls a callback without both values broken", () => {
    expect(readCallback("?code=abc")).toEqual({ kind: "broken" });
    expect(readCallback("?state=xyz")).toEqual({ kind: "broken" });
  });
});

describe("linkedDay", () => {
  it("cuts the instant to its day", () => {
    expect(linkedDay("2026-12-03T12:00:00.000Z")).toBe("2026-12-03");
  });
});

describe("refusalWords", () => {
  it("names what the flow's refusals mean, and falls back to the server's words", () => {
    expect(refusalWords("unknown_flow", "x")).toMatch(/Start again/);
    expect(refusalWords("account_taken", "x")).toMatch(/another person/);
    expect(refusalWords("something_else", "the server said")).toBe("the server said");
    expect(refusalWords(undefined, "the server said")).toBe("the server said");
  });
});
