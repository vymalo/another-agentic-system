// @vitest-environment jsdom
import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { NetworkBadge } from "./network-badge";

afterEach(cleanup);

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
};

describe("NetworkBadge", () => {
  it("says the network tier a message went out under, in words a screen reader hears too", () => {
    const { container } = render(<NetworkBadge tier="offline" />);
    const badge = container.querySelector('[data-slot="network-badge"]');
    expect(badge?.getAttribute("data-tier")).toBe("offline");
    expect(badge?.querySelector(".sr-only")?.textContent).toBe("Sent under the network tier ");
    expect(badge?.textContent).toBe("Sent under the network tier No network");
  });
});
