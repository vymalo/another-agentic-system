// @vitest-environment jsdom
import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ApiSchedule } from "@/lib/api/types";

/*
 * `/api/schedules` as the page uses it: the list is read when the page opens, when the agent filter changes and when the
 * window regains focus; a read that is overtaken is dropped; a write is answered in words (a refusal by its `code` and
 * `at`), and a delete of a schedule that is already gone is a delete.
 */
const client = vi.hoisted(() => ({ GET: vi.fn(), POST: vi.fn(), PATCH: vi.fn(), DELETE: vi.fn() }));
vi.mock("@/lib/api/client", async () => ({
  ...(await vi.importActual<typeof import("@/lib/api/client")>("@/lib/api/client")),
  api: (await import("../../../../mock/rpc-legacy-api")).legacyApi(client),
}));

import { useSchedules } from "./use-schedules";

const row = (over: Partial<ApiSchedule> = {}): ApiSchedule => ({
  id: "s-abcdefghijkl",
  source: "orchestrator",
  agent: "coder",
  prompt: "go",
  timetable: { kind: "cron", cron: "0 9 * * *", zone: "UTC" },
  createdAt: "2026-12-05T10:00:00Z",
  credential: { kind: "person" },
  state: "active",
  nextDue: "2026-12-06T09:00:00Z",
  ...over,
});
const listing = (items: ApiSchedule[] = [row()]) => ({
  data: { limit: 50, held: items.length, items },
  response: { status: 200, ok: true, headers: new Headers() },
});
const refused = (status: number, error: object = {}) => ({
  error: { status, ...error },
  response: { status, ok: false, headers: new Headers() },
});

beforeEach(() => {
  client.GET.mockReset().mockResolvedValue(listing());
  client.POST.mockReset();
  client.DELETE.mockReset();
});
afterEach(cleanup);

describe("useSchedules", () => {
  it("reads the list, with the agent as the query when there is a filter", async () => {
    const { result, rerender } = renderHook(({ agent }) => useSchedules(agent), {
      initialProps: { agent: "" },
    });
    await waitFor(() => expect(result.current.state.status).toBe("ready"));
    expect(client.GET.mock.calls[0]).toEqual(["/api/schedules"]);
    rerender({ agent: "reviewer" });
    await waitFor(() =>
      expect(client.GET.mock.calls.at(-1)).toEqual([
        "/api/schedules",
        { params: { query: { agent: "reviewer" } } },
      ]),
    );
  });

  it("reads again when the window regains focus, and keeps the list with a warning if that fails", async () => {
    const { result } = renderHook(() => useSchedules(""));
    await waitFor(() => expect(result.current.state.status).toBe("ready"));
    client.GET.mockResolvedValue(refused(503, { detail: "the log is down" }));
    // a quarter second must have passed since the first read
    await new Promise((r) => setTimeout(r, 300));
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });
    await waitFor(() =>
      expect(result.current.state).toMatchObject({
        status: "ready",
        items: [{ id: "s-abcdefghijkl" }],
        readError: "the log is down",
      }),
    );
  });

  it("drops a read that is overtaken by a newer one", async () => {
    let slow: (v: unknown) => void = () => {};
    client.GET.mockReset()
      .mockReturnValueOnce(new Promise((r) => (slow = r)))
      .mockResolvedValue(listing([row({ prompt: "fresh" })]));
    const { result } = renderHook(() => useSchedules(""));
    act(() => result.current.reload());
    await waitFor(() => expect(result.current.state).toMatchObject({ status: "ready" }));
    slow(listing([row({ prompt: "stale" })]));
    await new Promise((r) => setTimeout(r, 20));
    expect(result.current.state).toMatchObject({ items: [{ prompt: "fresh" }] });
  });

  it("says a 404 is off, a 403 no access and a 401 signed out", async () => {
    for (const [status, expected] of [
      [404, "off"],
      [403, "no-access"],
      [401, "signed-out"],
    ] as const) {
      client.GET.mockResolvedValue(refused(status));
      const { result, unmount } = renderHook(() => useSchedules(""));
      await waitFor(() => expect(result.current.state.status).toBe(expected));
      unmount();
    }
  });

  it("adds, reads again, and tells a refusal by its code and field", async () => {
    const { result } = renderHook(() => useSchedules(""));
    await waitFor(() => expect(result.current.state.status).toBe("ready"));
    client.POST.mockResolvedValueOnce({
      data: row(),
      response: { status: 201, ok: true, headers: new Headers() },
    });
    const reads = client.GET.mock.calls.length;
    const body = { agent: "coder", prompt: "go", timetable: { kind: "cron", cron: "0 9 * * *" } };
    let made: Awaited<ReturnType<typeof result.current.add>> | undefined;
    await act(async () => {
      made = await result.current.add(body);
    });
    expect(made?.ok).toBe(true);
    expect(client.POST.mock.calls[0]?.[1]).toEqual({ body });
    await waitFor(() => expect(client.GET.mock.calls.length).toBeGreaterThan(reads));

    client.POST.mockResolvedValueOnce(refused(422, { code: "bad_zone", at: "timetable.zone" }));
    let bad: Awaited<ReturnType<typeof result.current.add>> | undefined;
    await act(async () => {
      bad = await result.current.add(body);
    });
    expect(bad).toMatchObject({ ok: false, failure: { field: "zone", reread: false } });
  });

  it("deletes, counts one fewer, and takes a 404 for a delete", async () => {
    const { result } = renderHook(() => useSchedules(""));
    await waitFor(() => expect(result.current.state.status).toBe("ready"));
    client.DELETE.mockResolvedValueOnce(refused(404));
    await act(async () => {
      expect((await result.current.remove("s-abcdefghijkl")).ok).toBe(true);
    });
    expect(result.current.state).toMatchObject({ items: [], held: 0 });
  });

  it("a network failure is a failure in words, not a throw", async () => {
    const { result } = renderHook(() => useSchedules(""));
    await waitFor(() => expect(result.current.state.status).toBe("ready"));
    client.DELETE.mockRejectedValueOnce(new TypeError("network"));
    let out: Awaited<ReturnType<typeof result.current.remove>> | undefined;
    await act(async () => {
      out = await result.current.remove("s-abcdefghijkl");
    });
    expect(out).toMatchObject({ ok: false });
    expect(result.current.state).toMatchObject({ items: [{ id: "s-abcdefghijkl" }] });
  });
});
