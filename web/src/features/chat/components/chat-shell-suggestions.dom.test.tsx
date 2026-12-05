// @vitest-environment jsdom
import type { AddressInfo } from "node:net";
import {
  cleanup,
  configure,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";
import { TooltipProvider } from "@/components/ui/tooltip";
import { uuidv7 } from "@/lib/uuid";
import { overRpc } from "../../../../mock/rpc-client";
import { routeKey } from "../../../../mock/rpc-keys";
import { createMockServer } from "../../../../mock/server";

/*
 * The suggestions under a job's final answer (ADR 0035, amended 2026-11-28) through the whole app:
 * the mock's `suggest` script has the orchestrator's model write them after the job ends, the open
 * thread follows the producer-initiated run, and a chip fills the message box without sending
 * anything (ADR 0013, rule 7).
 */

const router = { push: vi.fn() };
vi.mock("next/navigation", () => ({ useRouter: () => router, usePathname: () => "/" }));

let ChatShell: typeof import("./chat-shell").ChatShell;

const server = createMockServer({ stepMs: 5, keepaliveMs: 1000 });
let base = "";
const realFetch = globalThis.fetch;
/** The mock serves the API as RPC (ADR 0125): the calls below are the routes\' words, sent as their procedures. */
const mockFetch = overRpc(realFetch);
const RealRequest = globalThis.Request;
/** Every request the app made: `METHOD path`. */
let calls: string[] = [];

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
    return realFetch(abs(input) as RequestInfo, init);
  }) as typeof fetch;
  ({ ChatShell } = await import("./chat-shell"));
});
afterAll(async () => {
  globalThis.fetch = realFetch;
  globalThis.Request = RealRequest;
  server.closeAllConnections();
  await new Promise<void>((r) => server.close(() => r()));
});
beforeEach(() => {
  Object.defineProperty(window, "innerWidth", { value: 1440, configurable: true, writable: true });
  window.localStorage.clear();
  calls = [];
});
afterEach(cleanup);

const shell = (threadId: string) =>
  render(
    <TooltipProvider>
      <ChatShell threadId={threadId} />
    </TooltipProvider>,
  );

/** A thread made the way any AG-UI client makes one; the mock plays its script on. */
async function makeThread(text: string, agent = "reviewer"): Promise<string> {
  const threadId = uuidv7();
  const res = await mockFetch(`${base}/agui/agents/${agent}`, {
    method: "POST",
    headers: { "Content-Type": "application/json", Accept: "text/event-stream" },
    body: JSON.stringify({
      threadId,
      runId: "run-1",
      messages: [{ id: "m-1", role: "user", content: text }],
    }),
  });
  await res.body?.cancel();
  return threadId;
}

/** The suggestions under the last answer: the list, or null when there is none. */
const chips = () => document.querySelector("[data-slot='suggestion-chips']");
/** The runs the page started: a chip must start none. */
const runs = () => calls.filter((c) => c.startsWith("POST /agui/agents/"));
const box = () => screen.getByRole("textbox", { name: "Message" }) as HTMLTextAreaElement;

describe("the suggestions under a job's final answer", () => {
  it("offers the last job's suggestions; a tap fills the box, focuses it and sends nothing", async () => {
    const id = await makeThread("suggest talk to me");
    shell(id);
    const list = await waitFor(() => {
      const el = chips();
      expect(el).not.toBeNull();
      return el as HTMLElement;
    });
    const options = within(list).getAllByRole("button");
    expect(options.map((b) => b.textContent)).toEqual(["Run the tests", "Open a pull request"]);
    // the page started no run of its own: the thread's only run is the one made above
    expect(runs()).toHaveLength(0);

    fireEvent.click(options[0] as HTMLElement);
    await waitFor(() => expect(box().value).toBe("Run the tests"));
    // the text is a draft: the box has it and the person is in it
    expect(document.activeElement).toBe(box());
    // and nothing was sent: no run, no event
    expect(runs()).toHaveLength(0);
    const thread = (await (await mockFetch(`${base}/api/threads/${id}`)).json()) as {
      lastSeq: number;
    };
    expect(thread.lastSeq).toBe(8);
  });

  it("offers none when the last job's answer has no suggestions", async () => {
    const id = await makeThread("talk to me");
    shell(id);
    await screen.findByText("Plan: add a test");
    expect(chips()).toBeNull();
    expect(runs()).toHaveLength(0);
  });
});
