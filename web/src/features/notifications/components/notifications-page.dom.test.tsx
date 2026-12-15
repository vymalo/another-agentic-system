// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Level, LevelState } from "../hooks/use-notification-levels";
import type { PushState } from "../hooks/use-push";

const hooks = vi.hoisted(() => ({
  push: null as unknown as PushState,
  level: null as unknown as LevelState<Level> & { save: (l: Level) => Promise<string | null> },
}));
vi.mock("../hooks/use-push", () => ({ usePush: () => hooks.push }));
vi.mock("../hooks/use-notification-levels", () => ({ useMyLevel: () => hooks.level }));
vi.mock("next/link", () => ({
  default: ({ href, children }: { href: string; children: React.ReactNode }) => (
    <a href={href}>{children}</a>
  ),
}));

import { NotificationsPage } from "./notifications-page";

const push = (over: Partial<PushState> = {}): PushState => ({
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
  hooks.push = push();
  hooks.level = { status: "ready", level: "all", save: vi.fn(async () => null) };
});
afterEach(cleanup);

describe("the notifications page", () => {
  it("turns notifications on from a click", () => {
    render(<NotificationsPage />);
    fireEvent.click(screen.getByRole("button", { name: "Turn on notifications" }));
    expect(hooks.push.enable).toHaveBeenCalled();
  });

  it("turns them off, and sends a test, for a registered browser", () => {
    hooks.push = push({ permission: "granted", enabled: true });
    render(<NotificationsPage />);
    fireEvent.click(screen.getByRole("button", { name: "Send a test notification" }));
    fireEvent.click(screen.getByRole("button", { name: "Turn off on this browser" }));
    expect(hooks.push.test).toHaveBeenCalled();
    expect(hooks.push.disable).toHaveBeenCalled();
  });

  it("says a blocked permission is the browser's to change, and offers no button", () => {
    hooks.push = push({ permission: "denied" });
    render(<NotificationsPage />);
    expect(screen.getByText(/blocked for this site/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Turn on notifications" })).toBeNull();
  });

  it("says when the browser cannot, and when the deployment sends none", () => {
    hooks.push = push({ phase: "unsupported" });
    const { unmount } = render(<NotificationsPage />);
    expect(screen.getByText(/cannot show notifications/)).toBeTruthy();
    unmount();
    hooks.push = push({ phase: "not-offered" });
    hooks.level = { status: "unavailable", save: vi.fn() };
    render(<NotificationsPage />);
    expect(screen.getAllByText(/does not send notifications/).length).toBeGreaterThan(0);
  });

  it("saves the person's level from a labelled select", async () => {
    render(<NotificationsPage />);
    const select = screen.getByLabelText("Tell me about") as HTMLSelectElement;
    expect(select.value).toBe("all");
    fireEvent.change(select, { target: { value: "needs_you" } });
    await waitFor(() =>
      expect(hooks.level.status === "ready" && hooks.level.save).toHaveBeenCalledWith("needs_you"),
    );
    expect((await screen.findByRole("status")).textContent).toContain("Saved");
  });

  it("shows a refusal to save in words", async () => {
    hooks.level = { status: "ready", level: "all", save: vi.fn(async () => "invalid level") };
    render(<NotificationsPage />);
    fireEvent.change(screen.getByLabelText("Tell me about"), { target: { value: "off" } });
    expect((await screen.findByText("invalid level")).tagName).toBeTruthy();
  });

  it("shows a message the push hook has", () => {
    hooks.push = push({
      message: "The test notification was not sent. Try again.",
      enabled: true,
      permission: "granted",
    });
    render(<NotificationsPage />);
    expect(screen.getByRole("alert").textContent).toContain("not sent");
  });
});
