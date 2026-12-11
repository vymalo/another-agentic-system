// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MyUsageBreakdownState, UsageCut } from "@/features/me/hooks/use-my-usage-breakdown";
import type { ApiMyUsageBreakdown } from "@/lib/api/types";

/*
 * The breakdown of the usage page (ADR 0065 amended 2026-12-11). The hook is replaced by a state the test chooses; what
 * is asserted is what a person reads: each cut as a table of numbers, the erased threads as one plainly named group,
 * a conversation as a link to its thread, and loading, empty and error said in words.
 */
const hook = vi.hoisted(() => ({
  state: { status: "loading" } as MyUsageBreakdownState,
  asked: [] as [string, string][],
  reload: vi.fn(),
}));
vi.mock("@/features/me/hooks/use-my-usage-breakdown", () => ({
  useMyUsageBreakdown: (month: string, by: string) => {
    hook.asked.push([month, by]);
    return { ...hook.state, reload: hook.reload };
  },
}));

import { UsageBreakdown } from "./usage-breakdown";

const group = (over: Partial<ApiMyUsageBreakdown["groups"][number]>) => ({
  tasks: 2,
  inputTokens: 1_000,
  outputTokens: 234,
  totalTokens: 1_234,
  sandboxCommands: 5,
  sandboxMilliseconds: 125_000,
  unmeasuredTasks: 0,
  ...over,
});

const ready = (by: UsageCut, groups: ApiMyUsageBreakdown["groups"], more = false) => {
  hook.state = { status: "ready", breakdown: { month: "2026-12", by, groups, more } };
};

const draw = (cut: UsageCut = "conversation", onCut = vi.fn()) =>
  render(<UsageBreakdown month="2026-12" cut={cut} onCut={onCut} />);

beforeEach(() => {
  hook.state = { status: "loading" };
  hook.asked = [];
  hook.reload.mockReset();
});
afterEach(cleanup);

describe("UsageBreakdown", () => {
  it("says it is loading, and asks for the month and the cut it is given", () => {
    draw("agent");
    expect(screen.getByText("Loading breakdown")).toBeTruthy();
    expect(hook.asked.at(-1)).toEqual(["2026-12", "agent"]);
  });

  it("an empty cut says nothing was used", () => {
    ready("day", []);
    draw("day");
    expect(screen.getByText("Nothing was used this month.")).toBeTruthy();
    expect(screen.queryByRole("table")).toBeNull();
  });

  it("an error is an alert with a way to try again", () => {
    hook.state = { status: "error", message: "the ledger is down" };
    draw();
    const alert = screen.getByRole("alert");
    expect(alert.textContent).toContain("the ledger is down");
    fireEvent.click(within(alert).getByRole("button", { name: "Try again" }));
    expect(hook.reload).toHaveBeenCalledTimes(1);
  });

  it("a deployment with no route says so, and is not an error", () => {
    hook.state = { status: "unavailable" };
    draw();
    expect(screen.getByText("This deployment does not report a breakdown.")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("by conversation: a title is a link to its thread, an untitled one has a plain name", () => {
    ready("conversation", [
      group({ conversation: { id: "t-1", title: "Plan the trip" } }),
      group({ conversation: { id: "t-2" } }),
    ]);
    draw("conversation");
    expect(screen.getByRole("table", { name: "Usage by conversation" })).toBeTruthy();
    const link = screen.getByRole("link", { name: "Plan the trip" });
    expect(link.getAttribute("href")).toBe("/threads/t-1");
    expect(screen.getByRole("link", { name: "Untitled conversation" }).getAttribute("href")).toBe(
      "/threads/t-2",
    );
  });

  it("by conversation: the erased threads are one group with a plain label and no link", () => {
    ready("conversation", [group({ tasks: 3 })]);
    draw("conversation");
    const row = screen.getByRole("row", { name: /Deleted conversations/ });
    expect(row.textContent).toContain("3 tasks");
    expect(within(row).queryByRole("link")).toBeNull();
  });

  it("shows tokens and sandbox time of a group, and says what was not measured", () => {
    ready("agent", [group({ agent: "adam-coder", unmeasuredTasks: 1 })]);
    draw("agent");
    expect(screen.getByRole("table", { name: "Usage by agent" })).toBeTruthy();
    const row = screen.getByRole("row", { name: /adam-coder/ });
    expect(row.textContent).toContain("1,234");
    expect(row.textContent).toContain("1,000 in, 234 out");
    expect(row.textContent).toContain("2 min 5 s");
    expect(row.textContent).toContain("5 commands");
    expect(row.textContent).toContain("1 task not measured");
  });

  it("by kind: a known word is named in plain words, an unknown one is drawn as written", () => {
    ready("kind", [group({ kind: "memory_refinement" }), group({ kind: "future_kind" })]);
    draw("kind");
    expect(screen.getByRole("table", { name: "Usage by kind of work" })).toBeTruthy();
    expect(screen.getByText("Memory refinement")).toBeTruthy();
    expect(screen.getByText("future_kind")).toBeTruthy();
  });

  it("by day: the UTC day is written as the answer gave it", () => {
    ready("day", [group({ day: "2026-12-03" }), group({ day: "2026-12-04" })]);
    draw("day");
    expect(screen.getByRole("columnheader", { name: "Day (UTC)" })).toBeTruthy();
    expect(screen.getByRole("row", { name: /2026-12-03/ })).toBeTruthy();
    expect(screen.getByRole("row", { name: /2026-12-04/ })).toBeTruthy();
  });

  it("says when groups beyond the limit are left out", () => {
    ready("agent", [group({ agent: "a" })], true);
    draw("agent");
    expect(screen.getByText(/Only the first 1 are listed/)).toBeTruthy();
  });

  it("the cut is a group of buttons, one pressed; choosing one reports it", () => {
    ready("conversation", []);
    const onCut = vi.fn();
    draw("conversation", onCut);
    const choice = screen.getByRole("group", { name: "Break down by" });
    const pressed = within(choice)
      .getAllByRole("button")
      .filter((b) => b.getAttribute("aria-pressed") === "true");
    expect(pressed.map((b) => b.textContent)).toEqual(["Conversation"]);
    fireEvent.click(within(choice).getByRole("button", { name: "Day" }));
    expect(onCut).toHaveBeenCalledWith("day");
  });
});
