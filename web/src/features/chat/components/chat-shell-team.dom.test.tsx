// @vitest-environment jsdom
import type { AddressInfo } from "node:net";
import { cleanup, configure, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { overRpc } from "../../../../mock/rpc-client";
import { routeKey } from "../../../../mock/rpc-keys";
import { createMockServer } from "../../../../mock/server";

const router = { push: vi.fn() };
vi.mock("next/navigation", () => ({ useRouter: () => router, usePathname: () => "/" }));

/*
 * A new chat that starts with a team preset (ADR 0074, docs/api/team-dispatch-v1.md), through the whole app: the real mock lists
 * the person's presets, takes `vymalo.team` on the run that creates the thread, addresses the thread to the preset's lead and
 * forms the team in the commit of the first message. A person with no preset is offered nothing.
 */

let ChatShell: typeof import("./chat-shell").ChatShell;
let resetMe: () => void;
let resetUiConfig: () => void;
let resetRedirectPause: () => void;

const server = createMockServer({ stepMs: 5, keepaliveMs: 1000 });
let base = "";
const realFetch = globalThis.fetch;
/** The mock serves the API as RPC (ADR 0125): the calls below are the routes\' words, sent as their procedures. */
const mockFetch = overRpc(realFetch);
const RealRequest = globalThis.Request;
/** Every request the app made: `METHOD path`. */
let calls: string[] = [];
/** The bodies of the runs the app started. */
let runs: { threadId: string; forwardedProps: Record<string, unknown> }[] = [];
let cookie = "";

beforeAll(async () => {
  configure({ asyncUtilTimeout: 10_000 });
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  Element.prototype.scrollTo = () => {};
  Element.prototype.scrollIntoView = () => {};

  await new Promise<void>((r) => server.listen(0, "127.0.0.1", r));
  base = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  const abs = (input: unknown) =>
    typeof input === "string" && input.startsWith("/") ? base + input : input;
  globalThis.Request = class extends RealRequest {
    constructor(input: RequestInfo | URL, init?: RequestInit) {
      super(abs(input) as RequestInfo, init);
    }
  } as typeof Request;
  globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
    const request = input instanceof Request ? input : undefined;
    const url = new URL(request ? request.url : String(abs(String(input))));
    const method = request?.method ?? init?.method ?? "GET";
    calls.push(await routeKey(request, method, url.pathname));
    // a run is the `runAgent` procedure: the AG-UI input is the argument `body`
    if (method === "POST" && url.pathname.endsWith("/rpc/procedure.runAgent") && request) {
      runs.push((JSON.parse(await request.clone().text()) as { body: (typeof runs)[number] }).body);
    }
    const carried = new RealRequest(abs(input) as RequestInfo, init);
    if (cookie) carried.headers.set("cookie", cookie);
    return realFetch(carried);
  }) as typeof fetch;
  ({ ChatShell } = await import("./chat-shell"));
  ({ resetMe } = await import("@/features/me/hooks/use-me"));
  ({ resetUiConfig } = await import("@/features/chat/hooks/use-ui-config"));
  ({ resetRedirectPause } = await import("@/lib/api/session"));
});
afterAll(async () => {
  globalThis.fetch = realFetch;
  globalThis.Request = RealRequest;
  server.closeAllConnections();
  await new Promise<void>((r) => server.close(() => r()));
});

let sessions = 0;
/** The mock keeps a person's presets per session, named by a cookie: each test has its own. */
let session = "";

beforeEach(async () => {
  await mockFetch(`${base}/__mock/reset`, { method: "POST" });
  Object.defineProperty(window, "innerWidth", { value: 1440, configurable: true, writable: true });
  window.localStorage.clear();
  window.sessionStorage.clear();
  window.history.pushState({}, "", "/");
  resetMe();
  resetUiConfig();
  resetRedirectPause();
  router.push.mockClear();
  calls = [];
  runs = [];
  session = `dom-team-${++sessions}`;
  cookie = `mock-registry=${session}`;
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const shell = (threadId: string | null) =>
  render(
    <TooltipProvider>
      <ChatShell threadId={threadId} />
    </TooltipProvider>,
  );

const PRESET = {
  id: "t-aaaaaaaaaaaa",
  revision: "1",
  updatedAt: "2026-12-04T09:30:00Z",
  name: "docs-crew",
  title: "Docs crew",
  lead: "checker",
  members: [
    { name: "writer", target: { agentId: "adam" }, role: "Drafts the page" },
    { name: "checker", target: { agentId: "reviewer" }, role: "Checks every claim" },
  ],
  charter: "",
  maxHandoffs: 6,
  pushTokens: 24_000,
};

async function seed(items: unknown[]) {
  const res = await mockFetch(`${base}/__mock/teams?session=${session}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ items }),
  });
  expect(res.status).toBe(204);
}

const composer = () => screen.getByRole("textbox", { name: "Message" });

describe("a new chat and the team presets", () => {
  it("offers nothing to a person with no preset", async () => {
    shell(null);
    await screen.findByRole("button", { name: "Tools" });
    await waitFor(() => expect(calls).toContain("GET /api/teams"));
    expect(screen.queryByRole("button", { name: /^Team:/ })).toBeNull();
  });

  it("sends no vymalo.team until a preset is chosen", async () => {
    await seed([PRESET]);
    shell(null);
    expect(await screen.findByRole("button", { name: "Team: none" })).toBeTruthy();
    fireEvent.change(composer(), { target: { value: "echo plain" } });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => expect(router.push).toHaveBeenCalled());
    expect(Object.keys(runs[0]?.forwardedProps ?? {})).not.toContain("vymalo.team");
  });

  it("sends the id of the preset chosen, and the thread is the lead's with its team formed", async () => {
    await seed([PRESET]);
    shell(null);
    fireEvent.keyDown(await screen.findByRole("button", { name: "Team: none" }), { key: "Enter" });
    fireEvent.click(await screen.findByRole("menuitemradio", { name: /Docs crew/ }));
    await screen.findByRole("button", { name: "Team: Docs crew" });
    fireEvent.change(composer(), { target: { value: "echo with a team" } });
    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    await waitFor(() => expect(router.push).toHaveBeenCalled());
    expect(runs[0]?.forwardedProps["vymalo.team"]).toBe("t-aaaaaaaaaaaa");
    const id = runs[0]?.threadId ?? "";
    const thread = (await (
      await mockFetch(`${base}/api/threads/${id}`, { headers: { cookie } })
    ).json()) as {
      target: { agentId: string };
    };
    expect(thread.target.agentId).toBe("reviewer");
  });
});

async function teamThread(body: Record<string, unknown> = {}) {
  const res = await mockFetch(`${base}/__mock/team-thread?session=${session}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
  expect(res.status).toBe(201);
  return ((await res.json()) as { threadId: string }).threadId;
}

describe("a team's thread", () => {
  it("draws the hand-off that waits, with the note as text, and ends it when the owner approves", async () => {
    const id = await teamThread({ note: "take it <b>now</b>", autoAfter: 600 });
    shell(id);
    const card = await screen.findByRole("article", { name: /@lead hands off to @a, @b/ });
    expect(card.querySelector('[data-slot="handoff-note"]')?.textContent).toBe(
      "take it <b>now</b>",
    );
    expect(card.querySelector("b")).toBeNull();
    expect(card.textContent).toContain("Goes on by itself in");
    fireEvent.click(screen.getByRole("button", { name: "Approve" }));
    await waitFor(() =>
      expect(card.querySelector('[data-slot="handoff-outcome"]')?.textContent).toBe(
        "You approved the hand-off to @a, @b",
      ),
    );
    expect(calls).toContain(`POST /api/threads/${id}/handoffs/1`);
  });

  it("draws the checkpoint that waits and continues it", async () => {
    const id = await teamThread({ checkpoint: "look at <i>this</i>" });
    shell(id);
    const card = await screen.findByRole("article", { name: /@lead asked for a checkpoint/ });
    expect(card.querySelector('[data-slot="checkpoint-reason"]')?.textContent).toBe(
      "look at <i>this</i>",
    );
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    await waitFor(() =>
      expect(card.querySelector('[data-slot="checkpoint-outcome"]')).not.toBeNull(),
    );
  });

  it("names the member whose turn it is, then its agent, as plain text", async () => {
    const id = await teamThread({ said: "Plan: <b>write</b> the notes." });
    shell(id);
    const header = await waitFor(() => {
      const found = document.querySelector('[data-slot="turn-header"]');
      expect(found).not.toBeNull();
      return found as Element;
    });
    // the member (`vymalo.member` of the turn's `SUBAGENT_STARTED`) is the name; the agent that ran it follows
    expect(header.querySelector('[data-slot="actor-label"] .font-medium')?.textContent).toBe(
      "lead",
    );
    expect(header.querySelector('[data-slot="member-agent"]')?.textContent?.trim()).toBe("· adam");
  });
});
