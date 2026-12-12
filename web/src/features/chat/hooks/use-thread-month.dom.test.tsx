// @vitest-environment jsdom
import { cleanup, renderHook, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { currentMonth } from "@/features/me/lib/month";
import type { ApiMyUsageBreakdown } from "@/lib/api/types";

/*
 * The month of one conversation (ADR 0065 amended 2026-12-11): two reads of the caller's own breakdown, the
 * conversation cut (up to the route's ceiling) and the kind cut (the month's whole), and nothing else sent.
 * Not enabled, nothing is read: a thread that is not the person's never asks for the month of its owner.
 */
const client = vi.hoisted(() => ({ GET: vi.fn() }));
vi.mock("@/lib/api/client", async () => ({
  ...(await vi.importActual<typeof import("@/lib/api/client")>("@/lib/api/client")),
  api: (await import("../../../../mock/rpc-legacy-api")).legacyApi(client),
}));

import { useThreadMonth } from "./use-thread-month";

const MONTH = currentMonth();
const group = (over: Partial<ApiMyUsageBreakdown["groups"][number]>) => ({
  tasks: 1,
  inputTokens: 0,
  outputTokens: 0,
  totalTokens: 0,
  sandboxCommands: 0,
  sandboxMilliseconds: 0,
  unmeasuredTasks: 0,
  ...over,
});
const cut = (by: string, groups: ApiMyUsageBreakdown["groups"], more = false) => ({
  month: MONTH,
  by,
  groups,
  more,
});
const ok = (data: unknown) => ({ data, error: undefined, response: { status: 200 } });
type Init = { params: { query: { month: string; by: string; limit?: number } } };

/** Answers each read by its cut. */
function answers(conversation: unknown, kind: unknown) {
  client.GET.mockImplementation(async (path: string, init?: Init) =>
    path === "/api/me/usage/breakdown" && init?.params.query.by === "conversation"
      ? conversation
      : kind,
  );
}

beforeEach(() => client.GET.mockReset());
afterEach(cleanup);

describe("useThreadMonth", () => {
  it("reads the conversation cut and the kind cut of the current month, and nothing else", async () => {
    answers(
      ok(cut("conversation", [group({ conversation: { id: "t-1" }, totalTokens: 120 })])),
      ok(cut("kind", [group({ kind: "agent", totalTokens: 1000 })])),
    );
    const { result } = renderHook(() => useThreadMonth("t-1", true));
    expect(result.current.status).toBe("loading");
    await waitFor(() => expect(result.current.status).toBe("ready"));
    expect(client.GET).toHaveBeenCalledTimes(2);
    expect(client.GET).toHaveBeenCalledWith("/api/me/usage/breakdown", {
      params: { query: { month: MONTH, by: "conversation", limit: 200 } },
    });
    expect(client.GET).toHaveBeenCalledWith("/api/me/usage/breakdown", {
      params: { query: { month: MONTH, by: "kind" } },
    });
    expect(result.current).toMatchObject({
      status: "ready",
      usage: { kind: "used", totalTokens: 120 },
    });
  });

  it("reads nothing while it is not enabled", () => {
    const { result } = renderHook(() => useThreadMonth("t-1", false));
    expect(result.current.status).toBe("loading");
    expect(client.GET).not.toHaveBeenCalled();
  });

  it("a month with no row of the conversation is none", async () => {
    answers(ok(cut("conversation", [])), ok(cut("kind", [])));
    const { result } = renderHook(() => useThreadMonth("t-1", true));
    await waitFor(() => expect(result.current.status).toBe("ready"));
    expect(result.current).toMatchObject({ usage: { kind: "none" } });
  });

  it("a 404 is unavailable, a failure says the problem's words", async () => {
    answers({ response: { status: 404 } }, ok(cut("kind", [])));
    const a = renderHook(() => useThreadMonth("t-1", true));
    await waitFor(() => expect(a.result.current.status).toBe("unavailable"));

    answers(ok(cut("conversation", [])), {
      error: { title: "Unavailable", status: 503, detail: "the ledger is down" },
      response: { status: 503 },
    });
    const b = renderHook(() => useThreadMonth("t-1", true));
    await waitFor(() => expect(b.result.current.status).toBe("error"));
    expect(b.result.current).toMatchObject({ message: "the ledger is down" });
  });

  it("an answer for another cut is an error, not that cut's rows", async () => {
    answers(ok(cut("day", [])), ok(cut("kind", [])));
    const { result } = renderHook(() => useThreadMonth("t-1", true));
    await waitFor(() => expect(result.current.status).toBe("error"));
  });

  it("reload reads again", async () => {
    answers({ error: undefined, response: { status: 500 } }, ok(cut("kind", [])));
    const { result } = renderHook(() => useThreadMonth("t-1", true));
    await waitFor(() => expect(result.current.status).toBe("error"));
    answers(ok(cut("conversation", [])), ok(cut("kind", [])));
    result.current.reload();
    await waitFor(() => expect(result.current.status).toBe("ready"));
  });
});
