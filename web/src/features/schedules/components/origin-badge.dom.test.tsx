// @vitest-environment jsdom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

const state = vi.hoisted(() => ({ custom: undefined as Record<string, unknown> | undefined }));
vi.mock("@assistant-ui/react", () => ({
  useAuiState: (select: (s: unknown) => unknown) =>
    select({ message: { metadata: { custom: state.custom } } }),
}));
vi.mock("@/components/hint", () => ({
  Hint: ({ children }: { children: React.ReactNode }) => <>{children}</>,
}));

import { OriginBadge } from "./origin-badge";

afterEach(cleanup);

describe("OriginBadge", () => {
  it("labels a message one of the person's schedules fired", () => {
    state.custom = { origin: "schedule" };
    render(<OriginBadge />);
    const badge = document.querySelector('[data-slot="origin-badge"]');
    expect(badge?.getAttribute("data-origin")).toBe("schedule");
    expect(screen.getByText("Scheduled")).toBeTruthy();
  });

  it("draws nothing for a message the person typed, or an origin it does not know", () => {
    for (const custom of [undefined, {}, { origin: "mcp" }, { origin: "" }]) {
      state.custom = custom;
      const { container } = render(<OriginBadge />);
      expect(container.innerHTML).toBe("");
      cleanup();
    }
  });
});
