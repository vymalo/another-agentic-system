// @vitest-environment jsdom
import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const calls = vi.hoisted(() => ({
  getNotificationSettings: vi.fn(),
  putNotificationSettings: vi.fn(),
  getThreadNotifications: vi.fn(),
  putThreadNotifications: vi.fn(),
}));
vi.mock("@/lib/api/client", () => ({
  api: calls,
  problemMessage: (e: unknown) => (e as { detail?: string })?.detail ?? "failed",
}));

import { useMyLevel, useThreadLevel } from "./use-notification-levels";

beforeEach(() => vi.clearAllMocks());
afterEach(cleanup);

describe("the person's level", () => {
  it("is read, and replaced with the language the web keeps", async () => {
    calls.getNotificationSettings.mockResolvedValue({
      data: { level: "all", language: "en" },
      response: { status: 200 },
    });
    calls.putNotificationSettings.mockResolvedValue({
      data: { level: "off", language: "en" },
      response: { status: 200 },
    });
    const { result } = renderHook(() => useMyLevel());
    await waitFor(() => expect(result.current.status).toBe("ready"));
    await act(async () => void (await result.current.save("off")));
    expect(calls.putNotificationSettings).toHaveBeenCalledWith({
      body: { level: "off", language: "en" },
    });
    expect(result.current).toMatchObject({ status: "ready", level: "off" });
  });

  it("is unavailable where the deployment sends no notifications", async () => {
    calls.getNotificationSettings.mockResolvedValue({
      error: { detail: "x" },
      response: { status: 404 },
    });
    const { result } = renderHook(() => useMyLevel());
    await waitFor(() => expect(result.current.status).toBe("unavailable"));
  });

  it("answers why a save that could not be made failed, and keeps the level it had", async () => {
    calls.getNotificationSettings.mockResolvedValue({
      data: { level: "all", language: "en" },
      response: { status: 200 },
    });
    calls.putNotificationSettings.mockRejectedValue({ detail: "network down" });
    const { result } = renderHook(() => useMyLevel());
    await waitFor(() => expect(result.current.status).toBe("ready"));
    let said: string | null = null;
    await act(async () => {
      said = await result.current.save("off");
    });
    expect(said).toBe("network down");
    expect(result.current).toMatchObject({ level: "all" });
  });

  it("returns the refusal of a save and keeps the level it had", async () => {
    calls.getNotificationSettings.mockResolvedValue({
      data: { level: "all", language: "en" },
      response: { status: 200 },
    });
    calls.putNotificationSettings.mockResolvedValue({
      error: { detail: "invalid_level" },
      response: { status: 422 },
    });
    const { result } = renderHook(() => useMyLevel());
    await waitFor(() => expect(result.current.status).toBe("ready"));
    let said: string | null = null;
    await act(async () => {
      said = await result.current.save("off");
    });
    expect(said).toBe("invalid_level");
    expect(result.current).toMatchObject({ level: "all" });
  });
});

describe("a thread's level", () => {
  it("is read for the thread and set for the thread", async () => {
    calls.getThreadNotifications.mockResolvedValue({
      data: { level: "inherit" },
      response: { status: 200 },
    });
    calls.putThreadNotifications.mockResolvedValue({
      data: { level: "off" },
      response: { status: 200 },
    });
    const { result } = renderHook(() => useThreadLevel("t-1"));
    await waitFor(() =>
      expect(result.current).toMatchObject({ status: "ready", level: "inherit" }),
    );
    await act(async () => void (await result.current.save("off")));
    expect(calls.putThreadNotifications).toHaveBeenCalledWith({
      threadId: "t-1",
      body: { level: "off" },
    });
    expect(result.current).toMatchObject({ level: "off" });
  });

  it("answers why a save that could not be made failed, and keeps the level it had", async () => {
    calls.getThreadNotifications.mockResolvedValue({
      data: { level: "inherit" },
      response: { status: 200 },
    });
    calls.putThreadNotifications.mockRejectedValue({ detail: "network down" });
    const { result } = renderHook(() => useThreadLevel("t-1"));
    await waitFor(() => expect(result.current.status).toBe("ready"));
    let said: string | null = null;
    await act(async () => {
      said = await result.current.save("off");
    });
    expect(said).toBe("network down");
    expect(result.current).toMatchObject({ level: "inherit" });
  });

  it("is unavailable for a thread that is not the person's", async () => {
    calls.getThreadNotifications.mockResolvedValue({ error: {}, response: { status: 404 } });
    const { result } = renderHook(() => useThreadLevel("t-2"));
    await waitFor(() => expect(result.current.status).toBe("unavailable"));
  });
});
