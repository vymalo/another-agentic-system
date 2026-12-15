// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { LimitContent } from "@/features/chat/lib/agui/vymalo";
import { LimitNote } from "./limit-note";

afterEach(cleanup);

const deferred: LimitContent = {
  action: "deferred",
  code: "over_limit",
  limit: "tokens_per_month",
  inUse: 150,
  max: 100,
  until: "2027-01-01T00:00:00Z",
  message:
    "You are over a limit (tokens_per_month): this message waits, and the run starts at 2027-01-01T00:00:00Z.",
};

describe("the line a limit puts in the turn", () => {
  it("says the server's words in a status, never an alert", () => {
    render(<LimitNote data={deferred} />);
    const note = screen.getByRole("status");
    expect(note.textContent).toContain("this message waits");
    expect(note.getAttribute("data-action")).toBe("deferred");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("says a stopped run the same way", () => {
    render(
      <LimitNote
        data={{
          ...deferred,
          action: "stopped",
          message: "The run was stopped: you reached a limit.",
        }}
      />,
    );
    expect(screen.getByRole("status").getAttribute("data-action")).toBe("stopped");
    expect(screen.getByText(/The run was stopped/)).toBeTruthy();
  });
});
