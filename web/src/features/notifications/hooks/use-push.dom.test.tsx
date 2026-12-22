// @vitest-environment jsdom
import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

/* A call that cannot be made at all throws (`rpc.ts`): the hook must still give its buttons back. */
const api = vi.hoisted(() => ({ sendTestPush: vi.fn(), deleteDevice: vi.fn() }));
vi.mock("@/lib/api/client", () => ({ api }));

import { usePush } from "./use-push";

beforeEach(() => {
  localStorage.setItem("vymalo.push.device", "dev-1");
  vi.stubGlobal("Notification", { permission: "granted" });
  api.sendTestPush.mockRejectedValue(new TypeError("Failed to fetch"));
  api.deleteDevice.mockRejectedValue(new TypeError("Failed to fetch"));
});
afterEach(() => {
  cleanup();
  localStorage.clear();
  vi.unstubAllGlobals();
});

describe("a call that cannot be made", () => {
  it("ends a test notification with its words, not stuck busy", async () => {
    const { result } = renderHook(() => usePush());
    await act(() => result.current.test());
    expect(result.current.busy).toBe(false);
    expect(result.current.message).toBe("The test notification was not sent. Try again.");
  });

  it("ends turning off with its words, not stuck busy", async () => {
    const { result } = renderHook(() => usePush());
    await act(() => result.current.disable());
    expect(result.current.busy).toBe(false);
    expect(result.current.message).toBe("Notifications could not be turned off. Try again.");
  });
});
