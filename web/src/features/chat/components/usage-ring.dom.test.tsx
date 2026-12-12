// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { foldUsage, NO_USAGE, USAGE_EVENT } from "@/features/chat/lib/usage";

/*
 * The ring's details add what the thread used this month only for a thread that is the person's own
 * (ADR 0065 amended 2026-12-11): the month's figures are the owner's, so another reader is never shown them.
 */
const read = vi.hoisted(() => ({ asked: [] as [string, boolean][] }));
vi.mock("../hooks/use-thread-month", () => ({
  useThreadMonth: (threadId: string, enabled: boolean) => {
    read.asked.push([threadId, enabled]);
    return {
      status: "ready",
      month: "2026-12",
      usage: {
        kind: "used",
        tasks: 1,
        inputTokens: 80,
        outputTokens: 40,
        totalTokens: 120,
        sandboxCommands: 2,
        sandboxMilliseconds: 5_000,
        unmeasuredTasks: 0,
        share: 0.12,
      },
      reload: () => {},
    };
  },
}));
vi.mock("@/features/agents/components/agent-names-context", () => ({
  useAgentNames: () => new Map<string, string>(),
}));

import { UsageRing } from "./usage-ring";

const usage = foldUsage(NO_USAGE, USAGE_EVENT, {
  task: "t",
  call: "c1",
  model: "glm",
  inputTokens: 80,
  outputTokens: 40,
  totalTokens: 120,
  agent: "adam",
  contextWindow: 1000,
});

afterEach(() => {
  cleanup();
  read.asked = [];
});

const open = () => fireEvent.click(screen.getByRole("button", { name: /^Token usage:/ }));

describe("UsageRing, this month", () => {
  it("shows the share of the month to the thread's owner", () => {
    render(<UsageRing usage={usage} month={{ threadId: "t-1", owned: true }} />);
    open();
    expect(screen.getByText("12 % of your tokens this month")).toBeTruthy();
  });

  it("shows nothing of the month to a reader who is not the owner", () => {
    render(<UsageRing usage={usage} month={{ threadId: "t-1", owned: false }} />);
    open();
    expect(screen.getByRole("dialog", { name: "Token usage" })).toBeTruthy();
    expect(screen.queryByText(/this month/)).toBeNull();
    expect(read.asked.every(([, enabled]) => !enabled)).toBe(true);
  });

  it("reads nothing before the details are opened", () => {
    render(<UsageRing usage={usage} month={{ threadId: "t-1", owned: true }} />);
    expect(read.asked).toEqual([]);
  });

  it("draws no month for a thread the shell has not named", () => {
    render(<UsageRing usage={usage} />);
    open();
    expect(screen.queryByText(/this month/)).toBeNull();
  });
});
