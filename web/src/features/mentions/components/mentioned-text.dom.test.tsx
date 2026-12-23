// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import type { ApiAgent } from "@/lib/api/types";
import { MentionedText, MentionsProvider } from "./mentioned-text";

// `segments` is called once for every draw of a `MentionedText`: it counts them
const drawn = vi.hoisted(() => vi.fn());
vi.mock("../lib/mentions", async (original) => {
  const real = await original<typeof import("../lib/mentions")>();
  return {
    ...real,
    segments: (...args: Parameters<typeof real.segments>) => {
      drawn();
      return real.segments(...args);
    },
  };
});

afterEach(cleanup);

// The shell is drawn again for much that no message depends on (a page of older turns being asked for, a frame of a
// run). What reads the provider must not be drawn again with it, or every turn of a long thread is (#1247's follow-up).
it("draws what reads it again only when the store or the agents change", () => {
  // one element for every render, so React only draws it again when what it reads has changed
  const turn = <MentionedText text="hello" mentions={[]} />;
  const agents: ApiAgent[] = [];
  const { rerender } = render(
    <MentionsProvider store={null} agents={agents}>
      {turn}
    </MentionsProvider>,
  );
  expect(screen.getByText("hello")).toBeTruthy();
  expect(drawn).toHaveBeenCalledTimes(1);

  rerender(
    <MentionsProvider store={null} agents={agents}>
      {turn}
    </MentionsProvider>,
  );
  expect(drawn).toHaveBeenCalledTimes(1);

  rerender(
    <MentionsProvider store={null} agents={[]}>
      {turn}
    </MentionsProvider>,
  );
  expect(drawn).toHaveBeenCalledTimes(2);
});
