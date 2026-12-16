import { describe, expect, it } from "vitest";
import { endDay, followNeeds, hasEnded, limitWords } from "./keys";

describe("limitWords", () => {
  it("says whole days from 24 hours up, and hours otherwise", () => {
    expect(limitWords(168)).toBe("7 days");
    expect(limitWords(24)).toBe("1 day");
    expect(limitWords(720)).toBe("30 days");
    expect(limitWords(36)).toBe("36 hours");
    expect(limitWords(1)).toBe("1 hour");
    expect(limitWords(2)).toBe("2 hours");
  });
});

describe("followNeeds", () => {
  it("names the limit when it is known", () => {
    expect(followNeeds(168)).toContain("has not seen you signed in for 7 days");
    expect(followNeeds(48)).toContain("for 2 days");
  });
  it("names none when it is not", () => {
    expect(followNeeds(undefined)).toContain("for a while");
    expect(followNeeds(undefined)).not.toMatch(/\d/);
  });
});

describe("the end of a key", () => {
  it("is the day of the RFC 3339 text", () => {
    expect(endDay("2027-01-05T10:00:00Z")).toBe("2027-01-05");
  });
  it("has passed at the instant it ends", () => {
    const end = "2027-01-05T10:00:00Z";
    expect(hasEnded(end, Date.parse(end) - 1)).toBe(false);
    expect(hasEnded(end, Date.parse(end))).toBe(true);
    expect(hasEnded("not a date", 0)).toBe(false);
  });
});
