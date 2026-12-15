// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PushState } from "../hooks/use-push";

/*
 * The permission prompt (ADR 0077, "The client recipe", point 1): asked only after a person's first wait, never on load.
 * The hook is replaced by a state the test chooses; the real browser prompt is never reached.
 */
const hook = vi.hoisted(() => ({
  state: null as unknown as PushState,
  used: 0,
  kept: 0,
}));
vi.mock("../hooks/use-push", () => ({
  usePush: () => {
    hook.used++;
    return hook.state;
  },
  useKeepPush: () => {
    hook.kept++;
  },
}));

import { PushPrompt } from "./push-prompt";

const state = (over: Partial<PushState> = {}): PushState => ({
  phase: "ready",
  permission: "default",
  enabled: false,
  busy: false,
  message: null,
  enable: vi.fn(async () => true),
  disable: vi.fn(async () => {}),
  test: vi.fn(async () => {}),
  ...over,
});

beforeEach(() => {
  localStorage.clear();
  hook.state = state();
  hook.used = 0;
  hook.kept = 0;
});
afterEach(cleanup);

describe("the notification prompt", () => {
  it("is not drawn, and the browser is not touched, while nothing waits", () => {
    render(<PushPrompt waiting={false} />);
    expect(screen.queryByRole("region", { name: "Notifications" })).toBeNull();
    expect(hook.used).toBe(0);
    expect(hook.kept).toBe(1); // a registered browser is still kept true
  });

  it("is drawn when a thread waits, and asks only on a click", () => {
    render(<PushPrompt waiting />);
    expect(screen.getByRole("region", { name: "Notifications" })).toBeTruthy();
    expect(hook.state.enable).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Turn on notifications" }));
    expect(hook.state.enable).toHaveBeenCalledTimes(1);
  });

  it.each([
    ["the browser blocks them", { permission: "denied" as const }],
    ["the browser allowed them already", { permission: "granted" as const }],
    ["the device is registered", { enabled: true }],
    ["the deployment sends none", { phase: "not-offered" as const }],
    ["the browser cannot", { phase: "unsupported" as const }],
    ["it is still reading the deployment", { phase: "loading" as const }],
  ])("is not drawn when %s", (_, over) => {
    hook.state = state(over);
    render(<PushPrompt waiting />);
    expect(screen.queryByRole("region", { name: "Notifications" })).toBeNull();
  });

  it("is dismissed for good by Not now", () => {
    const { unmount } = render(<PushPrompt waiting />);
    fireEvent.click(screen.getByRole("button", { name: "Not now" }));
    expect(screen.queryByRole("region", { name: "Notifications" })).toBeNull();
    unmount();
    render(<PushPrompt waiting />);
    expect(screen.queryByRole("region", { name: "Notifications" })).toBeNull();
  });

  it("says why it failed, as an alert, beside the button", () => {
    hook.state = state({ message: "Notifications could not be turned on. Try again." });
    render(<PushPrompt waiting />);
    expect(screen.getByRole("alert").textContent).toContain("could not be turned on");
  });

  it("disables the button while it works", () => {
    hook.state = state({ busy: true });
    render(<PushPrompt waiting />);
    expect(
      (screen.getByRole("button", { name: "Turn on notifications" }) as HTMLButtonElement).disabled,
    ).toBe(true);
  });
});
