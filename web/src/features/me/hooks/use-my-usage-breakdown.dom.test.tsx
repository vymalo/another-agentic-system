// @vitest-environment jsdom
import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ApiMyUsageBreakdown } from "@/lib/api/types";

/*
 * `GET /api/me/usage/breakdown?month=&by=` as the page reads it: only `month` and `by` are sent (never an `owner`), a 404
 * is an orchestrator from before the breakdown, and an answer that is no longer the one asked for (the month or the cut
 * moved on, or it names another) is never shown.
 */
const client = vi.hoisted(() => ({ GET: vi.fn() }));
vi.mock("@/lib/api/client", async () => ({
  ...(await vi.importActual<typeof import("@/lib/api/client")>("@/lib/api/client")),
  api: (await import("../../../../mock/rpc-legacy-api")).legacyApi(client),
}));

import { useMyUsageBreakdown } from "./use-my-usage-breakdown";

const breakdown = (month: string, by: string): ApiMyUsageBreakdown => ({
  month,
  by,
  groups: [],
  more: false,
});
const answer = (status: number, data?: unknown, error?: unknown) => ({
  data,
  error,
  response: { status },
});
type Init = { params: { query: { month: string; by: string } } };

const deferred = <T,>() => {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
};

beforeEach(() => client.GET.mockReset());
afterEach(cleanup);

describe("useMyUsageBreakdown", () => {
  it("sends exactly {month, by}", async () => {
    client.GET.mockResolvedValue(answer(200, breakdown("2026-10", "day")));
    const { result } = renderHook(() => useMyUsageBreakdown("2026-10", "day"));
    expect(result.current.status).toBe("loading");
    await waitFor(() => expect(result.current.status).toBe("ready"));
    expect(client.GET).toHaveBeenCalledWith("/api/me/usage/breakdown", {
      params: { query: { month: "2026-10", by: "day" } },
    });
  });

  it("a 404 is unavailable, a failure says the problem's words", async () => {
    client.GET.mockResolvedValue(answer(404));
    const a = renderHook(() => useMyUsageBreakdown("2026-10", "day"));
    await waitFor(() => expect(a.result.current.status).toBe("unavailable"));
    client.GET.mockResolvedValue(
      answer(503, undefined, { title: "Unavailable", status: 503, detail: "the ledger is down" }),
    );
    const b = renderHook(() => useMyUsageBreakdown("2026-10", "day"));
    await waitFor(() => expect(b.result.current.status).toBe("error"));
    expect(b.result.current).toMatchObject({ message: "the ledger is down" });
  });

  it("an answer for another cut is an error, not that cut's rows", async () => {
    client.GET.mockResolvedValue(answer(200, breakdown("2026-10", "kind")));
    const { result } = renderHook(() => useMyUsageBreakdown("2026-10", "day"));
    await waitFor(() => expect(result.current.status).toBe("error"));
  });

  it("the render after the cut changes is loading, and a slow answer for the old cut is dropped", async () => {
    const old = deferred<ReturnType<typeof answer>>();
    client.GET.mockImplementation((_path: string, init?: Init) =>
      init?.params.query.by === "day"
        ? old.promise
        : Promise.resolve(answer(200, breakdown("2026-10", "agent"))),
    );
    const { result, rerender } = renderHook(({ by }) => useMyUsageBreakdown("2026-10", by), {
      initialProps: { by: "day" as "day" | "agent" },
    });
    rerender({ by: "agent" });
    expect(result.current.status).toBe("loading");
    await waitFor(() => expect(result.current.status).toBe("ready"));
    await act(async () => {
      old.resolve(answer(200, breakdown("2026-10", "day")));
    });
    expect(result.current).toMatchObject({ status: "ready", breakdown: { by: "agent" } });
  });

  it("reload asks again", async () => {
    client.GET.mockResolvedValue(answer(200, breakdown("2026-10", "day")));
    const { result } = renderHook(() => useMyUsageBreakdown("2026-10", "day"));
    await waitFor(() => expect(result.current.status).toBe("ready"));
    act(() => result.current.reload());
    await waitFor(() => expect(client.GET).toHaveBeenCalledTimes(2));
  });
});
