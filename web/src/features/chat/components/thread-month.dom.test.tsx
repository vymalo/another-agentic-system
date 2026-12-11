// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ThreadMonthState } from "../hooks/use-thread-month";
import type { ThreadMonth as Month } from "../lib/thread-month";

/*
 * What a conversation used this month, in the ring's details (ADR 0065 amended 2026-12-11). The hook is replaced by a
 * state the test chooses; what is asserted is what a person reads: the share, tokens in and out, the sandbox, and
 * loading, empty, error and unavailable in words. A thread that is not the person's draws nothing and reads nothing.
 */
const hook = vi.hoisted(() => ({
  state: { status: "loading" } as ThreadMonthState,
  asked: [] as [string, boolean][],
  reload: vi.fn(),
}));
vi.mock("../hooks/use-thread-month", () => ({
  useThreadMonth: (threadId: string, enabled: boolean) => {
    hook.asked.push([threadId, enabled]);
    return { ...hook.state, reload: hook.reload };
  },
}));

import { ThreadMonth } from "./thread-month";

const used = (over: Partial<Extract<Month, { kind: "used" }>> = {}): Month => ({
  kind: "used",
  tasks: 3,
  inputTokens: 8_000,
  outputTokens: 4_000,
  totalTokens: 12_000,
  sandboxCommands: 7,
  sandboxMilliseconds: 200_000,
  unmeasuredTasks: 0,
  share: 0.12,
  ...over,
});
const ready = (usage: Month) => {
  hook.state = { status: "ready", month: "2026-12", usage };
};

beforeEach(() => {
  hook.state = { status: "loading" };
  hook.asked = [];
  hook.reload.mockReset();
});
afterEach(cleanup);

describe("ThreadMonth", () => {
  it("says the share of the month, the tokens in and out, and the sandbox", () => {
    ready(used());
    render(<ThreadMonth threadId="t-1" owned />);
    const section = screen.getByRole("region", { name: "This conversation this month" });
    expect(section.textContent).toContain("12 % of your tokens this month");
    expect(section.textContent).toContain("12,000 (8,000 in, 4,000 out)");
    expect(section.textContent).toContain("3 min 20 s · 7 commands");
    expect(section.textContent).not.toContain("not measured");
  });

  it("says a sandbox that was not measured, and a share below one percent", () => {
    ready(used({ share: 0.004, unmeasuredTasks: 2, sandboxMilliseconds: 0, sandboxCommands: 0 }));
    render(<ThreadMonth threadId="t-1" owned />);
    expect(screen.getByText("less than 1 % of your tokens this month")).toBeTruthy();
    expect(screen.getByText("2 tasks not measured")).toBeTruthy();
  });

  it("says no tokens, and draws no percent, for a month with none (a zero month)", () => {
    ready(used({ share: undefined, totalTokens: 0, inputTokens: 0, outputTokens: 0 }));
    render(<ThreadMonth threadId="t-1" owned />);
    expect(screen.getByText("No tokens were used this month")).toBeTruthy();
    expect(screen.queryByText(/%/)).toBeNull();
  });

  it("says loading while it reads", () => {
    render(<ThreadMonth threadId="t-1" owned />);
    expect(screen.getByText("Loading this month")).toBeTruthy();
  });

  it("says nothing is counted, and a conversation beyond the listed ones", () => {
    ready({ kind: "none" });
    const a = render(<ThreadMonth threadId="t-1" owned />);
    expect(screen.getByText("Nothing of it is counted this month.")).toBeTruthy();
    a.unmount();
    ready({ kind: "beyond" });
    render(<ThreadMonth threadId="t-1" owned />);
    expect(screen.getByText(/not among the 200 conversations that used most/)).toBeTruthy();
  });

  it("an error says its words and can be tried again", () => {
    hook.state = { status: "error", message: "the ledger is down" };
    render(<ThreadMonth threadId="t-1" owned />);
    expect(screen.getByRole("alert").textContent).toContain("the ledger is down");
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(hook.reload).toHaveBeenCalledTimes(1);
  });

  it("a deployment with no breakdown says so", () => {
    hook.state = { status: "unavailable" };
    render(<ThreadMonth threadId="t-1" owned />);
    expect(screen.getByText("This deployment does not report usage by month.")).toBeTruthy();
  });

  it("a thread that is not the person's draws nothing and is not read", () => {
    ready(used());
    const { container } = render(<ThreadMonth threadId="t-1" owned={false} />);
    expect(container.innerHTML).toBe("");
    expect(hook.asked).toEqual([["t-1", false]]);
  });
});
