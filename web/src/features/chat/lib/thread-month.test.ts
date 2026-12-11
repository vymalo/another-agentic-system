import { describe, expect, it } from "vitest";
import type { ApiMyUsageBreakdown } from "@/lib/api/types";
import { shareLabel, shareOf, threadMonth } from "./thread-month";

const group = (over: Partial<ApiMyUsageBreakdown["groups"][number]>) => ({
  tasks: 1,
  inputTokens: 0,
  outputTokens: 0,
  totalTokens: 0,
  sandboxCommands: 0,
  sandboxMilliseconds: 0,
  unmeasuredTasks: 0,
  ...over,
});
const cut = (
  by: string,
  groups: ApiMyUsageBreakdown["groups"],
  more = false,
): ApiMyUsageBreakdown => ({ month: "2026-12", by, groups, more });

describe("shareOf", () => {
  it("is the part over the month", () => {
    expect(shareOf(120, 1000)).toBeCloseTo(0.12);
  });
  it("has no share for a month of no tokens, never a division by zero", () => {
    expect(shareOf(0, 0)).toBeUndefined();
    expect(shareOf(5, 0)).toBeUndefined();
  });
  it("stays within 0 and 1 when the two reads disagree", () => {
    expect(shareOf(2000, 1000)).toBe(1);
    expect(shareOf(-1, 1000)).toBe(0);
  });
});

describe("shareLabel", () => {
  it("rounds to whole percents, says less than 1 %, and says nothing for no share", () => {
    expect(shareLabel(0.12)).toBe("12 %");
    expect(shareLabel(0.004)).toBe("less than 1 %");
    expect(shareLabel(0)).toBe("0 %");
    expect(shareLabel(1)).toBe("100 %");
    expect(shareLabel(undefined)).toBeUndefined();
  });
});

describe("threadMonth", () => {
  const kinds = cut("kind", [
    group({ kind: "agent", totalTokens: 900 }),
    group({ kind: "title", totalTokens: 100 }),
  ]);

  it("finds the conversation's group and its share of the month", () => {
    const conversations = cut("conversation", [
      group({ conversation: { id: "t-other" }, totalTokens: 700 }),
      group({
        conversation: { id: "t-1", title: "Release" },
        tasks: 3,
        inputTokens: 80,
        outputTokens: 40,
        totalTokens: 120,
        sandboxCommands: 7,
        sandboxMilliseconds: 61_000,
        unmeasuredTasks: 1,
      }),
    ]);
    const m = threadMonth("t-1", conversations, kinds);
    expect(m).toMatchObject({
      kind: "used",
      tasks: 3,
      inputTokens: 80,
      outputTokens: 40,
      totalTokens: 120,
      sandboxCommands: 7,
      sandboxMilliseconds: 61_000,
      unmeasuredTasks: 1,
    });
    expect(m.kind === "used" && m.share).toBeCloseTo(0.12);
  });

  it("has no share when the month holds no tokens", () => {
    const m = threadMonth(
      "t-1",
      cut("conversation", [group({ conversation: { id: "t-1" }, sandboxCommands: 4 })]),
      cut("kind", []),
    );
    expect(m).toMatchObject({ kind: "used", totalTokens: 0, share: undefined });
  });

  it("is none for a conversation the month does not list, and beyond when the list was cut short", () => {
    const listed = cut("conversation", [group({ conversation: { id: "t-2" }, totalTokens: 5 })]);
    expect(threadMonth("t-1", listed, kinds)).toEqual({ kind: "none" });
    expect(threadMonth("t-1", { ...listed, more: true }, kinds)).toEqual({ kind: "beyond" });
  });

  it("does not take the erased group for the conversation", () => {
    const erased = cut("conversation", [group({ totalTokens: 50 })]);
    expect(threadMonth("t-1", erased, kinds)).toEqual({ kind: "none" });
  });
});
